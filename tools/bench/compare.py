"""Benchmark the Python and the Rust Yappr the same way, side by side.

Run it with a Python that has psutil, numpy, soundfile and pyaudiowpatch (the baseline checkout's venv
does), from the worktree root:

    <venv>\\Scripts\\python.exe tools\\bench\\compare.py ^
        --app python=<python checkout> ^
        --app rust=target\\release\\yappr.exe ^
        --rounds 4

Per app and round (apps interleaved A B, B A, A B, ...):
  session "cold": fresh data folder -> launch -> "Yappr started" (cold_start_s); voice preload;
                  idle snapshot ~--idle-after s after start (mem_idle_voice_ready_*); idle CPU over --idle-cpu-s.
  session "warm": same folder, second launch (warm_start_s); then dictations (short, 30 s) into a test
                  window; idle snapshot after the first dictation; CPU benchmark in another process idle vs.
                  during a 30 s dictation; wait for the speech model to unload (mem_idle_after_unload_*);
                  read aloud (short + long, with pause / resume / stop latencies from the speaker loopback);
                  a recorded meeting played in at --meeting-speed, stopped from the bar (stop -> notes).
Raw samples -> <out>/raw.jsonl; summary table -> <out>/summary.md; redacted app logs -> <out>/logs/.

Safety: every instance gets its own temp YAPPR_DATA_DIR and YAPPR_TEST_CHORD=alt+shift; only processes
this harness started (tracked by pid + creation time) are ever killed; one instance at a time; the fake
LLM on 127.0.0.1 stands in for any AI provider (YAPPR_API_KEY=test). See README.md.
"""
from __future__ import annotations

import argparse
import ctypes
import json
import os
import re
import shutil
import sys
import time
import traceback
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

sys.path.insert(1, str(HERE.parent))
import alone  # noqa: E402
import apps  # noqa: E402
import scenarios as sc  # noqa: E402
import summarize  # noqa: E402
import winsys  # noqa: E402
from fakellm import FakeLLM  # noqa: E402

REPO = HERE.parents[1]
# the dev checkout's test recordings (not in git): YAPPR_BENCH_TEST_DIR, else ../Voice-to-text/data/test
DEFAULT_TEST = Path(os.environ.get("YAPPR_BENCH_TEST_DIR") or REPO.parent / "Voice-to-text" / "data" / "test")
ALL = ["startup", "idle", "dictation", "foreground", "unload", "read", "meeting"]

# log lines kept as they are in <out>/logs; every other message is replaced by its word count
SAFE = [r"Yappr started", r"dictation [\d.]+s audio -> ready in", r"read \w+ at [\d.]+x: \d+ chars",
        r"read: \d+ chars selected", r"meeting chunk \d+ (transcribed|failed)", r"voice model loaded in",
        r"STT model (loaded in|unloaded)", r"hotkey \w+ \(recording=", r"window opened", r"meeting capture",
        r"already running", r"updates? ", r"notify: ✓ Pasted \d+ words?", r"^\s*File \"", r"Traceback",
        r"^\w+(Error|Exception)\b"]


def redact_log(src: Path, dest: Path) -> None:
    if not src.exists():
        return
    rx = [re.compile(p) for p in SAFE]
    out = []
    for ln in src.read_text(encoding="utf-8", errors="replace").splitlines():
        if any(r.search(ln) for r in rx):
            out.append(ln if not ln.lstrip().startswith(("File", "Traceback")) else ln[:200])
            continue
        m = re.match(r"^(\S+ \S+ \w+ \S+?:?) (.*)$", ln)  # "<date> <time> <LEVEL> <logger>:" + message
        if m:
            out.append(f"{m.group(1)} [redacted: {len(m.group(2).split())} words]")
        else:
            out.append(f"[redacted: {len(ln.split())} words]")
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text("\n".join(out) + "\n", encoding="utf-8")


def single_harness() -> bool:
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.CreateMutexW.restype = ctypes.c_void_p
    single_harness.h = k32.CreateMutexW(None, False, "Local\\YapprBenchHarness")
    return ctypes.get_last_error() != 183


