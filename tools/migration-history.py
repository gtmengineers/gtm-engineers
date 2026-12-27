#!/usr/bin/env python3
"""Write migrations/checksums-earlier.txt: for each migration, the sha256 of every earlier committed version of the
whole file (CRLF → LF), as builds before comment-free checksums recorded it. A database that recorded one of these is
accepted and moved to the comment-free checksum (crates/db/src/migrate.rs). Run after changing a migration's comments:

    python3 tools/migration-history.py
"""
import hashlib, os, re, subprocess

root = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
git = lambda *a: subprocess.run(["git", "-C", root, *a], check=True, capture_output=True).stdout
out = set()
for name in sorted(os.listdir(os.path.join(root, "migrations"))):
    m = re.match(r"^(\d{4})_[a-z0-9_]+\.sql$", name)
    if not m:
        continue
    path = f"migrations/{name}"
    versions = [open(os.path.join(root, path), "rb").read()]
    for h in git("log", "--format=%H", "--follow", "--", path).decode().split():
        try:
            versions.append(git("show", f"{h}:{path}"))
        except subprocess.CalledProcessError:
            pass
    for v in versions:
        out.add(f"{int(m[1])} {hashlib.sha256(v.replace(b'\r\n', b'\n')).hexdigest()}")
lines = sorted(out, key=lambda l: (int(l.split()[0]), l))
with open(os.path.join(root, "migrations", "checksums-earlier.txt"), "w") as f:
    f.write("# id sha256-of-the-whole-file: earlier versions a database may have recorded (tools/migration-history.py)\n")
    f.write("\n".join(lines) + "\n")
print(f"{len(lines)} earlier checksums")
