# Yappr in Rust: architecture and crate contracts

Yappr is one Windows executable, `yappr.exe`, built from a Cargo workspace. The Python package it replaces is
the reference for every behaviour: each Rust module names the Python module it ports, keeps its rules,
thresholds, wording and file formats, and ports its tests.

```
crates/yappr-core   platform-independent logic (settings, storage, text cleanup, meetings text, AI + calendar
                    clients, Google sign-in, DSP helpers). No Win32 UI. Unit-tested on any OS.
crates/yappr-asr    local speech-to-text: Parakeet TDT 0.6B v2 (int8 ONNX) + Silero VAD, via the `ort` crate.
crates/yappr-tts    local read-aloud: Kokoro 82M v1.0 (ONNX) + G2P, streaming playback (Reader).
crates/yappr-win    Windows platform: keyboard hook + hotkey state machine, SendInput, clipboard, UI Automation,
                    microphone + loopback capture, Credential Manager, registry, single-instance mutex.
crates/yappr        the app: wiring (port of app.py), the bar and meeting prompt (Win32), tray icon, the
                    WebView2 window process (`yappr.exe --window <page>`), the window API, the updater and the
                    update helper (`yappr.exe --update-helper <plan.json>`).
```

The exe itself needs no C++ runtime (`+crt-static`), so the update helper, a copy of it run from another
folder, works alone. The inference engine is Microsoft's own CPU build of `onnxruntime.dll`, the version the
Python app used, shipped next to the exe with the C++ runtime files it needs (`tools/get_onnxruntime.ps1` fetches
it, checks its pinned SHA-256 and Microsoft's signature). It's loaded by full path on first use. Linking the
engine into the exe made every launch slower (antivirus reads the whole file each time) and tied start-up to
DirectX files some PCs don't have.

## Process model

| Python | Rust |
|---|---|
| `pythonw -m yappr` (Tk bar, tray, models) | `yappr.exe` (one process) |
| `python -m yappr.hotkey_host` (keyboard hook, separate so a busy interpreter can't stall it) | a dedicated high-priority hook thread inside `yappr.exe` (no GIL: inference never blocks it) |
| `pythonw -m yappr.window` + pywebview (only while the window is open) | `yappr.exe --window <page>` + WebView2 (only while open), same named-pipe API |
| `python helper.py plan.json` (update helper, copied out of the install folder) | `yappr.exe --update-helper plan.json` (the running exe copied out of the install folder) |

## Shared rules for every crate

- Errors: `anyhow::Result`. Logging: the `log` crate (the app installs the file logger). Never log keys,
  transcripts, clipboard or screen text.
- Regexes: Python's `re` features (lookbehind, backreferences) → `fancy_regex`; plain ones may use `regex`.
  Keep each pattern's meaning exactly; port the Python tests for it.
- Threads, not async. `parking_lot` locks. `crossbeam-channel` where a queue is needed.
- File formats are the Python app's, byte-compatible where it matters (settings.json, dictionary.json,
  history.jsonl, usage.jsonl, meeting folders, state.json, update state), so upgrades keep all data and a
  rollback to the Python app can still read it.
- Environment variables keep their names and the `MURMUR_*` fallback: use `yappr_core::config::getenv`.

## yappr-core (owner: core helper)

Modules (each a port of the Python file in brackets; keep public names close to Python's):

- `config` (config.py) — DONE: `Settings`, `Entry`, `Store`, `Secrets` trait, `getenv`, paths, `migrate_from_murmur`.
- `difflib` — exact port of CPython `difflib.SequenceMatcher` (get_matching_blocks, get_opcodes, ratio, with the
  same junk/autojunk semantics) for `&[T: Eq + Hash]`, plus `ratio_str(a, b)` on chars. Results must equal Python's.
- `dsp` (audio.py + meeting.Resampler): `SR=16000`, `rms`, `find_cut`, `trim_silence`, `Resampler` (63-tap
  windowed-sinc low-pass + linear interpolation, streaming, identical maths).
- `storage` (storage.py): history append/read, `safe_name`, `new_meeting_dir`, `purge`, markers, `disk_usage`.
- `cleanup` (cleanup.py): `rule_clean`, `apply_dictionary`, `tidy`, `needs_llm`, `system_prompt`, `user_message`,
  `looks_like_cleanup`, `strip_wrappers`, `Cleaner::clean(raw, screen) -> (text, method)` over a `Chat` trait.
- (`speech_text` lives in yappr-tts, owned by the TTS helper.)
- `screen` (screen.py, logic only): `extract_terms`, `spelling_key`, `sounds_alike`, `screen_fix`, `apply_screen`,
  `ScreenTerms { emails, words }`.
- `learn` (learn.py, logic + watcher): `tokens`, `is_respelling`, `respellings`, `add_to_dictionary` (returns new
  entries + an undo closure), `Learner` driven through a `TextSource` trait (focused element / element text /
  same element), so yappr-win's UI Automation plugs in and tests use a fake.
- `llm` (llm.py): `Chat` trait (`chat(system_parts, user, kind, timeout_s, model, max_tokens) -> Result<String>`,
  `available()`), `OpenAiClient`, `ClaudeClient` (Messages API over HTTPS, same JSON body the SDK sends:
  1-hour prompt cache on the fixed system part, `thinking: disabled` + `output_config.effort: low` for kinds
  `dictation`/`test`), `make_llm`, `base_url_problem`, usage log writer (`usage.jsonl`, same fields), `usage_summary`,
  `plain_error`. No redirects are followed with a key attached. One retry on 429/5xx/connection errors for Claude.
- `meeting_text` (meeting.py text parts + api.parse_summary): `fmt_ts`, `merge_segments`, `event_info`, `event_block`,
  `SUMMARY_PROMPT`, `summarize_folder`, `unfinished_meetings`, `parse_summary`.
- `calendar` (calendar_watch.py): `parse_google_events`, `upcoming_events(ics_bytes, start, end)` (RRULE/RDATE/
  EXDATE/RECURRENCE-ID, TZID via Windows/IANA names, floating = local, all-day skipped, TRANSPARENT/CANCELLED
  skipped), `fetch_ics`, `CalendarWatcher` (poll thread, `next_event`, `current_event`, `refresh_now`, `last_error`).
- `google` (google_auth.py): `load_client`, `pkce_pair`, `GoogleAccount` (connect via loopback server + browser
  opener callback, access_token, get_json, disconnect/revoke), errors with the same user-facing wording.

## yappr-asr (owner: ASR helper)

```rust
pub struct AsrFiles { pub encoder: PathBuf, pub decoder_joint: PathBuf, pub vocab: PathBuf, pub vad: PathBuf }
pub struct Transcriber;               // Send + Sync, used through Arc
impl Transcriber {
    pub fn new(files: Box<dyn Fn() -> anyhow::Result<AsrFiles> + Send + Sync>, threads: usize, idle_unload_s: f64) -> Arc<Self>;
    pub fn ensure_loaded(&self) -> anyhow::Result<()>;    // load + warm-up (0.5 s of silence)
    pub fn preload_async(self: &Arc<Self>);
    pub fn loaded(&self) -> bool;
    pub fn pin(&self); pub fn unpin(&self);               // meetings pin the model
    pub fn unload(&self);
    pub fn set_idle_unload_s(&self, s: f64);              // 0 = never; idle watcher thread checks every 15 s
    pub fn transcribe(&self, audio16k: &[f32]) -> anyhow::Result<String>;            // trim_silence, <0.25 s -> ""
    pub fn transcribe_segments(&self, audio16k: &[f32]) -> anyhow::Result<Vec<(f64, f64, String)>>; // Silero VAD
}
pub struct BackgroundPriority;  // RAII guard: below-normal process priority while any guard lives (depth-counted)
pub fn fix_spacing(text: &str) -> String;
```
Numerics must match onnx-asr 0.12 on CPU: NumPy NeMo preprocessor (nemo128: preemph 0.97, n_fft 512, win 400
Hann centred, hop 160, mel fbank from onnx-asr's fbanks.npz, log(x + 2^-24), per-feature normalisation over
valid frames with (n-1) variance and +1e-5), TDT greedy decoding (blank id from vocab `<blk>`, durations from
the logits after the vocab, max 10 tokens per step), vocab `▁` → space and the same space-collapsing rule;
Silero: hop 512, context 64, threshold 0.5 / neg 0.35, `_merge_segments` with max_speech_duration_s=25,
min_silence_duration_ms=500, speech_pad 30 ms, min_speech 250 ms, batch size 1. Session options: CPU, no memory
arena for the ASR sessions, `intra_op_num_threads = threads`, `session.intra_op.allow_spinning = 0`; VAD 1 thread.
A run lock is held per inference call and per VAD segment, so a dictation can slip in between meeting segments.

## yappr-tts (owner: TTS helper)

```rust
pub const VOICES: &[(&str, &str)];        // the same 8 voices and labels as Python
pub const DEFAULT_VOICE: &str = "af_heart"; pub const SPEED_MIN: f64 = 0.8; pub const SPEED_MAX: f64 = 2.0;
pub fn clamp_speed(v: f64) -> f64;
pub struct VoiceFiles { pub model: PathBuf, pub voices_dir: PathBuf, pub espeak_dll: PathBuf, pub espeak_data: PathBuf, pub lexicon_dir: Option<PathBuf> }
pub struct Voice;   // Arc; load once, one synthesis at a time, cancellable (RunOptions terminate)
impl Voice {
    pub fn new(files: Box<dyn Fn() -> anyhow::Result<VoiceFiles> + Send + Sync>, threads: usize) -> Arc<Self>;
    pub fn loaded(&self) -> bool; pub fn ensure_loaded(&self) -> anyhow::Result<()>; pub fn preload_async(self: &Arc<Self>);
    pub fn synth(&self, text: &str, voice: &str, speed: f64) -> Result<Vec<f32>, SynthError>; // 24 kHz mono
    pub fn cancel(&self); pub fn keepalive(&self);
}
pub struct Reader;  // port of tts.Reader: producer thread + output stream, AHEAD_S 20 s, pause/resume, speed
impl Reader {
    pub fn new(voice: Arc<Voice>, get_voice: Box<dyn Fn() -> String + Send + Sync>, get_speed: Box<dyn Fn() -> f64 + Send + Sync>,
               on_error: Box<dyn Fn(&str) + Send + Sync>, busy: Box<dyn Fn() -> bool + Send + Sync>) -> Arc<Self>;
    pub fn speak(&self, cleaned_text: &str, t0: Option<Instant>) -> bool;
    pub fn stop(&self); pub fn toggle_pause(&self) -> bool; pub fn set_speed(&self, s: f64);
    pub fn active(&self) -> bool; pub fn paused(&self) -> bool; pub fn stats(&self) -> ReadStats;
}
```
Owns `speech_text` (port of speech_text.py: `clean_for_speech`, `chunks`, `Chunk { text, pause }`, `spoken_len`) and its tests. Output: WASAPI shared mode on the current default render device
(low latency), started/stopped on one audio thread.

## yappr-win (owner: platform helper)

- `hotkeys`: `HotkeyMachine` (exact port incl. tests), `KeyboardHook::start(on_event)` (WH_KEYBOARD_LL on its own
  thread at high priority, 100 ms resync of missed key-ups, `copy(vk)`, `reset()`, ignores events tagged
  `YAPPR_TAG`), events: `start, handsfree, stop, cancel, paste_last, read, read_pause, read_faster, read_slower`
  (`mask` handled inside). Chord from `YAPPR_TEST_CHORD` (default `ctrl+win`).
- `input`: `send_keys`, `tap_key`, `wait_modifiers_released`, `foreground_window`, `foreground_class`, `VK_*`.
- `clipboard`: `get_clipboard_text`, `set_clipboard_text(private)`, `snapshot_clipboard`, `restore_clipboard`,
  `paste_text(text, target: Option<isize>) -> bool` (pending-restore semantics), `copy_selection(press)`.
- `uia`: `focused()`, `same(a,b)`, `element_text(el)`, `window_text(hwnd, budget)` + an adapter implementing
  `yappr_core::learn::TextSource`.
- `capture`: `MicRecorder` (16 kHz mono f32, 100 ms blocks, level + segment callbacks, `YAPPR_FAKE_MIC` WAV),
  `input_devices()` (names compatible with the Python "Name, MME" values), `MeetingCapture` (mic + loopback,
  resampled to 16 kHz, `healthy()`, `devices`), `default_devices_signature()`.
- `secrets`: `CredentialStore` implementing `yappr_core::config::Secrets`, compatible with Python keyring's
  WinVaultKeyring (target `service` with UserName=user, else `user@service`; UTF-16 blob; same collision rule).
- `system`: single-instance mutex, start-with-Windows (Run key, Murmur migration), process priority, DPI,
  AppUserModelID, `open_path`, `open_url`, `focus_process_window`.
