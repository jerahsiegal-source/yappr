"""Run after cargo test --release -p yappr-core --test calendar_feed --no-run."""
import subprocess
import sys
import time
from pathlib import Path
import psutil

exe = max(Path("target/release").rglob("calendar_feed*.exe"), key=lambda p: p.stat().st_mtime)
for label, command in [
    ("Python", [sys.executable, str(Path(__file__).with_name("reference.py"))]),
    ("Rust", [str(exe), "--ignored", "--nocapture", "large_feed"]),
]:
    print(label, "host CPU before (%)", psutil.cpu_percent(interval=1))
    child = subprocess.Popen(command, stdout=subprocess.PIPE, text=True)
    proc = psutil.Process(child.pid)
    peak = 0
    while child.poll() is None:
        try:
            peak = max(peak, proc.memory_info().peak_wset)
        except psutil.NoSuchProcess:
            break
        time.sleep(.005)
    print(child.communicate()[0].strip())
    assert child.returncode == 0 and peak
    if label == "Rust":  # Python venv launcher spawns a separate interpreter.
        print("Rust peak working set in bytes", peak)
