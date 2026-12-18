"""Speaker loopback (WASAPI, via pyaudiowpatch): keeps (perf_counter, rms) per ~10 ms block, nothing else.

Only loudness is kept, never the audio itself. Needs the speakers the app plays to to be the default
output device. Any other sound on the PC (music, a call) spoils the read-aloud timings; each sample
records whether it was quiet just before the measurement.
"""
from __future__ import annotations

import threading
import time

import numpy as np

TH = 0.002  # rms above this = sound


class Loopback:
    def __init__(self):
        import pyaudiowpatch as pa

        self.pa = pa.PyAudio()
        wasapi = self.pa.get_host_api_info_by_type(pa.paWASAPI)
        spk = self.pa.get_device_info_by_index(wasapi["defaultOutputDevice"])
        if not spk.get("isLoopbackDevice"):
            spk = next(lb for lb in self.pa.get_loopback_device_info_generator() if spk["name"] in lb["name"])
        self.rate, ch = int(spk["defaultSampleRate"]), int(spk["maxInputChannels"])
        self.blocks: list[tuple[float, float]] = []
        self.lock = threading.Lock()

        def cb(data, frames, t, status):
            x = np.frombuffer(data, dtype=np.float32)
            now = time.perf_counter()
            with self.lock:
                self.blocks.append((now, float(np.sqrt(np.mean(x * x))) if len(x) else 0.0))
                if len(self.blocks) > 200_000:
                    del self.blocks[:100_000]
            return (None, pa.paContinue)

        self.s = self.pa.open(format=pa.paFloat32, channels=ch, rate=self.rate, input=True,
                              input_device_index=spk["index"], frames_per_buffer=int(self.rate * 0.01),
                              stream_callback=cb)
        self.s.start_stream()
        self.name = spk["name"]

    def window(self, t0: float, t1: float) -> list[tuple[float, float]]:
        with self.lock:
            return [(t, r) for t, r in self.blocks if t0 <= t <= t1]

    def close(self) -> None:
        try:
            self.s.stop_stream()
            self.s.close()
            self.pa.terminate()
        except Exception:
            pass


def first_sound(blocks, t0: float) -> float | None:
    for t, r in blocks:
        if r > TH:
            return t - t0
    return None


def sound_at(blocks, t: float, span: float = 0.6) -> bool:
    """Was there sound within `span` s before t (speech has short natural pauses)?"""
    return any(r > TH for tt, r in blocks if t - span <= tt <= t)


def silence_onset(blocks, t0: float, min_quiet: float = 0.8, until: float | None = None) -> float | None:
    """Seconds from t0 to the end of the last sound before a quiet stretch of >= min_quiet s.
    0.0 if it was already quiet at t0; None if it never went quiet.
    `until`: when listening ended. Windows sends no blocks at all once nothing plays, so the last block isn't the end."""
    loud = [t for t, r in blocks if r > TH and t >= t0]
    end = until if until is not None else blocks[-1][0] if blocks else t0
    prev = t0
    for t in loud:
        if t - prev >= min_quiet:
            return max(0.0, prev - t0)
        prev = t
    if end - prev >= min_quiet:
        return max(0.0, prev - t0)
    return None


def gaps(blocks, t0: float, gap: float = 0.9) -> tuple[int, float]:
    loud = [t for t, r in blocks if r > TH and t >= t0]
    n, longest = 0, 0.0
    for a, b in zip(loud, loud[1:]):
        if b - a > gap:
            n += 1
        longest = max(longest, b - a)
    return n, longest
