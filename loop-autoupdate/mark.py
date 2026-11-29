"""python loop-autoupdate/mark.py D2 pass "evidence" [attempts+=1]"""
import json, sys
p = "loop-autoupdate/done.json"
d = json.load(open(p, encoding="utf-8"))
for e in d:
    if e["id"] == sys.argv[1]:
        e["status"] = sys.argv[2]; e["evidence"] = sys.argv[3]
        if len(sys.argv) > 4: e["attempts"] += 1
json.dump(d, open(p, "w", encoding="utf-8", newline="\n"), indent=1, ensure_ascii=False)
print(sys.argv[1], sys.argv[2], "|", sum(e["status"] == "pass" for e in d), "/", len(d), "passing |", sum(e["status"] == "blocked" for e in d), "blocked")
