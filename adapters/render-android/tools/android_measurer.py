#!/usr/bin/env python3
"""JSON-lines bridge to the Android text measurer running in the emulator.

`dui layout-boxes --measurer` starts this program as a local process. The process
uses adb forward to reach the loopback measurement server inside the already-installed
sh.dui.render debug app. Measurement therefore uses the same android.text shaping,
font fallback and metrics implementation as fragment painting. This is explicit
emulator verification tooling, not a default renderer path.
"""

from __future__ import annotations

import os
import pathlib
import shutil
import socket
import subprocess
import sys
import time

PORT = 38172
PACKAGE = "sh.dui.render"
ACTIVITY = "sh.dui.render/.MainActivity"


def adb_binary() -> str:
    found = shutil.which("adb")
    if found:
        return found
    candidate = pathlib.Path.home() / "Library/Android/sdk/platform-tools/adb"
    if candidate.exists():
        return str(candidate)
    raise RuntimeError("adb is not on PATH and ~/Library/Android/sdk/platform-tools/adb does not exist")


def adb(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run([adb_binary(), *args], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)


def serial() -> str:
    explicit = os.environ.get("ANDROID_SERIAL")
    if explicit:
        return explicit
    result = adb("devices")
    lines = [line.split()[0] for line in result.stdout.decode(errors="replace").splitlines()[1:] if line.strip().endswith("\tdevice")]
    emulators = [line for line in lines if line.startswith("emulator-")]
    if len(emulators) != 1:
        raise RuntimeError(f"expected exactly one booted emulator, got {lines}")
    return emulators[0]


def connect() -> socket.socket:
    return socket.create_connection(("127.0.0.1", PORT), timeout=2.0)


def ensure_server() -> socket.socket:
    device = serial()
    adb("-s", device, "forward", f"tcp:{PORT}", f"tcp:{PORT}")
    # Starting the activity starts the application process, and the application starts
    # the loopback measurement server. The empty model is never rendered in this mode.
    adb(
        "-s", device, "shell", "am", "start", "-W", "-n", ACTIVITY,
        "--es", "model", "/data/local/tmp/dui-measurer-only.json",
        "--es", "viewportWidth", "390",
        "--es", "viewportHeight", "844",
    )
    deadline = time.time() + 8.0
    while time.time() < deadline:
        try:
            return connect()
        except OSError:
            time.sleep(0.1)
    raise RuntimeError("the Android measurement server did not answer; install and launch the debug APK first")


def main() -> int:
    try:
        sock = ensure_server()
    except Exception as error:
        print(f"android-measurer: {error}", file=sys.stderr)
        return 2
    sock.settimeout(None)
    incoming = sock.makefile("rb")
    try:
        for raw in sys.stdin.buffer:
            if not raw.strip():
                continue
            try:
                sock.sendall(raw if raw.endswith(b"\n") else raw + b"\n")
                response = incoming.readline()
                if not response:
                    raise ConnectionError("measurement server closed the connection")
            except (BrokenPipeError, ConnectionError, OSError):
                sock.close()
                sock = ensure_server()
                incoming = sock.makefile("rb")
                sock.sendall(raw if raw.endswith(b"\n") else raw + b"\n")
                response = incoming.readline()
                if not response:
                    raise ConnectionError("measurement server closed the reconnected connection")
            sys.stdout.buffer.write(response)
            sys.stdout.buffer.flush()
    finally:
        try:
            sock.close()
        except OSError:
            pass
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
