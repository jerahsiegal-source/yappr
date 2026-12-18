"""Write loop/parity-inventory.md: every behaviour of the Python app, what proves it in Rust, and what kind of proof that is.

A journey counts only if its latest record in loop/evidence/e2e or loop/evidence/clean-pc says PASS; a test only if the function exists in crates/ or tests/."""
import collections, re, sys
from pathlib import Path
import app_evidence as ae
from rows import rows, empty
ROOT = Path(__file__).resolve().parents[2]
E2E = [ROOT / "loop/evidence/e2e", ROOT / "loop/evidence/clean-pc"]  # this PC, and a GitHub PC that never had Yappr or Python
src = "\n".join(p.read_text(encoding="utf-8") for p in (ROOT / "crates").rglob("*.rs"))
LETTER = {"a": "a_hold_dictate", "b": "b_handsfree", "c": "c_paste_last", "d": "d_back_to_back", "e": "e_read_aloud", "f": "f_window", "g": "g_meeting",
          "h": "h_first_run", "i": "i_bar_tray", "j": "j_single_instance", "k": "k_recovery"}
NAMES = set(LETTER.values()) | {"c_cancel", "l_actions", "m_app", "n_context", "o_states", "p_update", "r_edges"}
READING = {  # can't be made to happen from outside; the code was read against the Python
 "A023": "the hook callback catches panics (hotkeys.rs, hook_proc) and passes the key on",
 "A029": "Windows refuses a hook only when it is out of resources; the error is logged and returned",
 "C013": "the read runs inside catch_unwind; no input makes it fail unexpectedly",
 "D005": "opening a window clears the stored page first; that an empty request shows Today is seen in l_actions",
}
def passed(j):
    return any((d / f"{j}.txt").exists() and (d / f"{j}.txt").read_text(encoding="utf-8").startswith(f"{j}: PASS") for d in E2E)
def journeys(text):
    out = {n for n in NAMES if n in text}
    m = re.match(r"[a-k](, ?[a-k])*(?=$|[ ;(])", text)
    if m and not out:
        out |= {LETTER[x.strip()] for x in m[0].split(",")}
    return out
def tests(text):
    return [t for t in re.findall(r"\b[a-z][a-z0-9]*(?:_[a-z0-9]+)+\b", text) if f"fn {t}(" in src]
kinds, problems, lines = collections.Counter(), [], []
for r in rows():
    i, area, what, where, test, app, verdict = r
    js = journeys(app) if not empty(app) else set()
    proof = []
    if i in ae.APP:
        j, check = ae.APP[i]
        js.add(j); proof.append(f"{j}: “{check}”")
    good = {j for j in js if passed(j)}
    for j in sorted(js - good):
        problems.append(f"{i}: {j} has no passing record")
    proof += [j for j in sorted(good) if not any(p.startswith(j) for p in proof)]
    if "d7" in app:
        proof.append("evidence/d7/upgrade-from-python.txt"); good.add("d7")
    ts = list(dict.fromkeys(tests(test) + tests(verdict) + ([ae.TESTS[i]] if i in ae.TESTS else [])))
    if i in ae.CI:
        kind = "CI"; proof.append(f".github/workflows/{ae.CI[i]}")
    elif good:
        kind = "app"
    elif ts:
        kind = "test"
    elif verdict.startswith("DIFF-OK"):
        kind = "not applicable or deliberate difference"
    else:
        kind = "read only"; proof.append(READING.get(i, ""))
        if i not in READING and "reading only" not in verdict:
            problems.append(f"{i}: nothing proves it: {what}")
    proof += [f"`{t}`" for t in ts[:3]]
    kinds[kind] += 1
    v = re.sub(r"^MATCH after a fix.*", "same (after a fix)", verdict); v = re.sub(r"^MATCH$", "same", v); v = re.sub(r"^DIFF-OK", "different on purpose", v)
    lines.append(f"| {i} | {what} | {kind} | {'; '.join(p for p in proof if p) or '-'} | {v} |")
head = f"""# Parity inventory

Every behaviour found in the Python app at f8eef60 ({len(lines)} rows), and what shows the Rust app does the same. Built by `loop/parity/build.py`
from the four code reviews in `loop/parity/` and the records in `loop/evidence/e2e/` (a real PC) and
`loop/evidence/clean-pc/` (a GitHub PC without Python); run it again after the journeys.

| Kind of proof | Rows | Meaning |
|---|---|---|
| app | {kinds['app']} | seen in the running yappr.exe, driven by real keys and its real window (`tools/e2e_rust/run.py`) |
| test | {kinds['test']} | an automated test of the same code, with stand-ins for Windows or the network where needed |
| CI | {kinds['CI']} | shown by a GitHub workflow |
| not applicable or deliberate difference | {kinds['not applicable or deliberate difference']} | the Python-only part is gone, or the new behaviour is described in the last column |
| read only | {kinds['read only']} | code compared by reading; it can't be made to happen from outside |

Journeys use a recorded voice instead of a microphone and a local stand-in for the AI service.
Rows that say “test” were not separately watched in the app.

| Id | Behaviour | Proof | Where | Compared with Python |
|---|---|---|---|---|
"""
(ROOT / "loop/parity-inventory.md").write_text(head + "\n".join(lines) + "\n", encoding="utf-8")
print(dict(kinds), sum(kinds.values())); print(len(problems), "problems"); print("\n".join(problems[:60]))
