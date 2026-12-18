"""A CPU-bound stand-in for "another app the user is working in" (the idea of tools/resources.py BENCH).

    python cpubench.py <seconds>

Runs fixed-size work units back to back for <seconds> at normal priority, single-threaded, and prints
a JSON list of [start, end] time.perf_counter() pairs (QueryPerformanceCounter: the same clock in every
process, so the harness can line the units up with what the app was doing).
"""
import json
import sys
import time

secs = float(sys.argv[1])
out = []
t_end = time.perf_counter() + secs
while time.perf_counter() < t_end:
    t = time.perf_counter()
    x = 0
    for i in range(400_000):
        x += i * i % 7
    out.append([t, time.perf_counter()])
print(json.dumps(out))
