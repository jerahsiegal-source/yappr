"""Summarize repeated trials without silently counting failed or unmatched runs."""
import argparse
import json
import math
import statistics
from collections import defaultdict
from pathlib import Path

REPEATS = dict(startup=3, rules=5, llm=5, back_to_back=5, read13=5, read20=5, stops=3,
               interrupt=5, window=5, meeting=3, concurrent=5, long=1, idle=1)


def stats(values):
    m = statistics.median(values)
    return m, sorted(values)[math.ceil(.95*len(values))-1], statistics.median(abs(x-m) for x in values)


def compare(left, right, ram):
    a, b = stats(left), stats(right)
    noise = 1.4826 * max(a[2], b[2])
    differences = [b[i]-a[i] for i in (0,1)]
    if max(differences)>noise:
        result = "worse"
    elif max(differences)<-noise:
        result = "better"
    else:
        result = "no-worse"
    if len(left)<3 or len(left)!=len(right):
        result = "insufficient"
    elif ram and result=="no-worse":
        result += " (RAM gate unmet)"
    return differences, noise, result


def identity(r):
    settings = dict(r["settings"])
    for key in ("meetings_dir","llm_base_url"):
        settings.pop(key,None)
    return [r.get(k) for k in ("machine","os","cores","input_sha256","tracks","speed","seconds","passage_sha256")] + [settings]


def read(folder):
    rows = {}
    errors = []
    for path in sorted(folder.glob("*.json")):
        r = json.loads(path.read_text(encoding="utf8"))
        key = r["suite"],r["iteration"]
        if key in rows:
            raise ValueError(f"duplicate {key}")
        if "error" in r:
            errors.append(f"{path.name} failed")
        else:
            rows[key] = r
    return rows,errors


def report(baseline, candidate=None):
    a, errors = read(baseline)
    b = {}
    if candidate:
        b, problems = read(candidate)
        errors.extend(problems)
        for key in sorted(a.keys()|b.keys()):
            if key not in a or key not in b or identity(a[key])!=identity(b[key]):
                errors.append(f"{key} unmatched or inputs differ")
            elif a[key]["metrics"].keys()!=b[key]["metrics"].keys():
                errors.append(f"{key} metric sets differ")
    missing = []
    for label, rows in [("Baseline",a)] + ([("Candidate",b)] if candidate else []):
        for name,expected in REPEATS.items():
            count = sum(suite==name for suite,_ in rows)
            if count<expected:
                missing.append(f"- {label} {name} has {count} of {expected} trials.")
    lines = ["# Yappr measurements", "",
             *(["**Incomplete suite coverage**","",*missing,""] if missing else []),
             "Values show median / nearest-rank p95 / median absolute deviation. "
             "Δ is candidate minus baseline in the metric's units. Lower is better.", "",
             "| Metric | n | Baseline | Candidate | Δ median / p95 | Noise | Verdict |",
             "|---|---:|---:|---:|---:|---:|---|"]
    def collect(rows):
        result = defaultdict(list)
        for (suite,_),r in sorted(rows.items()):
            for key,value in r["metrics"].items():
                result[suite,key].append(value)
        return result
    left, right = collect(a), collect(b)
    def display(values):
        return " / ".join(f"{v:.4f}" for v in stats(values)) if values else "—"
    for suite,key in sorted(left.keys()|right.keys()):
        x,y = left[suite,key],right[suite,key]
        delta = noise = "—"
        verdict = "baseline only" if not candidate else "missing"
        if x and y:
            diff, threshold, verdict = compare(x,y,key.endswith("_MiB"))
            delta = " / ".join(f"{d:+.4f}" for d in diff)
            noise = f"{threshold:.4f}"
            if len(x)<REPEATS.get(suite,5) or errors:
                verdict = "incomplete"
        lines.append(f"| {suite}.{key} | {len(x)} / {len(y)} | {display(x)} | {display(y)} | {delta} | {noise} | {verdict} |")
    lines.extend(["","## Run context","", "Other CPU includes the harness and the foreground timing process. "
                  "Review contention before interpreting a comparison.", "",
                  "| App | Suite | Run | Other CPU % | Wall seconds |",
                  "|---|---|---:|---:|---:|"])
    for rows in (a,b):
        for (suite,i),r in sorted(rows.items()):
            for phase,load in r["load"].items():
                lines.append(f"| {r['app']} | {phase} | {i} | {load['other_cpu_pct']:.2f} | {load['wall_s']:.2f} |")
    for rows in (a,b):
        for (suite,i),r in sorted(rows.items()):
            if suite!="long":
                continue
            lines.extend(["",f"## {r['app']} long call, trial {i}","",
                          "Each interval shows the peak sampled tree memory since launch.",
                          "", "| Elapsed s | Working set MiB | Private MiB |",
                          "|---:|---:|---:|"])
            for start in range(0, math.ceil(r["samples"][-1][0]),30):
                samples = [s for s in r["samples"] if start<=s[0]<start+30]
                if samples:
                    lines.append(f"| {start}–{start+30} | {max(s[1] for s in samples):.1f} | {max(s[2] for s in samples):.1f} |")
            lines.extend(["","| Chunk | Boundary s | Completion s | Latency s |",
                          "|---:|---:|---:|---:|"])
            for t in r.get("chunk_trace",[])[:18]:
                lines.append(f"| {t['chunk']} | {t['boundary_s']:.2f} | {t['done_s']:.2f} | {t['latency_s']:.2f} |")
    if errors:
        lines.extend(["","## Incomplete evidence",""]+["- "+e for e in errors])
    return "\n".join(lines)+"\n"


if __name__=="__main__":
    p = argparse.ArgumentParser()
    p.add_argument("baseline",type=Path)
    p.add_argument("candidate",type=Path,nargs="?")
    p.add_argument("--output",type=Path,required=True)
    args = p.parse_args()
    args.output.write_text(report(args.baseline,args.candidate),encoding="utf8")
