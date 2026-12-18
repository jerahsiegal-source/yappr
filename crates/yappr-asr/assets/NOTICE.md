# Third-party assets

## nemo128_fbank.bin

The NeMo 128-band mel filterbank used by the Parakeet preprocessor: a 257 x 128 little-endian `f32`
matrix (row-major, FFT bin x mel band), extracted unchanged from the `nemo128` array of
`onnx_asr/preprocessors/data/fbanks.npz` in onnx-asr 0.12 (https://github.com/istupakov/onnx-asr),
which is distributed under the MIT License:

```
MIT License

Copyright (c) 2025 Ilya Stupakov

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

The preprocessing, TDT decoding and Silero VAD segmentation code in `src/` is a port of onnx-asr's
Python implementation (same license and copyright notice as above).