def parse() -> argparse.Namespace:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--app", action="append", required=True,
                    help="label=path: python=<checkout> (uses <checkout>\\.venv) or rust=<yappr.exe>; "
                         "add ;venv=<dir> or ;kind=python|rust if needed")
    ap.add_argument("--rounds", type=int, default=1)
    ap.add_argument("--out", default="", help="output folder (default loop/evidence/bench/<timestamp>)")
    ap.add_argument("--label", default="", help="a line written at the top of summary.md (e.g. SMOKE TEST)")
    ap.add_argument("--metrics", default=",".join(ALL), help="comma list of: " + ",".join(ALL))
    ap.add_argument("--test-dir", default=str(DEFAULT_TEST), help="folder with short.wav, dictation30.wav, meet3\\ ...")
    ap.add_argument("--clips", default="short,dictation30", help="dictation clips (wav names in --test-dir)")
    ap.add_argument("--dictations", type=int, default=5, help="runs per clip per round (the first of an instance is warm-up)")
    ap.add_argument("--cleanup", choices=["off", "fake"], default="off",
                    help="AI cleanup of dictations: off, or through the local fake LLM")
    ap.add_argument("--unload-min", type=float, default=0.5, help="stt_idle_unload_min for the test instances")
    ap.add_argument("--meeting", default="meet3", help="folder under --test-dir with mic.wav + sys.wav")
    ap.add_argument("--meeting-speed", type=float, default=8.0)
    ap.add_argument("--meeting-bench-s", type=float, default=60.0, help="length of the CPU benchmark run during stop->notes")
    ap.add_argument("--notes-timeout", type=float, default=900.0)
    ap.add_argument("--idle-after", type=float, default=12.0, help="seconds after start for the voice-ready idle snapshot")
    ap.add_argument("--idle-cpu-s", type=float, default=30.0)
    ap.add_argument("--hz", type=float, default=20.0, help="memory sampling rate")
    ap.add_argument("--busy-pct", type=float, default=15.0, help="machine CPU%% above which a sample is flagged")
    ap.add_argument("--load-wait", type=float, default=60.0, help="seconds to wait for the machine to calm down before each measurement")
    ap.add_argument("--no-loopback", action="store_true", help="read-aloud timings from the app log only")
    ap.add_argument("--no-read-pause", dest="read_pause", action="store_false")
    ap.add_argument("--no-real-click", dest="allow_real_click", action="store_false",
                    help="never move the mouse; meeting start/stop only by posted clicks to our own bar")
    ap.add_argument("--contended", action="store_true",
                    help="mark every sample as contended (other experiments / their test instances share this PC)")
    ap.add_argument("--quiet-before-click", type=float, default=7.0)
    ap.add_argument("--start-timeout", type=float, default=90.0)
    ap.add_argument("--voice-timeout", type=float, default=60.0)
    ap.add_argument("--paste-timeout", type=float, default=60.0)
    ap.add_argument("--profile-base", default="", help="where the temp data folders go (default: %%TEMP%%)")
    ap.add_argument("--keep-profiles", action="store_true", help="don't delete the temp data folders (they hold transcripts)")
    a = ap.parse_args()
    a.metrics = [m.strip() for m in a.metrics.split(",") if m.strip()]
    bad = set(a.metrics) - set(ALL)
    if bad:
        ap.error(f"unknown metrics: {bad}")
    a._launches, a._bench_idle = {}, {}
    return a


