# Component notices

Yappr's code is under the [MIT license](../LICENSE). The Windows ZIP includes LICENSE, THIRD-PARTY.txt with Cargo dependency metadata and available notices, and the [ONNX Runtime](https://github.com/microsoft/onnxruntime) MIT license and third-party notices in ONNX-LICENSE.txt and ONNX-ThirdPartyNotices.txt.

The [installer](../install.ps1) fetches these components separately. Their upstream terms apply.

| Component | Use | License identified by the package |
|---|---|---|
| NVIDIA [Parakeet TDT 0.6B v2, ONNX conversion](https://huggingface.co/istupakov/parakeet-tdt-0.6b-v2-onnx) | English transcription | CC BY 4.0 |
| [Silero VAD, ONNX](https://huggingface.co/istupakov/silero-vad-onnx) | Speech detection | MIT |
| [Kokoro 82M v1.0, ONNX and voices](https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX) | Speech synthesis | Apache 2.0 |
| [eSpeak NG 1.52.0 source](https://github.com/espeak-ng/espeak-ng/tree/1.52.0) | Pronunciation through a dynamically loaded DLL and data files | GPL 3.0 |

The table that maps Windows time zone names comes from Unicode CLDR through the Python icalendar package, under the [Unicode licence](../crates/core/LICENSE-unicode-cldr). Packaging adds that file to THIRD-PARTY.txt.

Models use the Hugging Face cache. eSpeak NG is extracted beside the launcher from the upstream MSI. Review upstream terms and the generated notices before redistributing builds, especially the GPL component and its interaction with the app. Separate download alone does not resolve licensing obligations.
