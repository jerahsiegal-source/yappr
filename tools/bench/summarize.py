"""Turn a raw.jsonl from compare.py into a markdown summary (median / p95 per metric per app).

    python tools/bench/summarize.py <run folder or raw.jsonl> [--title TEXT] [--include-flagged]

Left out of the medians: rows with an error or no value, and warm-up rows (the first dictation of an
instance, or any dictation during which the speech model had to load). Rows taken while the machine was
busier than --busy-pct are counted in the "flagged" column; by default they ARE included (so a busy run
still has numbers) and the table says how many there were. Use --exclude-flagged to drop them.
"""
from __future__ import annotations

import argparse
import json
import math
from collections import defaultdict
from pathlib import Path

LOWER_IS_BETTER = True  # every metric here is a time, memory or CPU cost

ORDER = [
    "cold_start_s", "warm_start_s", "voice_load_s",
    "mem_idle_voice_ready_ws_mb", "mem_idle_voice_ready_private_mb",
    "mem_idle_after_dictation_ws_mb", "mem_idle_after_dictation_private_mb",
    "mem_idle_after_unload_ws_mb", "mem_idle_after_unload_private_mb",
    "cpu_idle_pct_core", "cpu_idle_pct_machine",
]


def pct(vals: list[float], p: float) -> float:
    v = sorted(vals)
    if len(v) == 1:
        return v[0]
    k = (len(v) - 1) * p
    lo, hi = math.floor(k), math.ceil(k)
    return v[lo] + (v[hi] - v[lo]) * (k - lo)


def fmt(x) -> str:
    if x is None:
        return "–"
    if abs(x) >= 100:
        return f"{x:.0f}"
    if abs(x) >= 10:
        return f"{x:.1f}"
    return f"{x:.3f}" if abs(x) < 1 else f"{x:.2f}"


def load(path: Path) -> tuple[list[dict], dict]:
    raw = path / "raw.jsonl" if path.is_dir() else path
    rows = [json.loads(l) for l in raw.read_text(encoding="utf-8").splitlines() if l.strip()]
    meta = {}
    mp = raw.parent / "run.json"
    if mp.exists():
        meta = json.loads(mp.read_text(encoding="utf-8"))
    return rows, meta


def summarize(rows: list[dict], meta: dict, title: str = "", exclude_flagged: bool = False) -> str:
    samples = [r for r in rows if "metric" in r and r.get("kind") is None]
    apps = list(dict.fromkeys(r["app"] for r in samples)) or [a["label"] for a in meta.get("apps", [])]
    by = defaultdict(lambda: defaultdict(list))
    stats = defaultdict(lambda: defaultdict(lambda: {"err": 0, "warm": 0, "flag": 0}))
    units = {}
    for r in samples:
        m, a = r["metric"], r["app"]
        units[m] = r.get("unit", "")
        st = stats[m][a]
        if r.get("error") or r.get("value") is None:
            st["err"] += 1
            continue
        if r.get("origin_unverified"):  # not provably from our instance and our key press
            st["err"] += 1
            continue
        if r.get("warmup"):
            st["warm"] += 1
            continue
        if r.get("load_flag") or r.get("contended"):
            st["flag"] += 1
            if exclude_flagged:
                continue
        by[m][a].append(float(r["value"]))
    metrics = [m for m in ORDER if m in stats] + sorted(m for m in stats if m not in ORDER)
    out = [f"# {title or 'Yappr benchmark'}", ""]
    if meta:
        out += [f"- Run: {meta.get('started', '')}, rounds: {meta.get('rounds')}, order: {meta.get('order')}",
                f"- Apps: " + "; ".join(f"{a['label']} = {a.get('kind')} {a.get('path')}"
                                        + (f" @ {a['git_head']}" if a.get('git_head') else "") for a in meta.get("apps", [])),
                f"- Machine: {meta.get('machine', {})}",
                f"- Settings: {meta.get('settings_note', '')}", ""]
    hdr = "| metric | unit | " + " | ".join(f"{a} median (p95) [n, flagged, warm-up, errors]" for a in apps)
    if len(apps) == 2:
        hdr += f" | {apps[1]} / {apps[0]} (median)"
    out += [hdr + " |", "|" + "---|" * (2 + len(apps) + (1 if len(apps) == 2 else 0))]
    for m in metrics:
        cells, meds = [], []
        for a in apps:
            v = by[m].get(a, [])
            st = stats[m][a]
            if v:
                med = pct(v, 0.5)
                meds.append(med)
                cells.append(f"{fmt(med)} ({fmt(pct(v, 0.95))}) [{len(v)}, {st['flag']}, {st['warm']}, {st['err']}]")
            else:
                meds.append(None)
                cells.append(f"– [0, {st['flag']}, {st['warm']}, {st['err']}]")
        line = f"| {m} | {units.get(m, '')} | " + " | ".join(cells)
        if len(apps) == 2:
            a0, a1 = meds
            line += " | " + (f"{a1 / a0:.2f}x" if a0 and a1 is not None and a0 != 0 else "–")
        out.append(line + " |")
    # machine load record
    loads = [r for r in rows if r.get("kind") == "load"]
    if loads:
        out += ["", "## Machine load around each measurement", "",
                "| app | round | phase | when | total CPU % | top other processes (% of machine) |", "|---|---|---|---|---|---|"]
        for r in loads:
            top = ", ".join(f"{t['name']} {t['cpu_pct_of_machine']}" for t in r.get("top", []))
            out.append(f"| {r['app']} | {r['round']} | {r['phase']} | {r['when']} | {r.get('total_cpu_pct')} | {top} |")
    notes = [r for r in rows if r.get("kind") == "note"]
    errs = [r for r in samples if r.get("error")]
    if errs or notes:
        out += ["", "## Errors and notes", ""]
        for r in errs:
            out.append(f"- {r['app']} r{r['round']} {r['metric']}: {r['error']}")
        for r in notes:
            out.append("- " + ", ".join(f"{k}={v}" for k, v in r.items() if k not in ("kind", "ts")))
    return "\n".join(out) + "\n"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("path")
    ap.add_argument("--title", default="")
    ap.add_argument("--exclude-flagged", action="store_true")
    a = ap.parse_args()
    p = Path(a.path)
    rows, meta = load(p)
    md = summarize(rows, meta, a.title, a.exclude_flagged)
    dest = (p if p.is_dir() else p.parent) / "summary.md"
    dest.write_text(md, encoding="utf-8")
    print(md)


if __name__ == "__main__":
    main()
