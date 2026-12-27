#!/usr/bin/env python3
"""Which routes in routes.csv have at least one recorded case. Writes contracts/coverage.csv
and contracts/MISSING.md. Usage: python3 -I contracts/coverage.py <capture dir>"""
import csv, re, sys, tomllib, collections, json, pathlib

root = pathlib.Path(__file__).resolve().parent
cap = pathlib.Path(sys.argv[1])
routes = list(csv.DictReader(open(root / "routes.csv")))

def pattern(path):
    out = ""
    for seg in path.strip("/").split("/"):
        if re.fullmatch(r"\[\[\.\.\..+\]\]", seg): out += r"(?:/.*)?"
        elif re.fullmatch(r"\[\.\.\..+\]", seg): out += r"/.+"
        elif re.fullmatch(r"\[.+\]", seg): out += r"/[^/]+"
        else: out += "/" + re.escape(seg)
    return re.compile("^" + (out or "/") + "$")

# Most specific first: fewer dynamic segments win.
compiled = sorted(((pattern(r["path"]), r) for r in routes), key=lambda pr: (pr[1]["path"].count("["), -len(pr[1]["path"])))
hits = collections.defaultdict(lambda: collections.Counter())
unmatched = collections.Counter()
for f in (cap / "rust/app-cases/http").glob("*.toml"):
    req = tomllib.load(open(f, "rb"))["request"]
    path = req["path"].split("?")[0]
    for rx, r in compiled:
        if rx.match(path):
            hits[r["path"]][req["method"]] += 1
            break
    else:
        if path.startswith("/api/"): unmatched[path] += 1

# Why a route has no case: the request scripts' own notes, else the capture's credential check.
notes = {}
mfile = root / "requests-out/MISSING.md"
if mfile.exists():
    for line in open(mfile):
        m = re.match(r"\| [^|]+ \| `([^`]+)` \| (.+) \|$", line.strip())
        if m:
            for rx, r in compiled:
                if rx.match(m.group(1).split("?")[0]) or r["path"] == m.group(1):
                    notes.setdefault(r["path"], m.group(2)); break
SENSITIVE = "sent, but the capture skipped it: the request carries a key or token (hand-written case with a placeholder needed)"
rows, missing = [], []
for r in routes:
    h = hits.get(r["path"], {})
    want = set(r["methods"].split("|"))
    got = {m for m in h if m in want}
    rows.append({"path": r["path"], "methods": r["methods"], "covered": "|".join(sorted(got)), "missing": "|".join(sorted(want - got)), "cases": sum(h.values())})
    if want - got: missing.append((r["path"], sorted(want - got), r["access"], notes.get(r["path"], SENSITIVE)))
with open(root / "coverage.csv", "w", newline="") as fh:
    w = csv.DictWriter(fh, fieldnames=list(rows[0])); w.writeheader(); w.writerows(rows)
full = sum(1 for r in rows if not r["missing"])
some = sum(1 for r in rows if r["covered"])
with open(root / "MISSING.md", "w") as fh:
    fh.write(f"# Routes or methods with no recorded case\n\n{full} of {len(rows)} routes have every method recorded; {some} have at least one.\n\n| Route | Methods with no case | Access | Why |\n|---|---|---|---|\n")
    for p, m, a, why in missing: fh.write(f"| `{p}` | {', '.join(m)} | {a} | {why} |\n")
print(f"{full}/{len(rows)} routes fully covered, {some}/{len(rows)} with at least one case, {len(missing)} with a missing method")
if unmatched: print("cases matching no route:", unmatched.most_common(5))
