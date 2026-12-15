//! Cohere Transcribe 2 on this machine, through transcribe.cpp (ggml) linked
//! into the app: Metal on Apple Silicon, the CPU elsewhere.
//!
//! The model writes punctuated text in 14 languages, verbatim (fillers and
//! repetitions kept) or clean, and times every word at 10 ms from two heads on
//! its encoder. It does not diarize and takes no glossary or prompt, so
//! speakers come from Sortformer, as for Parakeet.

use anyhow::{anyhow, Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::State;
use transcribe_cpp::{CancelToken, Model, RunOptions, TimestampKind, TranscriptStyle};

use crate::error::AppError;
use crate::local_asr::{
    build_transcript_segments, diarize, emit_progress, load_audio_16k_mono, model_root,
    resolve_sortformer_file, speaker_label_for_word, WordWithSpeaker, SAMPLE_RATE,
};
use crate::model_download::{ensure_pinned_file, PinnedFile, HUGGING_FACE};
use crate::run_control::{run_blocking, RunControl};
use crate::video::TranscriptSegment;

const LABEL: &str = "Cohere Transcribe 2";
const MODEL_SUBDIRECTORY: &str = "cohere-transcribe";

/// The languages the model was trained on. Anything else runs in its
/// auto-detect mode rather than being rejected.
const LANGUAGES: [&str; 14] = [
    "ar", "de", "el", "en", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh",
];

/// Q8_0 builds from handy-computer, which transcribe.cpp verifies against
/// Cohere's reference implementation. Q8_0 rather than a 4-bit build because
/// word times are more sensitive to quantization than the text is.
const MODEL_2B: PinnedFile = PinnedFile {
    repo: "handy-computer/cohere-transcribe-2.0-gguf",
    revision: "c5ee570b152bafdede71a08da15a10526d889209",
    path: "cohere-transcribe-2.0-Q8_0.gguf",
    sha256: "5541edf296d1c2eac72aa299d653ad750dc1161c8986e1a3df560c3f1507d9ca",
    size: 2_352_361_856,
};

const MODEL_NANO: PinnedFile = PinnedFile {
    repo: "handy-computer/cohere-transcribe-2.0-nano-gguf",
    revision: "e964315c3683c5c767418452ccce0819f455ac11",
    path: "cohere-transcribe-2.0-nano-Q8_0.gguf",
    sha256: "2afb16bce03e75f2c25aefc3dbc0eaba8734a98a6ddb3bba50147d6b6fcbcd89",
    size: 527_797_280,
};

/// Audio is handed to the model in pieces of about this length so progress
/// can be reported and a cancelled run stops between pieces. The model splits
/// each piece into ≤35 s windows itself.
const PIECE_SECONDS: usize = 300;
/// A piece boundary moves to the quietest 100 ms in the last few seconds
/// before it, the same rule the model's own chunker uses, so no word is cut.
const CUT_SEARCH_SECONDS: usize = 5;
const CUT_WINDOW_SAMPLES: usize = SAMPLE_RATE / 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum CohereVariant {
    /// 2.1B parameters: the accurate one.
    Large,
    /// 456M parameters: for small machines.
    Nano,
}

impl CohereVariant {
    fn model(self) -> &'static PinnedFile {
        match self {
            Self::Large => &MODEL_2B,
            Self::Nano => &MODEL_NANO,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum CohereStyle {
    /// Every word as spoken, fillers and repetitions included.
    Verbatim,
    /// Fillers, repetitions and false starts left out.
    Clean,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CohereOptions {
    pub variant: CohereVariant,
    /// ISO 639-1 code; empty, or a language the model lacks, detects it.
    pub language: String,
    pub style: CohereStyle,
    /// Assign speakers with Sortformer (the model does not diarize).
    pub diarize: bool,
    pub sortformer_model_path: String,
}

/// The language hint to pass, or `None` for auto-detection.
fn language_hint(language: &str) -> Option<String> {
    let code = language.trim().to_ascii_lowercase();
    let code = code.split(['-', '_']).next().unwrap_or_default();
    LANGUAGES.contains(&code).then(|| code.to_string())
}

/// Sample ranges of the pieces `audio` is transcribed in.
fn plan_pieces(audio: &[f32]) -> Vec<(usize, usize)> {
    let piece = PIECE_SECONDS * SAMPLE_RATE;
    let search = CUT_SEARCH_SECONDS * SAMPLE_RATE;
    let mut pieces = Vec::new();
    let mut start = 0;
    while start < audio.len() {
        let target = start + piece;
        // A short remainder joins the last piece instead of standing alone.
        if target + piece / 4 >= audio.len() {
            pieces.push((start, audio.len()));
            break;
        }
        let end = quietest_window(audio, target - search, target).unwrap_or(target);
        pieces.push((start, end));
        start = end;
    }
    pieces
}

/// Start of the lowest-energy 100 ms window in `from..to`.
fn quietest_window(audio: &[f32], from: usize, to: usize) -> Option<usize> {
    (from..to.saturating_sub(CUT_WINDOW_SAMPLES))
        .step_by(CUT_WINDOW_SAMPLES / 2)
        .min_by(|&a, &b| {
            let energy = |at: usize| -> f32 {
                audio[at..at + CUT_WINDOW_SAMPLES]
                    .iter()
                    .map(|s| s * s)
                    .sum()
            };
            energy(a).total_cmp(&energy(b))
        })
        .map(|at| at + CUT_WINDOW_SAMPLES / 2)
}

async fn resolve_model_file(window: &tauri::Window, variant: CohereVariant) -> Result<PathBuf> {
    let file = variant.model();
    let directory = model_root(window, MODEL_SUBDIRECTORY)?;
    tokio::fs::create_dir_all(&directory).await?;
    let destination = directory.join(file.file_name());
    ensure_pinned_file(
        &crate::http::http_client(),
        HUGGING_FACE,
        file,
        &destination,
        &|message| {
            let _ = emit_progress(window, message);
        },
    )
    .await?;
    Ok(destination)
}

/// Cancels `token` once the run is cancelled, until dropped.
struct CancelWatch {
    done: Arc<AtomicBool>,
}

impl CancelWatch {
    fn start(token: CancelToken, run_control: RunControl, run_id: u64) -> Self {
        let done = Arc::new(AtomicBool::new(false));
        let finished = Arc::clone(&done);
        std::thread::spawn(move || {
            while !finished.load(Ordering::Relaxed) {
                if run_control.is_cancelled(run_id) {
                    token.cancel();
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        });
        Self { done }
    }
}

impl Drop for CancelWatch {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
    }
}

/// Words of one piece, shifted to the recording's timeline.
fn piece_words(words: &[transcribe_cpp::Word], offset_seconds: f32) -> Vec<(f32, f32, String)> {
    words
        .iter()
        .filter_map(|word| {
            let text = word.text.trim();
            if text.is_empty() {
                return None;
            }
            let start = offset_seconds + word.t0_ms as f32 / 1000.0;
            let end = offset_seconds + word.t1_ms.max(word.t0_ms) as f32 / 1000.0;
            Some((start, end, text.to_string()))
        })
        .collect()
}

fn transcribe_blocking(
    progress: &dyn Fn(&str),
    model_file: &Path,
    audio: &[f32],
    options: &CohereOptions,
    run: (u64, &RunControl),
) -> Result<Vec<(f32, f32, String)>> {
    let (run_id, run_control) = run;
    let check = || {
        run_control
            .ensure_active(run_id)
            .map_err(|error| anyhow!(error))
    };

    progress(&format!("Loading {LABEL}..."));
    let model = Model::load(model_file)
        .with_context(|| format!("Failed to load '{}'", model_file.display()))?;
    let mut session = model
        .session()
        .context("Failed to start a transcription session")?;
    let token = CancelToken::new();
    session.set_cancel_token(&token);
    let _watch = CancelWatch::start(token, run_control.clone(), run_id);

    let run_options = RunOptions {
        timestamps: TimestampKind::Word,
        transcript_style: match options.style {
            CohereStyle::Verbatim => TranscriptStyle::Verbatim,
            CohereStyle::Clean => TranscriptStyle::Clean,
        },
        language: language_hint(&options.language),
        ..Default::default()
    };

    let pieces = plan_pieces(audio);
    let mut words = Vec::new();
    for (index, &(start, end)) in pieces.iter().enumerate() {
        check()?;
        let part = if pieces.len() > 1 {
            format!(" (part {}/{})", index + 1, pieces.len())
        } else {
            String::new()
        };
        progress(&format!("Transcribing with {LABEL}{part}..."));
        let offset = start as f32 / SAMPLE_RATE as f32;
        let transcript = match session.run(&audio[start..end], &run_options) {
            Ok(transcript) => transcript,
            Err(error) => {
                check()?;
                // A window that loops to the token cap still returns what it
                // decoded; keep that rather than losing the whole piece.
                match error.partial() {
                    Some(partial) => {
                        log::warn!("{LABEL}: piece {} incomplete: {error}", index + 1);
                        partial.clone()
                    }
                    None => return Err(anyhow!(error)).context(format!("{LABEL} failed{part}")),
                }
            }
        };
        words.extend(piece_words(&transcript.words, offset));
    }
    check()?;
    Ok(words)
}

#[tauri::command]
#[specta::specta]
pub async fn transcribe_with_cohere(
    run_id: u64,
    window: tauri::Window,
    audio_path: String,
    options: CohereOptions,
    run_control: State<'_, RunControl>,
) -> Result<Vec<TranscriptSegment>, AppError> {
    run_control.ensure_active(run_id)?;
    let run_control = run_control.inner().clone();
    let audio_file = PathBuf::from(&audio_path);
    if !audio_file.exists() {
        return Err(anyhow!("Audio file not found: {}", audio_file.display()).into());
    }

    // Resolve both downloads first so a missing one fails before the work.
    let model_file = resolve_model_file(&window, options.variant).await?;
    let sortformer_file = if options.diarize {
        Some(resolve_sortformer_file(&window, &options.sortformer_model_path).await?)
    } else {
        None
    };
    run_control.ensure_active(run_id)?;

    let work = move || -> Result<Vec<TranscriptSegment>> {
        emit_progress(&window, "Loading local audio...")?;
        let audio = load_audio_16k_mono(&audio_file)
            .with_context(|| format!("Failed to load audio '{}'", audio_file.display()))?;

        let words = transcribe_blocking(
            &|message| {
                let _ = emit_progress(&window, message);
            },
            &model_file,
            &audio,
            &options,
            (run_id, &run_control),
        )?;

        let diarization = match sortformer_file {
            Some(file) if !words.is_empty() => {
                run_control
                    .ensure_active(run_id)
                    .map_err(|error| anyhow!(error))?;
                emit_progress(&window, "Running Sortformer diarization...")?;
                diarize(&file, audio)?
            }
            _ => Vec::new(),
        };

        let words: Vec<WordWithSpeaker> = words
            .into_iter()
            .map(|(start, end, text)| WordWithSpeaker {
                speaker: if diarization.is_empty() {
                    "Speaker 1".to_string()
                } else {
                    speaker_label_for_word(start, end, &diarization)
                },
                start,
                end,
                text,
            })
            .collect();
        Ok(build_transcript_segments(&words))
    };

    run_blocking(move || work().map_err(|error| format!("{error:#}")))
        .await
        .map_err(AppError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_outside_the_model_fall_back_to_detection() {
        assert_eq!(language_hint("de"), Some("de".to_string()));
        assert_eq!(language_hint(" DE-de "), Some("de".to_string()));
        assert_eq!(language_hint("pt_BR"), Some("pt".to_string()));
        assert_eq!(language_hint(""), None);
        assert_eq!(language_hint("sv"), None);
    }

    #[test]
    fn short_audio_is_one_piece() {
        let audio = vec![0.1; 60 * SAMPLE_RATE];
        assert_eq!(plan_pieces(&audio), vec![(0, audio.len())]);
        assert!(plan_pieces(&[]).is_empty());
    }

    #[test]
    fn long_audio_is_cut_at_the_quiet_spot_before_each_boundary() {
        let piece = PIECE_SECONDS * SAMPLE_RATE;
        let mut audio = vec![0.5; 2 * piece + piece / 2];
        // A pause 2 s before the first boundary.
        let pause = piece - 2 * SAMPLE_RATE;
        audio[pause..pause + SAMPLE_RATE / 2].fill(0.0);

        let pieces = plan_pieces(&audio);
        assert_eq!(pieces.len(), 3);
        let first_cut = pieces[0].1;
        assert!(first_cut > pause && first_cut < pause + SAMPLE_RATE / 2);
        // Contiguous, covering everything.
        assert_eq!(pieces[0].0, 0);
        assert_eq!(pieces[1].0, first_cut);
        assert_eq!(pieces[2].0, pieces[1].1);
        assert_eq!(pieces[2].1, audio.len());
    }

    #[test]
    fn a_short_tail_joins_the_last_piece() {
        let piece = PIECE_SECONDS * SAMPLE_RATE;
        let audio = vec![0.5; piece + piece / 8];
        assert_eq!(plan_pieces(&audio), vec![(0, audio.len())]);
    }

    /// Runs the real model. `COHERE_TEST_MODEL` is a GGUF, `COHERE_TEST_AUDIO`
    /// any media file longer than one piece, so the cut is exercised too.
    #[test]
    #[ignore = "needs a downloaded model and a long recording"]
    fn transcribes_a_long_recording_with_the_real_model() {
        let (Some(model), Some(audio)) = (
            std::env::var_os("COHERE_TEST_MODEL"),
            std::env::var_os("COHERE_TEST_AUDIO"),
        ) else {
            panic!("set COHERE_TEST_MODEL and COHERE_TEST_AUDIO");
        };
        let pcm = load_audio_16k_mono(Path::new(&audio)).unwrap();
        let run_control = RunControl::default();
        let run_id = run_control.begin_run();
        let options = CohereOptions {
            variant: CohereVariant::Large,
            language: "de".into(),
            style: CohereStyle::Clean,
            diarize: false,
            sortformer_model_path: String::new(),
        };
        let started = std::time::Instant::now();
        let words = transcribe_blocking(
            &|message| eprintln!("{message}"),
            Path::new(&model),
            &pcm,
            &options,
            (run_id, &run_control),
        )
        .unwrap();
        let seconds = pcm.len() as f32 / SAMPLE_RATE as f32;
        eprintln!(
            "{} words, {:.1}x real time",
            words.len(),
            seconds / started.elapsed().as_secs_f32()
        );
        assert!(words.len() as f32 > seconds);
        assert!(words.windows(2).all(|pair| pair[0].0 <= pair[1].0 + 0.5));
        assert!(words.last().unwrap().1 <= seconds + 0.5);
        let text: Vec<&str> = words.iter().map(|word| word.2.as_str()).collect();
        println!("{}", text.join(" "));
    }

    #[test]
    fn piece_words_are_shifted_and_blank_words_dropped() {
        let word = |t0, t1, text: &str| transcribe_cpp::Word {
            t0_ms: t0,
            t1_ms: t1,
            text: text.to_string(),
            ..Default::default()
        };
        let words = piece_words(
            &[
                word(100, 400, " Hallo"),
                word(400, 380, "Welt."),
                word(500, 600, " "),
            ],
            300.0,
        );
        assert_eq!(
            words,
            vec![
                (300.1, 300.4, "Hallo".to_string()),
                (300.4, 300.4, "Welt.".to_string()),
            ]
        );
    }
}
