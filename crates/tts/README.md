# Yappr read-aloud

Use one shared Voice and one Reader. The host owns settings, selection,
clipboard restoration, hotkeys and dictation state. Pass the current voice ID
and remembered speed to speak, and call set_speed when the preference changes.
Call interrupt_for_dictation before starting recording. The completion callback
runs on a worker and receives an error for a missing model or failed device.
On manual stop the caller owns the UI transition. The busy predicate suppresses
idle warming during recording. Preload with Arc<Voice>::preload_async after
startup. Pass clean_for_speech output to speak. Both samples and full reads use
the same API.

## Native files on Windows x64

Use absolute paths to trusted, installer-controlled DLLs. Do not search PATH or
the current directory. The Rust program uses no Python interpreter. On the
build machine extract these native files from the corresponding Windows x64
wheel archives (ZIP format), or use the same upstream native releases.

* onnxruntime 1.32.0 CPU package, onnxruntime/capi/onnxruntime.dll and
  onnxruntime_providers_shared.dll, plus LICENSE and ThirdPartyNotices.txt.
  Install the Microsoft Visual C++ x64 runtime. Initialize all ort consumers
  with the same DLL before the first inference session.
* sounddevice 0.5.6, _sounddevice_data/portaudio-binaries/libportaudio64bit.dll
  (non-ASIO build), plus PortAudio notices. Pass this file to Reader::new as a fallback. The primary output uses
  Windows shared-mode WASAPI directly, resolving the current default
  multimedia endpoint on each read.
* Install eSpeak NG separately. The tested espeakng-loader 0.2.4 archive
  contains espeakng_loader/espeak-ng.dll and the adjacent espeak-ng-data tree.
  Keep the GPL component outside the application payload. Supply that parent
  directory to Voice::new. eSpeak uses process-global state, so changes to
  this location take effect on restart.
* Voice::new takes the Kokoro snapshot directory first, then the eSpeak directory.
  Both engines use the same runtime via yappr-ort. Set ORT_DYLIB_PATH to an
  absolute file path or install onnxruntime.dll beside the executable. Resolve the Hugging Face cache snapshot for
  onnx-community/Kokoro-82M-v1.0-ONNX in the host. Use onnx/model_quantized.onnx
  and voices/<id>.bin for every ID in VOICES. The tested revision was
  1939ad2a8e416c0acfeecc08a694d14ef25f2231. The crate performs no downloads.
  vocab.txt is the token-index order of Kokoro v1's config vocabulary, with
  tilde placeholders for unused indices.

## Verification

Set YAPPR_DATA_DIR to an isolated scratch directory. Set KOKORO to the snapshot,
ORT_DYLIB_PATH to the runtime DLL, ESPEAK_DIR to the translator folder and
PORTAUDIO_DLL to the output library. Run from the workspace root.

    cargo test -p yappr-tts
    cargo clippy -p yappr-tts -- -D warnings
    cargo build --release -p yappr-tts --examples
    "Hello, how are you?" | target/release/examples/read_bench.exe play 1.3

Use the baseline environment with PYTHONPATH set to this repository root and
HF_HUB_OFFLINE=1 for the following offline comparison tools only.

    python tools/tts_samples.py python rust match
    python tools/tts_wer.py
    python tools/tts_compare.py precision
    python tools/tts_compare.py

Save JSON lines from the last three commands in loop/evidence/tts. The sample
index lists paired RMS-matched WAVs under ignored target/tts-samples. The WER
script uses the same canonicalization for both sides and divides the sum of
edit counts by the sum of reference words. The comparison uses fresh processes,
a 10 ms real-time pull sink, full short reads and the first 12 seconds of the
2,460-word input. Set LONG_SECONDS=1200 for full long listens. Sink times start
before cleaning and end on first buffer delivery. They exclude selection and
hardware latency. Use real loopback in the integrated app for hotkey timing.
