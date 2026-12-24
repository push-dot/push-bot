#!/usr/bin/env python3
"""Test relay on 127.0.0.1:4801 for the push-bot QA build. Phone login is answered with the
grant from the STAGING_GRANT secret (no SMS); every other request is forwarded to STAGING_HOST.
Logs only method and path, never headers or bodies (run logs of this repo are public)."""
import json, os, sys, http.client, ssl
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HOST = os.environ["STAGING_HOST"]
RAW = json.loads(os.environ["STAGING_GRANT"])
RAW = RAW.get("data", RAW)
GRANT = {"accessToken": RAW["accessToken"], "refreshToken": RAW.get("refreshToken") or "static-no-refresh", "expiresIn": RAW.get("expiresIn", 900)}


class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *a):
        pass

    def reply(self, status, body):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def relay(self):
        n = int(self.headers.get("content-length") or 0)
        body = self.rfile.read(n) if n else None
        if self.command == "POST" and self.path.endswith("/auth/phone/send"):
            return self.reply(200, {"data": {"cooldownSeconds": 0}})
        if self.command == "POST" and self.path.endswith("/auth/phone/verify"):
            return self.reply(200, {"data": GRANT})
        c = http.client.HTTPSConnection(HOST, timeout=300, context=ssl.create_default_context())
        h = {k: v for k, v in self.headers.items() if k.lower() not in ("host", "connection", "accept-encoding")}
        c.request(self.command, self.path, body, h)
        r = c.getresponse()
        self.send_response(r.status)
        for k, v in r.getheaders():
            if k.lower() not in ("transfer-encoding", "connection", "content-length", "content-encoding"):
                self.send_header(k, v)
        self.send_header("transfer-encoding", "chunked")
        self.end_headers()
        while True:
            chunk = r.read1(8192)
            if not chunk:
                break
            self.wfile.write(b"%x\r\n%s\r\n" % (len(chunk), chunk))
            self.wfile.flush()
        self.wfile.write(b"0\r\n\r\n")

    do_GET = do_POST = do_PUT = do_PATCH = do_DELETE = relay


ThreadingHTTPServer(("127.0.0.1", 4801), H).serve_forever()
