#!/usr/bin/env python3
"""Admin panel on this machine for looking at changes: no Docker, no root, no real accounts.

    (cd server/panel && npm run build) && (cd server/blopctl && touch build.rs && cargo build)
    python3 server/scripts/panel-local.py            # prints the address and the session cookie; Ctrl+C stops all

Everything lives in a temporary folder that is removed at the end. A fake Drasl (port 25599) accepts any password, so
the listener stays on loopback. Modrinth is the real one. `blopctl pack …` works on the same folder: see BLOP_ROOT in the
output. For accounts (passwords, tokens) use the dev stack instead: `server/dev.sh up`.
"""
import base64
import hashlib
import hmac
import http.server
import json
import os
import signal
import struct
import subprocess
import tempfile
import threading
import time
import urllib.request
from pathlib import Path

CTL = Path(__file__).resolve().parent.parent / "blopctl/target/debug/blopctl"
BASE = "http://127.0.0.1:8490"
CONFIG = """version = 1
domain = "bloppo.test"
admin = "blopadmin"
[network]
mode = "direct"
api = "127.0.0.1:25599"
[panel]
enabled = true
listen = "127.0.0.1:8490"
"""


class FakeDrasl(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        self.rfile.read(int(self.headers.get("content-length", 0)))
        user = {"uuid": "u1", "username": "blopadmin", "isAdmin": True, "isLocked": False}
        body = json.dumps({"user": user, "apiToken": "x"}).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


def post(path, body):
    req = urllib.request.Request(BASE + path, json.dumps(body).encode(), {"Content-Type": "application/json", "Origin": BASE})
    r = urllib.request.urlopen(req)
    return r.headers, json.loads(r.read() or b"null")


def totp(secret):
    secret = secret.replace(" ", "")
    key = base64.b32decode(secret + "=" * (-len(secret) % 8))
    h = hmac.new(key, struct.pack(">Q", int(time.time()) // 30), hashlib.sha1).digest()
    o = h[-1] & 15
    return "%06d" % ((struct.unpack(">I", h[o : o + 4])[0] & 0x7FFFFFFF) % 1000000)


def stop(*_):
    raise KeyboardInterrupt


def main():
    # Also when started in the background, where the shell makes it ignore Ctrl+C.
    signal.signal(signal.SIGINT, stop)
    signal.signal(signal.SIGTERM, stop)
    with tempfile.TemporaryDirectory(prefix="blop-panel-") as root:
        (Path(root) / "etc/blop").mkdir(parents=True)
        (Path(root) / "etc/blop/blop.toml").write_text(CONFIG)
        for d in ("packs-src", "public", "secrets", "panel"):
            (Path(root) / "var/lib/blop" / d).mkdir(parents=True)
        env = {**os.environ, "BLOP_ROOT": root}
        drasl = http.server.ThreadingHTTPServer(("127.0.0.1", 25599), FakeDrasl)
        threading.Thread(target=drasl.serve_forever, daemon=True).start()
        subprocess.run([CTL, "pack", "keygen"], env=env, check=True, stdout=subprocess.DEVNULL)
        panel = subprocess.Popen([CTL, "panel", "serve"], env=env)
        try:
            for _ in range(50):
                try:
                    urllib.request.urlopen(BASE)
                    break
                except OSError:
                    time.sleep(0.2)
            _, login = post("/api/login", {"username": "blopadmin", "password": "x"})
            headers, _ = post("/api/login/code", {"pending": login["pending"], "code": totp(login["secret"])})
            print(f"panel      {BASE}  (blopadmin, any password)")
            print(f"2FA secret {login['secret']}")
            print(f"cookie     {headers['Set-Cookie'].split(';')[0]}")
            print(f"blopctl    BLOP_ROOT={root} {CTL} pack …", flush=True)
            panel.wait()
        except KeyboardInterrupt:
            pass
        finally:
            panel.terminate()
            panel.wait()


if __name__ == "__main__":
    main()
