"""A program in a console that writes down whether Ctrl+C interrupted it.

    python interrupt_target.py <result file>
"""
import sys
import time

out = sys.argv[1]
open(out, "w").write("running")
try:
    while True:
        time.sleep(0.1)
except KeyboardInterrupt:
    open(out, "w").write("interrupted")
