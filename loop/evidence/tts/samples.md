# Matched voice samples

Same text, same voice (Heart), matched volume. `python` is the f8eef60 baseline, `rust` is the candidate at 775dcb7. The number is the reading speed. FLAC is lossless and decodes to exactly the WAV that was scored.

The audio is in `Yappr-t3-loop-samples`, the folder next to this checkout. It is not in the branch, because the repository privacy scan and `.gitignore` reject every audio file. To recreate it, follow [the voice README](../../../crates/tts/README.md#verification).

Rendered 2026-12-18 with `tools/tts_samples.py`. Candidate renderer `read_bench.exe` SHA-256 `de93404729bc873b642a5c08e034e623393fc359addc0604fc506444a8826e29`, using the packaged `onnxruntime.dll` (`348c3d29...bc775f042`) and `espeak-ng.dll` (`e737572d...31307beb`). It calls the same speech code as the app; it is not a recording of the installed app.

Word errors when transcribed by Parakeet: python 21 of 1,448, rust 8 of 1,448 ([transcripts](wer.jsonl)). This measures clarity, not how natural it sounds. The owner decides that by listening.

| File | Seconds | SHA-256 |
|---|---|---|
| names-1.0-python.flac | 8.4 | `08e3337d7c84d14affee83a488ece0b964b9efed487d8f64a69f134415441b4e` |
| names-1.0-rust.flac | 7.9 | `0a99c51f63a737be9310435a6ecfa52bdc94a0f01c290ae196062a18726030a0` |
| names-1.3-python.flac | 6.9 | `7f95020dbd6fe0381b9287c15d52376dd2440a6af5e7d6f7273c2d348f74a568` |
| names-1.3-rust.flac | 6.6 | `8b34490033a7fb346c5a7e4081687daf04aac3382988004769f4a45bcbd05874` |
| numbers-1.0-python.flac | 13.6 | `2e57dd3fe8a287b65faba92cd1ffed7879d443f7e68bcb918c54a8b8695bbe73` |
| numbers-1.0-rust.flac | 12.0 | `36ee477e6707b44c80b59757b806d26ee35413339cce501bb60058500b2a19e6` |
| numbers-1.3-python.flac | 11.0 | `0e6067165ddf4679da576d759530ef13fff3f36a276d09094743fc152258d0a0` |
| numbers-1.3-rust.flac | 9.8 | `901b56bc0bb7844c5aeafe3e5ae753970c9a23df7b40880535722866774aabff` |
| prose-1.0-python.flac | 8.8 | `52fa1d8dc58d93d47ac1c5685b32ae3d34b04e2f52946a31316c74d555d104a5` |
| prose-1.0-rust.flac | 8.5 | `ebfd8a1bc5f2e8aa6d189febeeee471cbf285fefcf67453113e6af892610cf15` |
| prose-1.3-python.flac | 7.3 | `8ddadb5202e81c5e8c12c199803ced3da82f77c740b064f5fe760c6b78fb0e3f` |
| prose-1.3-rust.flac | 7.0 | `5b7430e9d872d40d799ba677b00ce8245e67a4d8ddcbe178d5754fd9d6dd64a0` |
| questions-1.0-python.flac | 6.8 | `ed12261278d42d1d3903cdf22059f3c149057cb99f4b56e5145ea3f6a5977ca8` |
| questions-1.0-rust.flac | 6.5 | `a92b3ac6401144df924ec8cf3c71beae6d076155e456c60a0ff9374f6030232a` |
| questions-1.3-python.flac | 5.7 | `4dbb2764d7892f8179851c5a5f5559200e952f5153dc9fbf36aad26065ef5567` |
| questions-1.3-rust.flac | 5.4 | `620c67a6d0b3c5dd6589389e52b907f49fc0560cdad202378138bb8b5f3bd3b2` |
| sustained-1.0-python.flac | 174.7 | `cba6389aecd89bdc543618bffada66a27ff5037903be889bd6a9346820a3a43b` |
| sustained-1.0-rust.flac | 172.8 | `500a1a986ba983064187cf88d3e4b9598662fcd00496f1eb492dc3332e0b859a` |
| sustained-1.3-python.flac | 142.8 | `f0bcf2621a082c564dc7d8fdba6a3414946329628fcacc7d9f6a9e74e1d0d258` |
| sustained-1.3-rust.flac | 141.1 | `b1d31bdce414c6a548f835ccbcf56edf4992b715524e469164b579a164301672` |
| technical-1.0-python.flac | 8.7 | `8baaf9b3336e7395c7ce996257a9e0fd1277de751feb9c64c5183973dccbf279` |
| technical-1.0-rust.flac | 8.4 | `85c4cdf514d2378c8f92420ba1011f46aecc5b7ae2c163f2543852723ee610ed` |
| technical-1.3-python.flac | 7.1 | `b57c63d3578ea8ba14634ebd6fae59f976f328e5f251467c4de1e04061c4b030` |
| technical-1.3-rust.flac | 6.9 | `74e231632a62572868b04b53477092c8e4ab2f406e7137627862c558a6a7a05b` |
