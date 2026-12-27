#!/usr/bin/env python3
"""First-words time on ordinary asks, measured behind the screen: from sending the ask to the first words of the
answer reaching the server (chief.runEvents "text"), polled every 50 ms. Run it against a test build started with
GTM_WALK_PAIR / GTM_WALK_LAUNCH on its own data folder (e.g. once with GTM_WARM=off and once without, to compare).
Uses the person's own AI, so their plan: by hand only.

  python3 first_words.py <data folder> <pair code> [--out times.json] [--tools]

--tools: ten asks that make the AI start with one of the app's tools. It records the
first words and the first step (chief.runEvents "tool" start), and the first thing the screen can show (either).
"""
import json, sys, time, uuid, os, http.cookiejar, urllib.request, urllib.error, pathlib, statistics

args = sys.argv[1:]
data, code = pathlib.Path(args[0]), args[1]
out = args[args.index("--out") + 1] if "--out" in args else None
port = json.loads((data / "desktop.json").read_text())["port"]
base = f"http://127.0.0.1:{port}"
LAUNCH = os.environ.get("GTM_WALK_LAUNCH", "")
web = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))


def call(method, path, body=None):
    req = urllib.request.Request(base + path, method=method, data=None if body is None else json.dumps(body).encode(),
                                 headers={"content-type": "application/json", "accept": "application/json", "origin": base,
                                          **({"x-gtm-launch": LAUNCH} if LAUNCH else {})})
    try:
        with web.open(req, timeout=60) as r:
            return json.loads(r.read() or b"{}")
    except urllib.error.HTTPError as e:
        return {"httpError": e.code, "body": e.read().decode()[:400]}


# Ten ordinary asks: two new chats with follow-ups (the follow-ups resume the chat's session), as people ask.
ASKS = [
    ("chief", "new", "What can you help me with this week?"),
    ("chief", "same", "Which of those would you start with?"),
    ("chief", "same", "Give me one LinkedIn post idea for it, in two lines."),
    ("chief", "same", "Make it shorter."),
    ("chief", "same", "Thanks. What should I do tomorrow?"),
    ("chief", "new", "In one sentence, what is ABM?"),
    ("chief", "same", "How is that different from outbound?"),
    ("chief", "same", "Which one fits a small team better?"),
    ("chief", "new", "Say hello in Spanish."),
    ("chief", "same", "And in German?"),
]

TOOL_ASKS = [
    ("search", "new", "Which keywords am I tracking right now?"),
    ("chief", "new", "What drafts are waiting for me in Work?"),
    ("chief", "new", "What did we talk about in my past chats about LinkedIn?"),
    ("outbound", "new", "How many leads are in my lists?"),
    ("abm", "new", "Which target accounts do we have?"),
    ("linkedin", "new", "What have I posted on LinkedIn lately?"),
    ("chief", "new", "Which tools have I connected?"),
    ("search", "new", "Which of my pages lost clicks?"),
    ("chief", "new", "What can you start for me to make a short video?"),
    ("pr", "new", "What PR work do we have going?"),
]
if "--tools" in args:
    ASKS = TOOL_ASKS

print("sign in:", "ok" if "httpError" not in call("POST", "/api/auth/pair", {"code": code}) else "FAILED")
rows, chat, turns = [], None, []
for agent, where, text in ASKS:
    if where == "new" or chat is None:
        chat, turns = str(uuid.uuid4()), []
    t0 = time.time()
    r = call("POST", "/api/a/chief.ask", {"agent": agent, "ask": text, "via": "server", "chatId": chat, "history": turns})
    rid = r.get("id") or (r.get("result") or {}).get("id")
    first = full = step = None
    answer = ""
    while rid and time.time() - t0 < 180:
        ev = call("POST", "/api/a/chief.runEvents", {"id": rid, "after": 0})
        evs = ev.get("events") or (ev.get("result") or {}).get("events") or []
        if first is None and any(e.get("kind") == "text" for e in evs):
            first = time.time() - t0
        if step is None and any(e.get("kind") == "tool" for e in evs):
            step = time.time() - t0
        a = call("GET", "/api/v/chief.asks")
        a = a.get("rows") or (a.get("data") or {}).get("rows") or []
        row = next((x for x in a if x.get("id") == rid), None)
        if row and row.get("state") in ("done", "failed"):
            full, answer = time.time() - t0, row.get("text") or row.get("error") or ""
            break
        time.sleep(0.05)
    turns += [{"role": "user", "text": text}, {"role": "agent", "text": answer}]
    seen = min(x for x in (first, step, full) if x is not None) if (first or step or full) else None
    rows.append({"ask": text, "first_s": round(first, 2) if first else None, "step_s": round(step, 2) if step else None,
                 "visible_s": round(seen, 2) if seen else None, "full_s": round(full, 2) if full else None,
                 "answer": answer[:160]})
    print(f"text {rows[-1]['first_s']}s step {rows[-1]['step_s']}s visible {rows[-1]['visible_s']}s / {rows[-1]['full_s']}s  {text!r} -> {answer[:90]!r}", flush=True)

vis = [r["visible_s"] for r in rows if r["visible_s"]]
if vis:
    print(f"first visible: median {statistics.median(vis):.2f} s, worst {max(vis):.2f} s, over 2 s: {sum(v > 2 for v in vis)}/{len(vis)}")
firsts = [r["first_s"] for r in rows if r["first_s"]]
print(f"first words: median {statistics.median(firsts):.2f} s, worst {max(firsts):.2f} s, over 3 s: "
      f"{sum(f > 3 for f in firsts)}/{len(firsts)}; missing: {len(rows) - len(firsts)}")
if out:
    pathlib.Path(out).write_text(json.dumps(rows, indent=1))
