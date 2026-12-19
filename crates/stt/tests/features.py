"""Generate numeric test data and verify the sparse filter bank."""
from pathlib import Path
import numpy as np
import onnx_asr.preprocessors as prep
from onnx_asr.preprocessors.numpy_preprocessor import NemoPreprocessorNumpy

bank = np.load(Path(prep.__file__).parent / "data/fbanks.npz")["nemo128"]
sparse = np.stack(np.nonzero(bank) + (bank[bank != 0],), axis=1).astype("<f4")
assert sparse.tobytes() == Path("crates/stt/src/mel.bin").read_bytes()
x = np.fromfile("target/corpus/005.f32", np.float32)
f, _ = NemoPreprocessorNumpy("nemo128")(x[None], np.array([len(x)]))
f.tofile("target/reference_features.f32")