def run_app_round(a, app: apps.AppSpec, rnd: int, out, llm: FakeLLM, lb, run_dir: Path) -> None:
    test = Path(a.test_dir)
    ctx = sc.Ctx(a, app, rnd, out, llm, lb, test, run_dir)
    settings = apps.base_settings(llm.base_url, Path("."), a.cleanup == "fake", a.unload_min)
    root = apps.new_profile_root(Path(a.profile_base) if a.profile_base else None, f"{app.label}-r{rnd}")
    prof = apps.Profile(root, settings)
    clips = [c.strip() for c in a.clips.split(",") if c.strip()]
    prof.set_mic(test / f"{clips[0] if clips else 'short'}.wav")
    env = {}
    if "meeting" in a.metrics:
        env = {"YAPPR_FAKE_MEETING": str(test / a.meeting), "YAPPR_FAKE_MEETING_SPEED": f"{a.meeting_speed:g}"}
    logs = run_dir / "logs"
    try:
        # ------------------------------------------------ session 1: cold start + idle
        ctx.session = "cold"
        inst = sc.launch(ctx, prof, env, "cold")
        if inst:
            try:
                if "idle" in a.metrics:
                    sc.wait_voice_ready(ctx, inst)
                    ctx.gate("idle", set(inst.mon.pids()))
                    sc.idle_snapshot(ctx, inst, "idle_voice_ready")
                    sc.idle_cpu(ctx, inst, a.idle_cpu_s)
                    ctx.gate_after("idle", set(inst.mon.pids()))
            except Exception as e:
                ctx.note(error=f"cold session: {e!r}", tb=traceback.format_exc()[-800:])
            finally:
                ctx.note(killed=inst.stop())
        time.sleep(2)
        needs_warm = {"dictation", "foreground", "unload", "read", "meeting"} & set(a.metrics) or "startup" in a.metrics
        if not needs_warm:
            return
        # ------------------------------------------------ session 2: warm start + everything else
        ctx.session = "warm"
        inst = sc.launch(ctx, prof, env, "warm")
        if not inst:
            return
        try:
            sc.wait_voice_ready(ctx, inst)
            tgt = None
            if {"dictation", "foreground"} & set(a.metrics):
                tgt = sc.PasteTarget(run_dir)
                try:
                    if "dictation" in a.metrics:
                        first = True
                        for clip in clips:
                            wav = test / f"{clip}.wav"
                            for i in range(a.dictations):
                                ctx.gate(f"dictation-{clip}", set(inst.mon.pids()))
                                res = sc.dictate(ctx, inst, tgt, clip, wav, i, first)
                                ctx.gate_after(f"dictation-{clip}", set(inst.mon.pids()))
                                if first and res and res["verified"]:
                                    time.sleep(5)
                                    sc.idle_snapshot(ctx, inst, "idle_after_dictation")
                                    first = False
                                time.sleep(1.0)
                    if "foreground" in a.metrics:
                        ctx.gate("foreground", set(inst.mon.pids()))
                        idle_m = sc.foreground_idle(ctx)
                        a._bench_idle[app.label] = idle_m
                        if "dictation" not in a.metrics:  # load the model first so the run isn't a cold one
                            sc.dictate(ctx, inst, tgt, "short", test / "short.wav", 0, True)
                        sc.foreground_dictation(ctx, inst, tgt, test / "dictation30.wav", idle_m)
                        ctx.gate_after("foreground", set(inst.mon.pids()))
                finally:
                    tgt.close()
            if "unload" in a.metrics:
                ctx.gate("unload", set(inst.mon.pids()))
                loads = inst.log.find(apps.RX["stt_loaded"], since=inst.t_launch)
                since = loads[-1][0] if loads else inst.t_launch  # the unload after the last load
                r = inst.log.wait_for(apps.RX["stt_unloaded"], a.unload_min * 60 + 60, since=since)
                if r:
                    time.sleep(2)
                    sc.idle_snapshot(ctx, inst, "idle_after_unload")
                else:
                    loaded = bool(inst.log.find(apps.RX["stt_loaded"], since=since))
                    ctx.emit("mem_idle_after_unload_ws_mb", None, "MB",
                             error="no 'STT model unloaded (idle)' line" + ("" if loaded else " (model was never loaded)"))
                ctx.gate_after("unload", set(inst.mon.pids()))
            if "read" in a.metrics:
                ctx.gate("read", set(inst.mon.pids()))
                sc.read_aloud(ctx, inst, "short", sc.SHORT_TEXT)
                time.sleep(1.5)
                sc.read_aloud(ctx, inst, "long", sc.LONG_TEXT)
                ctx.gate_after("read", set(inst.mon.pids()))
            if "meeting" in a.metrics:
                ctx.gate("meeting", set(inst.mon.pids()))
                sc.meeting(ctx, inst, test / a.meeting, a.meeting_speed)
                ctx.gate_after("meeting", set(inst.mon.pids()))
        except Exception as e:
            ctx.note(error=f"warm session: {e!r}", tb=traceback.format_exc()[-800:])
        finally:
            # anything our instance did that we didn't ask for = interference from another app on the chord
            def outside(hits):
                return sum(1 for t, _ in hits if not any(a - 0.5 <= t <= b + 1.0 for a, b in ctx.presses))
            ctx.note(unexpected_dictations=outside(inst.log.find(apps.RX["dictation"])),
                     unexpected_hotkey_starts=outside(inst.log.find(r"hotkey start\b")),
                     dictations_driven=len(ctx.presses))
            ctx.note(killed=inst.stop(), errors_in_log=len(inst.log.find(apps.RX["error"])))
    finally:
        redact_log(prof.log, logs / f"{app.label}-r{rnd}-yappr.log")
        if not a.keep_profiles:
            shutil.rmtree(root, ignore_errors=True)


