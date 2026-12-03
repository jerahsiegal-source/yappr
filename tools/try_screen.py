"""Check screen context against a real window: speak, transcribe, clean, paste, like a dictation.

    python tools/try_screen.py "<window title part>" <out.png> "<sentence>" ["<sentence>" ...]

Each sentence is spoken with Yappr's own voice, then goes through the real pipeline Yappr runs after a
dictation: the foreground window is read in the background (ScreenReader), the speech is transcribed
(Transcriber), cleaned (Cleaner, with the AI if a key is set) and pasted. Prints what was heard, what was
pasted with and without screen context, and the time screen context added. Uses a throwaway dictionary.
Never presses Enter.
"""
import ctypes
import os
import subprocess
import sys
import tempfile
import time
from ctypes import wintypes
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
os.environ["YAPPR_DATA_DIR"] = tempfile.mkdtemp(prefix="yappr-screen-")

import numpy as np  # noqa: E402
from PIL import ImageGrab  # noqa: E402

from yappr.cleanup import Cleaner  # noqa: E402
from yappr.config import Store, data_dir  # noqa: E402
from yappr.llm import make_llm  # noqa: E402
from yappr.paste import paste_text  # noqa: E402
from yappr.screen import ScreenReader  # noqa: E402
from yappr.stt import Transcriber  # noqa: E402
from yappr.tts import Voice  # noqa: E402

user32 = ctypes.WinDLL("user32")
user32.GetForegroundWindow.restype = wintypes.HWND


def speak(voice: Voice, text: str) -> np.ndarray:
    a = voice.synth(text, "af_heart", 1.0)
    n = int(len(a) * 16000 / 24000)  # Kokoro speaks at 24 kHz, the speech model listens at 16 kHz
    a = np.interp(np.linspace(0, len(a) - 1, n), np.arange(len(a)), a).astype(np.float32)
    pad = np.zeros(8000, np.float32)
    return np.concatenate([pad, a, pad])


def main():
    title, out, sentences = sys.argv[1], sys.argv[2], sys.argv[3:]
    store = Store()
    s = store.settings
    llm = make_llm(s.llm_provider, s.llm_base_url, Store.get_api_key(s.llm_provider), s.llm_model,
                   s.price_in_per_m, s.price_out_per_m, data_dir() / "usage.jsonl")
    cleaner = Cleaner(llm if llm.available else None, store)
    print("AI cleanup:", "on" if llm.available else "off (no key)")
    stt = Transcriber(s.stt_model, s.stt_quantization, s.stt_threads, 0)
    stt.ensure_loaded()
    voice = Voice(Path(os.environ["LOCALAPPDATA"]) / "Yappr")  # the voice files Yappr already downloaded
    subprocess.run([sys.executable, str(Path(__file__).parent / "focus_window.py"), title], check=False)
    time.sleep(0.8)
    hwnd = user32.GetForegroundWindow()
    reader = ScreenReader()
    for sentence in sentences:
        audio = speak(voice, sentence)
        t_start = time.monotonic()
        fut = reader.start()  # dictation starts: the window is read while the user talks
        time.sleep(len(audio) / 16000)  # the user talking
        t_stop = time.monotonic()
        raw = stt.transcribe(audio)
        t0 = time.monotonic()
        terms = fut.result(timeout=0.25)
        t_wait = time.monotonic() - t0
        text, how = cleaner.clean(raw, terms)
        t_ready = time.monotonic()
        plain, _ = cleaner.clean(raw, None)
        t_plain = time.monotonic() - t_ready
        paste_text(" " + text, restore_after=0.5)
        print(f"\nsaid:    {sentence}\nheard:  {raw}\nwithout screen: {plain}\npasted: {text}  [{how}]")
        print(f"screen read ready {t_stop - t_start:.2f}s talk; waited {t_wait * 1000:.0f} ms after STT; "
              f"clean {t_ready - t0 - t_wait:.2f}s vs {t_plain:.2f}s without; "
              f"{len(terms['emails']) if terms else 0} emails, {len(terms['words']) if terms else 0} words kept in memory")
        time.sleep(1.0)
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    ImageGrab.grab((rect.left, rect.top, rect.right, rect.bottom), all_screens=True).save(out)


if __name__ == "__main__":
    main()
