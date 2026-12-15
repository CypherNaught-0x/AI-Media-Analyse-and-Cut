[![Build and Release](https://github.com/CypherNaught-0x/AI-Media-Analyse-and-Cut/actions/workflows/build.yml/badge.svg)](https://github.com/CypherNaught-0x/AI-Media-Analyse-and-Cut/actions/workflows/build.yml)

# AI Media Cutter

**AI Media Cutter** is a cross-platform desktop app that turns long recordings into finished
edits. It transcribes a video or audio file, lets you cut the video by editing the transcript,
and finds the moments that work as shorts, then exports them as framed, captioned 9:16 clips.
Transcription runs on your machine (Nemotron 3.5, Cohere Transcribe 2, Parakeet, CrisperWhisper,
Apple Speech) or in
the cloud via OpenRouter (optionally EU-only); an LLM of your choice (OpenRouter, Google Gemini
or any OpenAI-compatible endpoint) handles cleanup, translation and clip selection.

![Source page: pick a recording and choose how to transcribe it](dev-resources/preview_1.png)

## Key Features

### Transcribe

*   **Quick setup wizard**: On first start the app checks what your machine can run (memory, GPU, disk) and walks you through the speech engine, AI provider, EU-only routing and language. Run it again from Settings.
*   **Nemotron 3.5 Transcribe (recommended)**: NVIDIA's 30B speech-LLM, on your machine or in the cloud via OpenRouter: punctuated transcripts in ~40 languages with word timings, speaker labels and glossary-aware spelling. See [Nemotron 3.5 Transcribe](#nemotron-35-transcribe).
*   **Cohere Transcribe 2**: Cohere's open 2B speech model, linked into the app: very accurate punctuated transcripts in 14 languages with 10 ms word timings, about 30x real time on an M3 Pro and a 2.4 GB download. See [Cohere Transcribe 2](#cohere-transcribe-2).
*   **Six speech engines**: Nemotron 3.5, Cohere Transcribe 2, Parakeet, CrisperWhisper (verbatim, keeps every "um"), Apple Speech (macOS 26+, very fast) and Cloud speech-to-text. Engines without speaker labels of their own get them from [Nemotron 3 Diarization](#speaker-labels). See [Transcription Backends](#transcription-backends).
*   **Composable pipelines**: Run the engine alone, the LLM alone, or a hybrid where the LLM tidies or merges with the engine's transcript. Every pipeline works with every engine.
*   **OpenRouter with EU-only routing**: One key for cloud speech-to-text and the AI features; optionally keep every request in Europe (`eu.openrouter.ai`). See [Cloud speech-to-text](#cloud-speech-to-text-openrouter).
*   **Context and glossary**: Describe the recording and list names or jargon to steer spelling.
*   **Silence trimming**: Long pauses can be removed from the audio before it is transcribed.

### Edit

*   **Text-based editing**: Delete a line from the transcript and that part is cut from the video.
*   **Filler word removal**: Drop "um", "uh" and vocal events; with a verbatim engine they are cut from the video too, not only from the text.
*   **Transcript editor**: Search and replace (whole word optional), split a segment at an exact audio point, merge or delete several segments at once (Shift+Click), and preview each segment's audio or video.
*   **Speakers**: Rename speakers globally, hide them, or solo one with Shift+Click.
*   **Real-time preview**: The built-in player skips deleted segments, so you hear the final cut.
*   **Blacklist warnings**: Words from language-specific blacklist files are flagged in the transcript review.
*   **Translation**: Translate transcripts into 15+ languages while keeping the original timestamps.

![Transcript editor with speakers, search and export controls](dev-resources/preview_2.png)

### Viral clips and vertical shorts

*   **Clip finder**: The AI picks the moments that work as standalone shorts (TikTok, Shorts, Reels), ranked by a score built from hook, standalone, emotion and info ratings plus transcript signals. Clips start and end on segment boundaries; long recordings are searched in overlapping parts.
*   **Smart splicing and looped shorts**: Combine separate moments (e.g. a cold-open hook), or open on the resolution and end on a line that leads back into it, so the replay feels continuous.
*   **Clip text and word cuts**: Read each clip's words, follow the spoken word during preview, correct a word (the fix reaches the transcript, subtitles and captions), or cut single words out of one clip.
*   **Auto edit**: An LLM cuts false starts, repetitions and asides from new clips; every cut shows its reason and can be restored.
*   **Tightening**: Off, Chill, Punchy or Hyper shortens pauses (measured from the audio) and removes fillers and stutters.
*   **Vertical 9:16 export**: Face detection and a camera planner follow whoever is speaking, with smoothed pans, word-by-word burned-in captions, morph cuts (RIFE frame interpolation), punch-ins and listener cutaways to hide jump cuts, a choice of splice transitions, loudness normalised to about -14 LUFS, and a cover image per clip. See [Vertical shorts (9:16)](#vertical-shorts-916).
*   **Face review**: Detected faces are grouped into people across camera angles; choose who to follow, name them, or ignore a face (e.g. one on a TV).
*   **Saved with the recording**: Clips, word cuts and face choices are stored next to the transcript and come back when you reopen the file.

![Viral clips with 9:16 framing, captions and score breakdowns](dev-resources/preview_clips.png)

### Podcast and export

*   **Podcast**: Condense the recording into an episode of the length you want, then rearrange its segments.
*   **Export**: The cut video (High, Balanced or Draft quality, with optional padding around each cut), subtitles as SRT, VTT or TXT on the source or the cut timeline, with a validator for line length, duration and reading speed.
*   **Private by default**: API keys live in the system keychain, and with an on-device engine and the *Speech Engine Only* pipeline nothing leaves your machine.

![Quick setup: the app checks the machine and recommends a speech engine](dev-resources/preview_setup.png)

## Installation

### Download & Install

You can download the latest version for Windows and MacOS from the releases page:

👉 **[Download Latest Release](https://github.com/CypherNaught-0x/AI-Media-Analyse-and-Cut/releases/latest)**

#### Windows

1. Download the `.msi` installer (e.g., `ai-media-cutter_x.x.x_x64_en-US.msi`).
2. Run the installer.
3. **SmartScreen Warning**: You may see a "Windows protected your PC" popup because the app is not signed.
   * Click **"More info"**.
   * Click **"Run anyway"**.

#### MacOS

1. Download the `.dmg` file (e.g., `ai-media-cutter_x.x.x_aarch64.dmg`). macOS builds are provided for Apple Silicon only.
2. Drag the app to your **Applications** folder.
3. If you get an "App is Damaged and can't be opened" error run `xattr -dr com.apple.quarantine /Applications/ai-media-cutter.app`
4. **"Unidentified Developer" Warning**:
   * **Right-click** the app in Finder and select **Open**.
   * Click **Open** in the dialog.
   * *Alternatively*: Go to **System Settings > Privacy & Security** and click **Open Anyway**.

### Prerequisites

*   **FFmpeg**: The application requires FFmpeg for media processing. It will attempt to download it automatically on first run, or you can install it manually and add it to your PATH.
*   **Python 3.10+** *(optional)*: Only needed for the CrisperWhisper backend, which the app installs into its own virtual environment on request. See [CrisperWhisper](#crisperwhisper).

### Building from Source

1.  **Install Rust**: [https://rustup.rs/](https://rustup.rs/), plus **CMake** and a C++ compiler
    (Xcode command line tools, Visual Studio Build Tools, or `build-essential`): the Cohere
    engine compiles transcribe.cpp from source.
2.  **Install Node.js**: [https://nodejs.org/](https://nodejs.org/) (v18+)
3.  **Install pnpm**: `npm install -g pnpm`
4.  **Clone the repository**:
    ```bash
    git clone https://github.com/CypherNaught-0x/AI-Media-Analyse-and-Cut.git
    cd AI-Media-Analyse-and-Cut
    ```
5.  **Install dependencies**:
    ```bash
    pnpm install
    ```
6.  **Run in development mode**:
    ```bash
    pnpm tauri dev
    ```
7.  **Build for production**:
    ```bash
    pnpm tauri build
    ```

#### Regenerating the preview screenshots

The preview images above are generated from the live UI (with mocked backend data, see
[`src/demo/screenshotDemo.ts`](src/demo/screenshotDemo.ts)). With [`just`](https://github.com/casey/just) installed, run:

```bash
just screenshots
```

## Testing

The project includes a comprehensive test suite, including unit tests and integration tests.

### Running Tests

To run everything CI checks — ESLint, type-checking of the app and the specs,
`cargo fmt`, clippy and all tests — use [`just`](https://github.com/casey/just):

```bash
just check
```

`just --list` shows the individual recipes (`lint`, `typecheck`, `test`, `clippy`, …).

To run only the Rust tests (unit and integration):

```bash
cd src-tauri
cargo test
```

### Integration Tests

The integration tests include:
*   **Mock Tests**: Verify the application logic against simulated API responses.
*   **Real Pipeline Tests**: Run the full transcription, translation, and clip generation pipeline against a real API.

To run the **Real Pipeline Tests**, you need to configure the environment variables `TEST_API_KEY`, `TEST_BASE_URL`, and `TEST_MODEL` (or create a `.env` file in `src-tauri/`). See `src-tauri/.env.example` for a template.


If these variables are not set, the real pipeline tests will be skipped automatically.

### CrisperWhisper Tests

The word-to-segment mapping is covered by ordinary unit tests that replay **real captured model
output** (`dev-resources/test-data/crisperwhisper_large_words.json`), so they need no Python
environment or model weights and run as part of `cargo test`.

Live tests that load the actual model live in `src-tauri/tests/crisper_integration.rs`. They
transcribe `dev-resources/test-data/test_podcast.m4a` and check the result against
`gold_standard_transcript.json` — word-timing monotonicity, verbatim filler capture, that
filler removal leaves a cuttable gap, and that `intended` mode is clean.

```bash
cd src-tauri
cargo test --test crisper_integration -- --nocapture
```

They use the environment the app manages, or `CRISPER_TEST_PYTHON=/path/to/venv/bin/python3`.
`CRISPER_TEST_MODEL` picks the size (default `small`, ~1 GB, rather than `large`'s ~2.2 GB).
**If no CrisperWhisper environment is present, every one of them skips**, so `cargo test` stays
green on a machine that has never set one up.

## How to Use

1.  **Quick setup**: on first start the setup wizard recommends a speech engine for your
    machine (Nemotron 3.5 where a GPU holds it, otherwise Cohere Transcribe 2, Nano below 8 GB
    of memory) and sets up an AI provider. Skip it and configure things in Settings instead, or
    run it again from Settings → Transcription defaults → **Run setup wizard**.

    **Configure API** *(not needed for on-device engines with the Speech Engine Only pipeline)*:
    *   Click the "Configure" button or go to Settings.
    *   Pick a provider: **OpenRouter** (one key for cloud speech-to-text and the AI features,
        with optional EU-only routing), **Google Gemini**, or any **Custom** OpenAI-compatible
        endpoint.
    *   Enter your **Google Gemini API Key** (recommended, free tier available) or OpenAI API Key.
        It is stored in the system keychain (macOS Keychain, Windows Credential Manager, or the
        Secret Service on Linux), not in the app's settings; keys saved by earlier versions are
        moved there automatically. On macOS, unsigned builds may ask for your login password to
        allow access after an update.
    *   You can use any OpenAI compatible endpoint that supports audio processing.
    *   Select your desired model.

2.  **Load Media**: 
    *   Click "Browse" to select a media file.
    *   Supports **Video** (MP4, MKV, MOV, AVI, WEBM) and **Audio** (MP3, WAV, AAC, FLAC, OGG).

3.  **Analyze**:
    *   Pick a **Transcription Pipeline**, and — for anything other than *LLM Only* — a **Local Engine**. See [Transcription Backends](#transcription-backends).
    *   (Optional) Enter **Context** (e.g., "A coding tutorial about Rust") to help the AI understand the topic.
    *   (Optional) Add **Glossary** terms for specific names or acronyms.
    *   (Optional) Toggle **Remove Filler Words** to automatically clean up "um", "uh", and non-voice sounds.
    *   Click **Analyze Media**. The AI will transcribe the content and identify speakers.

    Context, glossary and speaker count are only sent to a remote model, so they are disabled
    for *Local Only*.

4.  **Edit**:
    *   **Remove Segments**: Delete lines from the transcript to remove those sections from the video.
    *   **Multi-Select**: Hold **Shift** and click multiple segments to select them. Use the floating toolbar to **Merge** or **Delete** them all at once.
    *   **Preview**: Use the built-in video player to preview your cuts. It automatically skips deleted segments during playback.
    *   **Silence Removal**: The app automatically filters out silent parts based on audio analysis (configurable minimum duration).
    *   **Rename Speakers**: Click on speaker names (e.g., "Speaker 1") to rename them globally.
    *   **Blacklist Warnings**: Review filter results now also include word-level blacklist matches. The transcript panel shows a summary, and each affected segment shows the matched word(s).

5.  **Translate** (Optional): 
    *   Select a target language from the dropdown (e.g., 🇪🇸 Spanish).
    *   Click the Translate button.
    *   Switch between "Original" and translated versions to verify.

6.  **Find Clips**:
    *   Open the **Viral Clips** tab, set the count and length range, and optionally a topic.
    *   Under **Style**, optionally enable **Looped shorts** or **Auto edit**, and pick a
        **Tightening** level. **Smart splicing** and **Trim edge silence** are under *Advanced*.
    *   Turn on **Vertical 9:16** for portrait exports, with **Captions** and **Transitions**.
    *   Click **Find clips**. Long recordings are analysed in overlapping parts and the best
        non-overlapping clips are kept.
    *   Each card shows the score, the hook line, the ranges and the ratings. **Preview** plays
        the clip (framed for 9:16 when that is on), **Text** shows its words for corrections and
        cuts, **Start/End ◀ ▶** trims by one word, and the checkbox chooses what
        **Export selected** exports.

7.  **Make a podcast** (Optional): the **Podcast** tab condenses the recording into an episode
    of the length you want.

8.  **Export**:
    *   Click **Export video** to render the final edited video based on your transcript.
    *   Use the **SRT / VTT / TXT** buttons to export subtitles.
    *   **Validate** checks line length, duration and reading speed.
    *   Pick the timeline first: *Source timeline* matches the media you selected, *Cut timeline* re-times the cues for the `_cut` file (which contains only the transcript segments, so it starts at the first cue) and saves them as `<name>_cut.srt` next to it.

## Transcription Backends

Two independent choices, made on the analysis panel (or as defaults in Settings): **which
pipeline** runs, and **which local engine** it runs on.

### Pipeline

| Pipeline | Runs | Needs | Notes |
| --- | --- | --- | --- |
| **LLM Only** | Remote | API key | Sends the audio to your API model. Uses context, glossary and speaker count. |
| **Speech Engine Only** | Engine | — | Runs just the speech engine. With an on-device engine nothing leaves the machine. (Formerly *Local Only*.) |
| **Hybrid Cleanup** | Both | API key | Keeps the engine's timings, then an LLM pass tidies wording and punctuation. |
| **Hybrid Merge** | Both | API key | The engine and the LLM both transcribe; merged onto the engine's timings. |

### Speech engine

Used by every pipeline except **LLM Only** — including both hybrids.

| Engine | Needs | Notes |
| --- | --- | --- |
| **Nemotron 3.5** (recommended) | GPU with ~16 GB+ (Apple Silicon: 24 GB+ memory) | NVIDIA's speech-LLM: most accurate, ~40 languages, speakers, follows the glossary. One-time download of 15-37 GB. |
| **Cohere Transcribe 2** (recommended for smaller machines) | — (fastest on Apple Silicon) | Very accurate, 14 languages, 10 ms word timings, speaker labels, verbatim or clean. No glossary. 2.4 GB (or 0.5 GB Nano) auto-download. |
| **Parakeet** | — | Parakeet TDT with word timestamps and speaker labels. Models auto-download. |
| **CrisperWhisper** | Python 3.10+ | Verbatim transcription with ~30 ms word timings. **English and German only**, non-commercial licence. |
| **Apple Speech** | macOS 26+ | macOS's own on-device model: very fast, ~45 locales, word timings. Not verbatim (drops fillers). |
| **Cloud** | OpenRouter key | Speech-to-text API via OpenRouter (Nemotron, Voxtral, Whisper, …). Optional EU-only routing. The only engine that uploads audio. |

The two axes are genuinely independent: the hybrid stages consume an opaque local transcript and
never know which engine produced it, so *Hybrid Merge + CrisperWhisper* is as valid a
combination as *Local Only + Parakeet*. Switching pipeline without changing the engine reuses
the cached local transcript instead of re-transcribing.

> Settings saved by earlier versions (which folded the engine into the pipeline as `parakeet` or
> `crisper`, and where the hybrids implied Parakeet) are migrated automatically on load.

### Nemotron 3.5 Transcribe

[Nemotron 3.5 Transcribe 30B-A4B](https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Transcribe-30B-A4B)
is a speech-LLM: a speech encoder feeds a 30B mixture-of-experts language model (about 4B
parameters active per token) that writes the transcript with punctuation. The encoder's CTC
head times every word and its speaker branch tells up to eight speakers apart. Because it reads
an instruction with the audio, the project **glossary** is passed in as "Context terms", which
steers how names and jargon are spelled. **Remove Filler Words** switches the instruction from
verbatim (fillers kept, so they can be cut) to readable.

It doesn't run on ONNX. It runs on NVIDIA's [NeMo-Speech.cpp](https://github.com/NVIDIA/NeMo-Speech.cpp)
(llama.cpp underneath). Press **Download** in Settings → Speech engines → Nemotron, or at the
end of the setup wizard. The app downloads the v0.3.0 release archive for your platform (Metal
on Apple Silicon, CUDA with an NVIDIA GPU, CPU otherwise) and the GGUF files from
[AtomicChat/NVIDIA-Nemotron-3.5-Transcribe-30B-A4B-GGUF](https://huggingface.co/AtomicChat/NVIDIA-Nemotron-3.5-Transcribe-30B-A4B-GGUF).
Every file is pinned by version or commit and verified by SHA-256, and interrupted downloads
resume. Nothing large downloads until you ask.

**Which build.** The app picks the decoder precision from your memory:

| Machine | Build | Download |
| --- | --- | --- |
| Apple Silicon, 32 GB+ / NVIDIA GPU with 22 GB+ | IQ4_NL | 21.3 GB |
| Apple Silicon, 24-31 GB | Q2_0_L (memory is tight) | 17.2 GB |
| NVIDIA GPU with 16-21 GB | Q2_0_L or Q2_0_M (small-GPU settings) | 15.2-17.2 GB |
| No usable GPU, 26 GB+ RAM | IQ4_NL (or Q2) on the CPU, slow | 15.2-21.3 GB |

On Apple Silicon the GPU may use only part of the memory (`nemo-speech doctor` reports
28.1 GiB of 36 GB on an M3 Pro), so the app sizes the build for three quarters of it. Q8_0, Q5_0_XL and IQ4_NL_L can be chosen in Settings.
According to the model card, every build from Q2_0_L up stays within 0.2 WER points of BF16 on
English, German, French and Spanish.

**Speed and accuracy** (M3 Pro, 36 GB, IQ4_NL on Metal): 10 minutes of a German four-person
panel took 270 s (2.2x real time; an hour is about 27 minutes), with every speaker kept and no
dropped passages; the 74 s English test clip matched the gold transcript word for word (fillers
aside). That makes it slower than CrisperWhisper and far slower than Apple Speech, in exchange
for the best transcript. The model is memory-mapped, so a first run after a restart also reads
the ~21 GB from disk.

The instruction always asks for speaker tags, even when speakers are not labelled: with the model
card's plain "verbatim" prompt, the model transcribed only one of two hosts and stopped early.

Recordings longer than 50 minutes are transcribed in chunks split at silences. Their speakers
are then labelled by [Nemotron 3 Diarization](#speaker-labels), because speaker numbers restart in
each chunk.

> **Licensing**: the weights are released under the [OpenMDW License 1.1](https://huggingface.co/AtomicChat/NVIDIA-Nemotron-3.5-Transcribe-30B-A4B-GGUF/blob/main/LICENSE)
> (permissive); NeMo-Speech.cpp is Apache-2.0.

### Cohere Transcribe 2

[Cohere Transcribe 2](https://huggingface.co/CohereLabs/cohere-transcribe-2.0) (Apache-2.0) is a
2B-parameter encoder-decoder ASR model for English, German, French, Spanish, Italian, Portuguese,
Dutch, Polish, Greek, Arabic, Chinese, Japanese, Korean and Vietnamese. It times every word at
10 ms from two heads on its own encoder, so no separate aligner runs.

It runs through [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp) (MIT, ggml),
which the app compiles in: Metal on Apple Silicon, the CPU on Windows, Linux and Intel Macs. The
Q8_0 GGUF from [handy-computer](https://huggingface.co/handy-computer/cohere-transcribe-2.0-gguf)
(2.4 GB; Nano: 0.5 GB) downloads on the first run, pinned by SHA-256, and resumes if interrupted.
Pick the size, language and speaker labels in Settings → Speech engines → Cohere Transcribe 2.

*   **Speakers**: the model has no diarization of its own; [Nemotron 3 Diarization](#speaker-labels)
    labels them.
*   **Fillers**: with *Remove filler words* on, the model writes its *clean* style (no "äh",
    repetitions or false starts); otherwise *verbatim*, so fillers can be cut from the video.
*   **No glossary or prompt**: the model takes none, so unusual names can come out misspelled
    (the itemis panel got "IT-Themes-Podium"). Nemotron or a hybrid pipeline use the glossary.
*   **Language**: the shared *Spoken language* setting; other languages run in its auto-detect mode.

Measured on an M3 Pro (36 GB), Q8_0:

| Test | Result |
| --- | --- |
| 74 s English two-speaker clip vs. the gold transcript | 1.3% WER (verbatim) |
| 62 min German panel, Metal | 110 s (34x real time), under 0.5 GB process memory |
| 5 min German, CPU only | 6x real time (2B and Nano); text identical to Metal |
| 10 min German, vs. Nemotron 3.5 on the same audio | 6% of words differ after spelling normalisation, mostly clean-style omissions; Nemotron took 152 s, Cohere 18 s |
| 5 min German, Nano vs. 2B | 1.3% of words differ; 75x real time on Metal |

### Speaker labels

Every engine without its own speaker labels (Cohere, Parakeet, CrisperWhisper, Apple Speech,
Cloud, and Nemotron on recordings it chunks) gets them from
[Nemotron 3 Diarization](https://huggingface.co/nvidia/Nemotron-3-Diarization) (OpenMDW-1.1),
NVIDIA's diarizer for up to 8 speakers, on your machine. It runs through transcribe.cpp, like
Cohere; the 109 MB Q8_0 GGUF from
[handy-computer](https://huggingface.co/handy-computer/Nemotron-3-Diarization-gguf) downloads on
first use, pinned by SHA-256.

It replaced Streaming Sortformer 4spk v2, which earlier versions used. Measured on an M3 Pro,
release build, both on the same audio:

| Test | Nemotron 3 Diarization | Sortformer v2 |
| --- | --- | --- |
| 74 s English two-speaker clip | 0.5 s (142x real time); every turn right | 3.5 s (21x); "Mm-hmm" and "But" on the wrong speaker |
| 10 min German, four speakers | 1.6 s (381x) | 22 s (27x); the same speaker turns, wrong in the two places they differ |
| 62 min German panel, four speakers | 9 s (400x) | 143 s (26x); merged two of the guests for long stretches |

NVIDIA reports a lower diarization error rate than Sortformer v2.1 as well (DIHARD III 12.7% vs.
19.1%, CALLHOME 9.1% vs. 10.3%).

Windows and Linux run it on the CPU. transcribe.cpp can also use Vulkan or CUDA there, but the
app does not enable them yet.

### Cloud speech-to-text (OpenRouter)

The **Cloud** engine sends the audio to OpenRouter's
[`/audio/transcriptions`](https://openrouter.ai/docs/api/api-reference/stt/create-transcription)
endpoint. It defaults to `nvidia/nemotron-3.5-transcribe` (about $0.12 per hour of audio) and
lists every speech-to-text model OpenRouter serves, with prices. Audio is uploaded as 16 kHz
MP3 in about 10-minute chunks split at silences, three at a time. The glossary is sent as
`keyterms`. Speakers are labelled by [Nemotron 3 Diarization](#speaker-labels) on your machine, so labels stay consistent
across chunks whichever provider handles the request.

The OpenRouter key has its own keychain entry. It is shared with the AI model when the AI
provider is OpenRouter, so a Gemini user can still transcribe through OpenRouter.

**EU only.** Turn on *Keep requests in the EU* to use
[`eu.openrouter.ai`](https://openrouter.ai/docs/guides/features/in-region-routing). Requests are
then decrypted and processed in Europe only, and fail rather than leave it. The setting applies
to cloud speech-to-text and, with the OpenRouter provider, to the AI model. Model lists come
from the EU endpoint. Notes:

*   Nemotron 3.5 Transcribe is **not** served in the EU region (as of November 2026). The EU
    default is Mistral's `voxtral-small-transcribe-3-0`.
*   OpenRouter offers in-region routing for Business and Enterprise accounts.

### CrisperWhisper

[CrisperWhisper 2.0](https://huggingface.co/nyralabs/CrisperWhisper2.0_large) transcribes
*what was actually said* — every filler, repetition, stutter and vocal event — and times it to
the word. That is what makes it useful for cutting: because the app knows exactly where each
"um" is, it can remove it from the video and not just from the text.

**English and German only.** The model card is published for `en` and `de`; the language
picker offers nothing else. For other languages, use the Parakeet engine or the LLM Only
pipeline.

Options (Settings → CrisperWhisper Settings):

*   **Model size** — `large` (most accurate), `medium` (best tradeoff), `turbo` (fastest), `small`.
*   **Mode** — *Verbatim* keeps fillers and disfluencies (best for cutting); *Intended* returns
    the clean, readable version the speaker meant (best for subtitles).
*   **Remove Filler Words** (analysis panel) — drops `[UM]` / `[UH]`. In verbatim mode the
    segment is split at the filler, so the excised span is cut from the exported video too.
*   **Remove Vocal Events** — same treatment for `[laughter]`, `[breath]`, `[cough]`, `[sigh]`, …
*   **Identify Speakers** — adds labels from [Nemotron 3 Diarization](#speaker-labels); CrisperWhisper itself does not diarize.
*   **Advanced** — inference backend, device, precision and a Python interpreter override.

Word timings are always requested: the editor cuts on them, and the model adds no measurable
overhead for them.

#### Setup and cross-platform support

CrisperWhisper ships only PyTorch and CTranslate2 weights — there is no ONNX or GGML export —
so it cannot run through the ONNX runtime the Parakeet backend uses. It runs instead through the
official `crisperwhisper` Python package in a private environment the app creates and manages
under its app-data directory. Press **Set up** in Settings; the app builds the virtual
environment and installs the package (several GB, mostly PyTorch).

*   **Requirement**: Python 3.10 or newer on your system. Settings reports the interpreter it
    found and why it is unusable if it is not.
*   **macOS, Windows, Linux**: the portable PyTorch backend, which runs on CPU or GPU.
*   **Linux x86_64 + NVIDIA**: the CTranslate2 backend is roughly 4–5× faster and is selected
    automatically when installed; its wheels exist only for that platform.
*   Already have `crisperwhisper` installed? Point **Python Interpreter** at that environment
    and the app will use it instead of creating its own.

Note on `python3`: on macOS the default `python3` is the 3.9 command-line-tools build, which is
below the 3.10 floor. Setup therefore also looks for `python3.14` … `python3.10` (and the `py`
launcher on Windows), so a Homebrew or python.org install is found automatically.

#### Speed

On the PyTorch backend the app decodes with its own loop
([`crisperwhisper_fast_engine.py`](src-tauri/resources/crisperwhisper_fast_engine.py)) instead of
HuggingFace `generate()`. The stock path re-ran the 32-layer encoder for every decode call and
for a redundant language detection, and needed eager attention in every layer only to read the
~10 alignment heads word timing uses. The app's loop encodes each 30 s window once, keeps a static
KV cache, runs SDPA attention, and computes attention weights for the alignment heads only.
Before decoding it checks its logits against HuggingFace's decoder and falls back to the stock
engine if they disagree (or for an untested `crisperwhisper` release).

Measured on an M3 Pro, `large`, word timings and repetition repair on:

| Engine | Device, precision | 74 s English clip | 10 min German panel |
| --- | --- | --- | --- |
| Stock (`generate()`) | CPU, float32 | 51.8 s | 560 s |
| Fast | CPU, float32 | 20.3 s | 227 s |
| Fast | CPU, int8_float16 | 16.9 s | 164 s |
| Fast | Apple GPU, float16 (**Auto**) | 9.8 s | 95 s (6.3x realtime) |
| Fast | Apple GPU, int8_float16 | 7.3 s | 70 s (8.6x realtime) |

In float32 and float16 the transcript has the same words as the stock engine's. On the CPU the
word timings are identical too; on the Apple GPU (float16), 6 of 2,076 word timings in the
German panel moved by 40-100 ms. **Auto** therefore picks the Apple GPU (MPS, float16) on
Apple Silicon and float32 on the CPU elsewhere; CUDA uses float16. The **int8_float16**
precision stores the decoder's weights as int8, which roughly halves (GPU) or quarters (CPU) the
bytes read per decoded token. On the German panel its word error rate stayed the same (16.7% on
the GPU, 16.6% on the CPU), and 5 (GPU) and 14 (CPU) of 2,076 words differed, mostly fillers and
punctuation. Because fillers are what CrisperWhisper is used for here, int8 is an option rather
than the default. bfloat16 changed the transcript and, on the CPU, ran slower, so it is not used.
Progress is reported per 30 s window with an estimate of the time left.

Running several 30 s windows as one batch was measured too. It isn't worth it on MPS: four
batched streams decode only 1.6x faster than one, because small-batch matmuls barely amortise
there, and splitting the audio would change the transcript at each split.

#### Hallucination mitigation without CTranslate2

`crisperwhisper` 2.0.1 imports `ctranslate2` at the top of its `hallucination` module, which a
PyTorch-only install doesn't have. The PyTorch backend only uses that module's pure-Python loop
detection, though, so the runner imports it against a placeholder `ctranslate2` (removed again
straight after, so backend detection still sees no CTranslate2). Repetition repair and
temperature fallback therefore stay on. Earlier versions turned both off and logged "hallucination
mitigation and temperature fallback are unavailable in this environment".

Do **not** `pip install ctranslate2` instead: upstream CTranslate2 is not the CrisperWhisper fork,
and model loading fails with a missing-API error. The app detects this case by checking for the
fork's APIs and will not offer the `ct2` backend for an upstream build.

> **Licensing**: the CrisperWhisper 2.0 weights are released under the Nyra Health
> **Non-Commercial Research License** — free for research and other non-commercial use, but
> commercial use requires a license from Nyra Health. The app itself remains MIT; this
> restriction applies to the downloaded model weights only.

### Apple Speech

On macOS 26 and newer the app can transcribe with the speech model built into macOS
(`SpeechAnalyzer` / `SpeechTranscriber`). It runs on-device, needs no Python or app-managed
model, and is the fastest engine: about 45-57x realtime on an M3 Pro (74 s in 1.7 s, 10 min of
German in 11 s). Each word comes with its time range.

*   **Languages**: ~45 locales (English, German, French, Spanish, Italian, Portuguese, Japanese,
    Korean, Chinese, Hindi and more). Settings lists them; *System language* follows macOS.
    macOS downloads each language's model once (German: ~13 s) on first use or via
    **Download** in Settings, and manages it from then on.
*   **Not verbatim**: fillers ("um", "Mhm") are dropped, so **Remove Filler Words** has nothing
    to cut. Use CrisperWhisper when you want to cut disfluencies out of the video.
*   **Identify Speakers** adds labels from Nemotron 3 Diarization, as for CrisperWhisper.

On the 10 min German panel excerpt it scored 15.4% WER against the hand-corrected transcript
(CrisperWhisper `large`: 16.7%, penalised for the repetitions it keeps; the reference is an
edited transcript, so treat both as relative numbers).

The API is Swift-only, so a small helper ([`apple-speech/main.swift`](src-tauri/apple-speech/main.swift))
is compiled by `build.rs`, embedded in the app, and driven out of process. Building it needs
Xcode or the Command Line Tools with the macOS 26 SDK; without them the app still builds and
simply doesn't offer the engine. Only the helper needs macOS 26: the app itself still runs on
older macOS versions, where the engine is not offered.

## Vertical shorts (9:16)

With **Vertical 9:16** on, clip exports become portrait videos named
`clip_NNN_<title>_9x16.mp4`, each with a `.jpg` cover next to it. Preview shows the planned
framing and captions live in a 9:16 frame before anything is rendered.

*   **Framing**: YuNet finds faces, which are bound to the transcript's speakers. A camera planner
    follows the current speaker with smoothed pans and keeps the framing steady across jump cuts
    when the same face is on both sides. Wide shots fall back to the whole picture over a blurred
    copy.
*   **Faces**: SFace embeddings group faces into people across camera angles. In the *Faces*
    panel you choose who to follow, assign a speaker, or ignore a face. The search runs on its
    own when the clips change.
*   **Jump cuts**: where tightening or word cuts jump forward, the render morphs across the cut
    (six frames from RIFE 4.9) when the speaker barely moved, otherwise it punches in or cuts
    away to a listener in the same shot for a moment.
*   **Splices** between separate moments use a transition: whip, blur zoom, blur cut, wipe, flash,
    dip to black, pixelate or iris. *Auto* lets the tightening level choose.
*   **Captions**: one to three words at a time, the spoken word highlighted, drawn by the app
    itself, so any FFmpeg build works.
*   **Audio** is normalised to about -14 LUFS, the level short-video platforms play at. Looped
    shorts get tight seams so the replay sounds like one cut.

The YuNet face detector ships with the app. SFace (39 MB) and RIFE (21 MB) download on first
use, pinned to a revision and checked by SHA-256.

## Transcript Blacklists

Language-specific blacklist files live in [`src/assets/transcript-blacklists/`](src/assets/transcript-blacklists/). Each file should use the language code as its filename, for example `de.txt`.

Rules:

*   One candidate term per line.
*   Matching is word-level only, not substring-based.
*   Leading and trailing punctuation is ignored during matching.
*   Multi-word entries are ignored by the matcher.

To extend blacklist coverage for another language, add a new `xx.txt` file in that folder. The frontend auto-discovers all available blacklist files at build time.

## Tech Stack

*   **Frontend**: Vue 3, TypeScript, Tailwind CSS
*   **Backend**: Rust (Tauri 2), FFmpeg, typed IPC bindings generated for the frontend
*   **On-device models**: ONNX Runtime (Parakeet, YuNet, SFace, RIFE),
    NeMo-Speech.cpp (Nemotron), transcribe.cpp (Cohere Transcribe 2, Nemotron 3 Diarization), a managed Python environment (CrisperWhisper), and a Swift
    helper for Apple Speech
*   **AI Integration**: OpenRouter, Google Gemini or any OpenAI-compatible API

## License

MIT

Third-party licences are checked in CI: `cargo deny check` (policy in
`src-tauri/deny.toml`) covers the Rust dependencies, and
[`src/assets/runtime-licenses.json`](src/assets/runtime-licenses.json) registers everything the
app downloads at runtime (FFmpeg, model weights, the CrisperWhisper Python environment). The
register's notices are shown under *Settings → Third-Party Models & Tools*; the CrisperWhisper
weights are the one licence exception (non-commercial).
