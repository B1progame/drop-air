"""Linux updater checks against a fake GitHub release list.

    python3 tools/test_update_linux.py path/to/DropAir [--from-release path/to/old/DropAir]

Runs copies of the program: a portable update, a failed checksum, an interrupted
download, missing files, a rate limit, a .deb install that is refused, and (with
--from-release) an older released program updating itself to the new one.
"""
import hashlib
import http.client
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

program = Path(sys.argv[1]).resolve()
FAKE_PORT, PORT = 8771, 8772
BASE = f"http://127.0.0.1:{FAKE_PORT}"
failures = []
mode = {"name": "good"}
work = Path(tempfile.mkdtemp(prefix="dropair-update-"))
marker = work / "started"
script = f"#!/bin/sh\necho \"$@\" > '{marker}'\nsleep 1\n".encode()


def make_archive(content):
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:gz") as tar:
        info = tarfile.TarInfo("DropAir-linux-x86_64-99.0.0/DropAir")
        info.size, info.mode = len(content), 0o755
        tar.addfile(info, io.BytesIO(content))
    return buffer.getvalue()


payload = {"data": make_archive(script)}


class Fake(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        data = payload["data"]
        if self.path.startswith("/releases"):
            if mode["name"] == "ratelimit":
                self.send_response(403)
                self.send_header("x-ratelimit-reset", str(int(time.time()) + 600))
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            digest = hashlib.sha256(data if mode["name"] != "checksum" else b"other").hexdigest()
            names = [] if mode["name"] == "missing" else [
                "DropAir-linux-x86_64-99.0.0.tar.gz", "DropAir-linux-x86_64-99.0.0.deb", "DropAir-Setup-99.0.0.exe"]
            body = json.dumps([{"tag_name": "99.0.0", "body": "Test notes", "assets": [
                {"name": n, "size": len(data), "state": "uploaded", "digest": f"sha256:{digest}",
                 "browser_download_url": f"{BASE}/{n}"} for n in names]}]).encode()
            length = len(body)
        else:
            body, length = data, len(data)
            if mode["name"] == "interrupted":
                body = data[: len(data) // 2]
            if mode["name"] == "slow":
                body = None
        self.send_response(200)
        self.send_header("Content-Length", str(length))
        self.end_headers()
        if body is None:
            try:
                for byte in data:
                    self.wfile.write(bytes([byte]))
                    self.wfile.flush()
                    time.sleep(0.1)
            except OSError:
                pass
        else:
            self.wfile.write(body)
        self.close_connection = True


fake = ThreadingHTTPServer(("127.0.0.1", FAKE_PORT), Fake)
threading.Thread(target=fake.serve_forever, daemon=True).start()


def call(method, path):
    connection = http.client.HTTPConnection("127.0.0.1", PORT, timeout=30)
    connection.request(method, path, headers={"Host": f"127.0.0.1:{PORT}"})
    response = connection.getresponse()
    result = response.status, json.loads(response.read() or b"{}")
    connection.close()
    return result


def check(name, ok, detail=""):
    print(("ok   " if ok else "FAIL ") + name + ("" if ok else f" -> {detail}"), flush=True)
    if not ok:
        failures.append(name)


def wait(condition, seconds=30):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if condition():
                return True
        except (OSError, ValueError):
            pass
        time.sleep(0.2)
    return False


def start(source, install=None, name="run"):
    folder = work / name
    folder.mkdir()
    copy = folder / "DropAir"
    shutil.copy(source, copy)
    (folder / "data").mkdir()
    (folder / "data" / "settings.json").write_text(json.dumps({"device_name": "Keep me", "auto_update_check": False}))
    env = {**os.environ, "DROP_AIR_DATA_DIR": str(folder / "data"), "PORT": str(PORT), "DROP_AIR_NO_DISCOVERY": "1",
           "DROP_AIR_RELEASES_URL": f"{BASE}/releases", "DROP_AIR_DOWNLOAD_DIR": str(folder / "downloads"),
           "PATH": f"{folder}:{os.environ['PATH']}"}
    if install:
        env["DROP_AIR_INSTALL_TYPE"] = install
    server = subprocess.Popen([str(copy), "--headless"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
    assert wait(lambda: call("GET", "/api/admin/update/status")[0] == 200), "server did not start"
    return server, copy, folder


def finished():
    assert wait(lambda: not call("GET", "/api/admin/update/status")[1]["running"], 60)
    return call("GET", "/api/admin/update/status")[1]


def stop(server):
    server.kill()
    server.wait()


def alive(server):
    return server.poll() is None and call("GET", "/api/admin/update/status")[0] == 200


try:
    original = program.read_bytes()
    for name, expect in [("checksum", "checksum"), ("interrupted", "interrupted"), ("missing", "No update"), ("ratelimit", "GitHub")]:
        mode["name"] = name
        server, copy, _ = start(program, name=name)
        call("POST", "/api/admin/update")
        status = finished()
        time.sleep(1)
        check(f"{name}: reported as an error", status["phase"] == "error" and expect.lower() in status["message"].lower(), status)
        check(f"{name}: program unchanged and still running", copy.read_bytes() == original and alive(server))
        check(f"{name}: restart is refused", call("POST", "/api/admin/update/restart")[0] == 409)
        stop(server)

    mode["name"] = "slow"
    server, copy, _ = start(program, name="slow")
    call("POST", "/api/admin/update")
    check("download can be cancelled", wait(lambda: call("GET", "/api/admin/update/status")[1]["cancellable"]))
    call("POST", "/api/admin/update")
    call("POST", "/api/admin/update/cancel")
    status = finished()
    check("cancel stops it", status["phase"] == "cancelled" and copy.read_bytes() == original and alive(server), status)
    stop(server)

    mode["name"] = "good"
    server, copy, folder = start(program, name="deb", install="linux-deb")
    (folder / "pkexec").write_text("#!/bin/sh\nexit 126\n")
    (folder / "pkexec").chmod(0o755)
    call("POST", "/api/admin/update")
    status = finished()
    time.sleep(1)
    check("a refused .deb install is an error, not a success", status["phase"] == "error" and alive(server), status)
    stop(server)

    server, copy, _ = start(program, name="unsupported", install="unsupported")
    check("an unsupported copy offers nothing", call("GET", "/api/admin/update")[1]["update_available"] is False)
    stop(server)

    server, copy, folder = start(program, name="portable")
    status, info = call("GET", "/api/admin/update")
    check("a newer release is found", info.get("update_available") and info["install_type"] == "linux-portable" and info["notes"] == "Test notes", info)
    call("POST", "/api/admin/update")
    status = finished()
    check("installed", status["phase"] == "ready" and copy.read_bytes() == script and os.access(copy, os.X_OK), status)
    check("still running until restart is asked", server.poll() is None and not marker.exists())
    call("POST", "/api/admin/update/restart")
    check("the new version was started", wait(marker.exists), "no marker")
    check("it was started with the same options", "--headless" in marker.read_text(), marker.read_text() if marker.exists() else "")
    check("data kept", "Keep me" in (folder / "data" / "settings.json").read_text())
    server.wait(timeout=20)

    if "--from-release" in sys.argv:
        old = Path(sys.argv[sys.argv.index("--from-release") + 1]).resolve()
        payload["data"] = make_archive(program.read_bytes())
        server, copy, folder = start(old, name="from-old")
        call("POST", "/api/admin/update")
        check("old release: replaced itself with the new program", wait(lambda: copy.read_bytes() == program.read_bytes(), 60))
        # Releases since 2.0.16 wait for "Restart now"; older ones restart by themselves.
        try:
            if wait(lambda: call("GET", "/api/admin/update/status")[1].get("phase") == "ready", 10):
                call("POST", "/api/admin/update/restart")
        except OSError:
            pass
        new_version = subprocess.run([str(program), "--version"], capture_output=True, text=True).stdout.split()[-1]
        check("old release: the new version runs afterwards",
              wait(lambda: server.poll() is not None and call("GET", "/api/state")[1].get("version") == new_version, 40),
              new_version)
        check("old release: settings kept", "Keep me" in (folder / "data" / "settings.json").read_text())
        try:
            call("POST", "/api/admin/quit")
        except OSError:
            pass
finally:
    fake.shutdown()
    subprocess.run(["pkill", "-f", str(work)], check=False)
    shutil.rmtree(work, ignore_errors=True)

print("\nupdate: " + ("ALL PASSED" if not failures else f"{len(failures)} FAILED"))
sys.exit(1 if failures else 0)