def main() -> None:
    a = parse()
    if not single_harness():
        sys.exit("another compare.py is running (one test instance at a time)")
    winsys.make_dpi_aware()
    specs = [apps.AppSpec.parse(s) for s in a.app]
    if len({s.label for s in specs}) != len(specs):
        sys.exit("app labels must differ")
    stamp = time.strftime("%Y%m%d-%H%M%S")
    run_dir = Path(a.out) if a.out else REPO / "loop" / "evidence" / "bench" / stamp
    run_dir.mkdir(parents=True, exist_ok=True)
    raw = open(run_dir / "raw.jsonl", "a", encoding="utf-8")

    def out(row: dict) -> None:
        raw.write(json.dumps(row, default=str) + "\n")
        raw.flush()
        if row.get("metric"):
            v = row.get("value")
            print(f"  [{row['app']} r{row['round']} {row['session']}] {row['metric']} = {v} {row.get('unit', '')}"
                  + (f"  ERROR {row['error']}" if row.get("error") else "")
                  + ("  (flagged: busy machine)" if row.get("load_flag") else "")
                  + ("  (warm-up)" if row.get("warmup") else ""), flush=True)
        elif row.get("kind") == "load":
            print(f"  load {row['phase']} {row['when']}: {row.get('total_cpu_pct')}% "
                  f"top: {', '.join(t['name'] for t in row.get('top', [])[:3])}", flush=True)

    llm = FakeLLM()
    lb = None
    if "read" in a.metrics and not a.no_loopback:
        try:
            import audio_probe
            lb = audio_probe.Loopback()
        except Exception as e:
            print(f"speaker loopback unavailable ({e!r}); read-aloud from log timings only")
    order = []
    for r in range(a.rounds):
        order += [(r + 1, s) for s in (specs if r % 2 == 0 else list(reversed(specs)))]
    meta = {"started": time.strftime("%Y-%m-%d %H:%M:%S"), "rounds": a.rounds, "label": a.label,
            "order": " ".join(f"{s.label}{r}" for r, s in order), "apps": [s.describe() for s in specs],
            "machine": {"logical_cpus": os.cpu_count()}, "metrics": a.metrics,
            "args": {k: v for k, v in vars(a).items() if not k.startswith("_")},
            "loopback": getattr(lb, "name", None),
            "settings_note": f"cleanup={a.cleanup}, stt_idle_unload_min={a.unload_min}, meeting={a.meeting}@{a.meeting_speed}x, "
                             f"test chord alt+shift, fake LLM on 127.0.0.1, auto_update off"}
    (run_dir / "run.json").write_text(json.dumps(meta, indent=2, default=str), encoding="utf-8")
    print(f"output: {run_dir}\norder: {meta['order']}", flush=True)
    try:
        for rnd, spec in order:
            waited = alone.wait({os.getpid()})
            print(f"== round {rnd}: {spec.label} (waited {waited:.0f} s for other copies)", flush=True)
            w = alone.Watch({os.getpid()})
            run_app_round(a, spec, rnd, out, llm, lb, run_dir)
            met = w.stop()
            out({"app": spec.label, "round": rnd, "kind": "note", "ts": time.time(), "other_copy_seen": met})
            if met:
                print("  another copy of Yappr ran during this round", flush=True)
            time.sleep(3)
    finally:
        raw.close()
        llm.close()
        if lb:
            lb.close()
        for f in run_dir.glob("read_*.txt"):
            f.unlink()
        meta["finished"] = time.strftime("%Y-%m-%d %H:%M:%S")
        meta["fake_llm_requests"] = {k: sum(1 for r in llm.requests if r["kind"] == k) for k in {r["kind"] for r in llm.requests}}
        (run_dir / "run.json").write_text(json.dumps(meta, indent=2, default=str), encoding="utf-8")
        rows, meta2 = summarize.load(run_dir)
        md = summarize.summarize(rows, meta2, a.label or "Yappr benchmark")
        (run_dir / "summary.md").write_text(md, encoding="utf-8")
        print(f"\nsummary: {run_dir / 'summary.md'}")


if __name__ == "__main__":
    main()
