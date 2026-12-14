#!/usr/bin/env python3
"""Admin panel end to end (ADR-0020): through Caddy at https://admin.<domain> → Unix socket → blop-panel → agent.

Usage: panel-smoke.py <domain> <admin> <password-file> <ca.crt>
Checks: page served, wrong password refused, first login with TOTP setup, session works, agent answers
(overview lists the admin), a foreign Origin is refused, logout ends the session.
Talks to 127.0.0.1:443 with Host/SNI admin.<domain>; the certificate is checked against <ca.crt> (Caddy's local CA
for *.localhost: /var/lib/blop/caddy/data/caddy/pki/authorities/local/root.crt).
"""

import base64
import hashlib
import hmac
import http.client
import json
import os
import socket
import ssl
import struct
import sys
import time

domain, admin, pw_file, ca = sys.argv[1:5]
host = f"admin.{domain}"
password = open(pw_file).read().strip()
ctx = ssl.create_default_context(cafile=ca)
port = int(os.environ.get("PANEL_SMOKE_PORT", "443"))


class Conn(http.client.HTTPSConnection):
    """To 127.0.0.1, with SNI and certificate check for admin.<domain> (no DNS needed)."""

    def connect(self):
        sock = socket.create_connection(("127.0.0.1", port), self.timeout)
        self.sock = ctx.wrap_socket(sock, server_hostname=host)


def req(method, path, body=None, cookie=None, origin=f"https://{host}"):
    c = Conn(host, port, timeout=30)
    h = {"Host": host}
    if body is not None:
        h["Content-Type"] = "application/json"
        h["Origin"] = origin
    if cookie:
        h["Cookie"] = cookie
    c.request(method, path, json.dumps(body) if body is not None else None, h)
    r = c.getresponse()
    data = r.read()
    return r.status, r.headers, data


def totp(secret):
    s = secret.replace(" ", "")
    k = base64.b32decode(s + "=" * (-len(s) % 8))
    h = hmac.new(k, struct.pack(">Q", int(time.time()) // 30), hashlib.sha1).digest()
    o = h[-1] & 15
    return "%06d" % ((struct.unpack(">I", h[o : o + 4])[0] & 0x7FFFFFFF) % 1000000)


def expect(cond, what):
    print(("ok   " if cond else "FAIL ") + what)
    if not cond:
        sys.exit(1)


# Caddy issues admin.<domain>'s certificate a moment after `panel enable` reloads it: wait for it (up to 60 s).
for attempt in range(30):
    try:
        st, hd, body = req("GET", "/")
        break
    except (ssl.SSLError, OSError) as e:
        if attempt == 29:
            raise
        print(f"wait certificate/panel: {e}", flush=True)
        time.sleep(2)
expect(st == 200 and b"<html" in body.lower(), "page served")
expect("default-src" in (hd.get("Content-Security-Policy") or ""), "CSP header")

st, _, _ = req("POST", "/api/login", {"username": admin, "password": "wrong-" + password})
expect(st == 401, f"wrong password refused ({st})")

st, _, _ = req("POST", "/api/login", {"username": admin, "password": password}, origin="https://evil.example")
expect(st == 403, f"foreign Origin refused ({st})")

st, _, body = req("POST", "/api/login", {"username": admin, "password": password})
r = json.loads(body)
expect(st == 200 and r.get("step") == "setup" and r.get("secret"), "first login asks for TOTP setup")

st, hd, body = req("POST", "/api/login/code", {"pending": r["pending"], "code": totp(r["secret"])})
cookie = (hd.get("Set-Cookie") or "").split(";")[0]
expect(st == 200 and cookie.startswith("__Host-blop_panel="), f"TOTP accepted, session cookie ({st})")

st, _, body = req("GET", "/api/overview", cookie=cookie)
expect(st == 200, f"overview through the agent ({st})")
o = json.loads(body)
expect(o.get("users", 0) >= 1, "overview counts players")

st, _, _ = req("POST", "/api/logout", {}, cookie=cookie)
st, _, _ = req("GET", "/api/session", cookie=cookie)
expect(st == 401, "logout ends the session")
