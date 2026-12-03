"""How much time screen context adds after the user stops talking (made-up dictations, real cleanup).

    python tools/time_screen.py [rounds]

1. Cleanup time on the same dictations with screen context off and on (alternating, so AI latency
   drift hits both alike): median and slowest. Includes on-screen terms close to what was said, so the
   AI prompt really grows.
2. How long reading windows takes (Yappr does this while the user talks; it only costs time at paste
   when the read is still running then, and is cut off after 0.25 s).
"""
import os
import statistics
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
os.environ["YAPPR_DATA_DIR"] = tempfile.mkdtemp(prefix="yappr-time-")

from yappr.cleanup import Cleaner  # noqa: E402
from yappr.config import Store, data_dir  # noqa: E402
from yappr.llm import make_llm  # noqa: E402
from yappr.screen import extract_terms  # noqa: E402

SCREEN = (Path(__file__).parent / "mail_target.html").read_text(encoding="utf-8") + \
         (Path(__file__).parent / "chat_target.html").read_text(encoding="utf-8")
SET = [
    "Hi Brian, thanks.",
    "Sure Sean, I'll loop in McKenzie today.",
    "Um so I think we should, you know, push the launch to Thursday because the deck isn't ready.",
    "Please copy bryan dot kim at example dot com and c dot moore at example dot com on the thread.",
    "Can you ask Kitlin to look at the numbers before Friday? Actually no, ask Brian instead.",
    "The meeting is at 3.",
    "Okay so first we fix the login bug, second we ship the update, and third we tell the customers.",
    "Her email is m dot low at example dot com, can you add her to the invite?",
    "I'm running late, start without me.",
    "So basically the plan is like we keep the price the same and, uh, add a yearly option.",
]


def pct(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(round(p * (len(xs) - 1))))]


def main():
    rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 3
    store = Store()
    s = store.settings
    llm = make_llm(s.llm_provider, s.llm_base_url, Store.get_api_key(s.llm_provider), s.llm_model,
                   s.price_in_per_m, s.price_out_per_m, data_dir() / "usage.jsonl")
    c = Cleaner(llm if llm.available else None, store)
    terms = extract_terms(SCREEN)
    off, on = [], []
    for r in range(rounds):
        for i, text in enumerate(SET):
            order = [(None, off), (terms, on)] if (r + i) % 2 == 0 else [(terms, on), (None, off)]
            for t, bucket in order:
                t0 = time.perf_counter()
                c.clean(text, t)
                bucket.append(time.perf_counter() - t0)
    d = [a - b for a, b in zip(on, off)]
    print(f"AI cleanup: {'on' if llm.available else 'off'}; {len(off)} dictations each way")
    print(f"off: median {statistics.median(off):.3f}s  p90 {pct(off, .9):.3f}s  max {max(off):.3f}s")
    print(f"on:  median {statistics.median(on):.3f}s  p90 {pct(on, .9):.3f}s  max {max(on):.3f}s")
    print(f"on - off: median {statistics.median(on) - statistics.median(off):+.3f}s  "
          f"p90 {pct(on, .9) - pct(off, .9):+.3f}s")
    t0 = time.perf_counter()
    for _ in range(200):
        from yappr.screen import apply_screen
        apply_screen(SET[3], terms)
    print(f"local matching: {(time.perf_counter() - t0) / 200 * 1000:.2f} ms per dictation")


if __name__ == "__main__":
    main()
