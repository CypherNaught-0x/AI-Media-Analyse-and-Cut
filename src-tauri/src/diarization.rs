//! Speaker diarization ("who spoke when") for the engines that do not label
//! speakers themselves: NVIDIA's Nemotron 3 Diarization (up to 8 speakers),
//! run in-process by transcribe.cpp on every platform.
//!
//! It replaced Streaming Sortformer 4spk v2: on the same recordings it was
//! more than ten times faster and stopped merging similar voices.

use anyhow::{anyhow, Context, Result};
use std::path::{Path, PathBuf};
use transcribe_cpp::{
    DiarizeExtension, DiarizeOptions, Model, Nemotron3DiarDiarizeOptions, Nemotron3DiarPreset,
};

use crate::local_asr::{emit_progress, model_root, SAMPLE_RATE};
use crate::model_download::{ensure_pinned_file, PinnedFile, HUGGING_FACE};

/// The Q8_0 build transcribe.cpp ships: the same DER as BF16 on AMI (9.22%
/// vs 9.21%) at half the size, and faster on Apple CPUs.
const NEMOTRON_DIARIZATION: PinnedFile = PinnedFile {
    repo: "handy-computer/Nemotron-3-Diarization-gguf",
    revision: "dfb4385f5adcd8a108821404b787dbf3835b4590",
    path: "Nemotron-3-Diarization-Q8_0.gguf",
    sha256: "8bb6dbb3de10c94f2b413e83e0219f6a7c4a86e3a9be3074e2b46e17b9770028",
    size: 108_664_384,
};

/// One speaker turn, in samples at 16 kHz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeakerSegment {
    pub start: u64,
    pub end: u64,
    pub speaker_id: usize,
}

/// Resolve (downloading on first use) the diarization model file.
pub(crate) async fn resolve_diarizer(window: &tauri::Window) -> Result<PathBuf> {
    let directory = model_root(window, "nemotron-diarization")?;
    tokio::fs::create_dir_all(&directory).await?;
    let file = directory.join(NEMOTRON_DIARIZATION.file_name());
    ensure_pinned_file(
        &crate::http::http_client(),
        HUGGING_FACE,
        &NEMOTRON_DIARIZATION,
        &file,
        &|message| {
            let _ = emit_progress(window, message);
        },
    )
    .await?;
    Ok(file)
}

/// Diarize 16 kHz mono samples. Speaker ids count from 0 in order of first
/// appearance.
pub(crate) fn diarize(file: &Path, audio: &[f32]) -> Result<Vec<SpeakerSegment>> {
    if !file.is_file() {
        return Err(anyhow!(
            "Diarization model path must be a file: {}",
            file.display()
        ));
    }
    let model = Model::load(file)
        .with_context(|| format!("Failed to load the diarization model '{}'", file.display()))?;
    let mut session = model
        .diarize_session()
        .context("Failed to start a diarization session")?;
    let options = DiarizeOptions {
        // The offline operating point: a 30 s look-ahead, the lowest DER.
        family: Some(DiarizeExtension::Nemotron3Diar(
            Nemotron3DiarDiarizeOptions {
                preset: Some(Nemotron3DiarPreset::VeryHighLatency),
            },
        )),
    };
    let segments = session
        .run(audio, &options)
        .map_err(|error| anyhow!(error))
        .context("Nemotron 3 diarization failed")?;
    Ok(to_speaker_segments(&segments))
}

/// transcribe.cpp's millisecond turns, grouped by speaker, as time-ordered
/// sample ranges.
fn to_speaker_segments(segments: &[transcribe_cpp::SpeakerSegment]) -> Vec<SpeakerSegment> {
    let samples_per_ms = SAMPLE_RATE as u64 / 1000;
    let mut out: Vec<SpeakerSegment> = segments
        .iter()
        .filter(|segment| segment.speaker_id >= 0 && segment.t1_ms > segment.t0_ms)
        .map(|segment| SpeakerSegment {
            start: segment.t0_ms.max(0) as u64 * samples_per_ms,
            end: segment.t1_ms.max(0) as u64 * samples_per_ms,
            speaker_id: segment.speaker_id as usize,
        })
        .collect();
    out.sort_by_key(|segment| (segment.start, segment.speaker_id));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(t0_ms: i64, t1_ms: i64, speaker_id: i32) -> transcribe_cpp::SpeakerSegment {
        transcribe_cpp::SpeakerSegment {
            t0_ms,
            t1_ms,
            speaker_id,
            ..Default::default()
        }
    }

    #[test]
    fn turns_become_time_ordered_sample_ranges() {
        let segments = to_speaker_segments(&[
            turn(0, 1_000, 0),
            turn(2_000, 2_500, 0),
            turn(900, 2_100, 1),
        ]);
        let ranges: Vec<(u64, u64, usize)> = segments
            .iter()
            .map(|segment| (segment.start, segment.end, segment.speaker_id))
            .collect();
        assert_eq!(
            ranges,
            vec![(0, 16_000, 0), (14_400, 33_600, 1), (32_000, 40_000, 0)]
        );
    }

    #[test]
    fn empty_and_unlabelled_turns_are_dropped() {
        assert!(to_speaker_segments(&[turn(500, 500, 0), turn(0, 100, -1)]).is_empty());
    }

    /// Writes the turns for a recording as JSON lines
    /// (`DIARIZATION_TEST_AUDIO`, `NEMOTRON_DIARIZATION_MODEL`, output to
    /// `DIARIZATION_TEST_OUT`), for scoring against a reference outside the
    /// test.
    #[test]
    #[ignore = "needs the model and a recording"]
    fn diarize_a_recording() {
        let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        let audio =
            crate::local_asr::load_audio_16k_mono(Path::new(&var("DIARIZATION_TEST_AUDIO")))
                .unwrap();
        let seconds = audio.len() as f32 / SAMPLE_RATE as f32;
        let model = PathBuf::from(var("NEMOTRON_DIARIZATION_MODEL"));
        let started = std::time::Instant::now();
        let segments = diarize(&model, &audio).unwrap();
        let elapsed = started.elapsed().as_secs_f32();
        let speakers = segments
            .iter()
            .map(|segment| segment.speaker_id)
            .collect::<std::collections::BTreeSet<_>>();
        eprintln!(
            "{} turns, {} speakers, {:.0}x real time",
            segments.len(),
            speakers.len(),
            seconds / elapsed
        );
        let lines: Vec<String> = segments
            .iter()
            .map(|segment| {
                format!(
                    r#"{{"start":{},"end":{},"speaker":{}}}"#,
                    segment.start as f32 / SAMPLE_RATE as f32,
                    segment.end as f32 / SAMPLE_RATE as f32,
                    segment.speaker_id
                )
            })
            .collect();
        std::fs::write(var("DIARIZATION_TEST_OUT"), lines.join("\n")).unwrap();
    }
}
