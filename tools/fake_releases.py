"""A fake GitHub release list offering version 99.0.0, for updater tests.

    python3 tools/fake_releases.py PORT
"""
import hashlib
import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT = int(sys.argv[1])
DATA = b"not a real package"
NAMES = ["DropAir-linux-x86_64-99.0.0.flatpak", "DropAir-linux-x86_64-99.0.0.tar.gz", "DropAir-linux-x86_64-99.0.0.deb"]


class Fake(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        body = DATA
        if self.path.startswith("/releases"):
            body = json.dumps([{"tag_name": "99.0.0", "body": "Test", "assets": [
                {"name": n, "size": len(DATA), "state": "uploaded", "digest": "sha256:" + hashlib.sha256(DATA).hexdigest(),
                 "browser_download_url": f"http://127.0.0.1:{PORT}/{n}"} for n in NAMES]}]).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


ThreadingHTTPServer(("127.0.0.1", PORT), Fake).serve_forever()
