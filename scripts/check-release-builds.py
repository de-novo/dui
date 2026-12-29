"""Build the real CLI across tag changes without modifying the original checkout."""
import json
import os
from pathlib import Path
import select
import shutil
import subprocess
import tempfile
import tomllib
from urllib.request import urlopen

root = Path(__file__).resolve().parents[1]
base = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"]
stable = f"v{base}"
major = int(base.split(".")[0]) + 1

with tempfile.TemporaryDirectory(prefix="dui-versions-") as temp:
    repo = Path(temp) / "source"
    subprocess.run(["git", "clone", "--quiet", "--no-tags", str(root), str(repo)], check=True)
    env = {**os.environ, "DUI_REPO_URL": str(repo), "CARGO_TARGET_DIR": str(Path(temp) / "target")}
    env.pop("DUI_VERSION", None)
    env.pop("DUI_VIEWER", None)
    env.pop("DUI_EMBED_GPUI_WASM", None)
    env.pop("DUI_EMBED_CANVAS", None)
    env.pop("DUI_SKIP_CANVAS", None)
    supplied = env.pop("DUI_GPUI_WEB_DIR", None)
    if supplied:
        web = Path(supplied).resolve()
    else:
        # Version CI has no Trunk. Exercise the same embed and HTTP paths with
        # a tiny valid WASM module, outside both the checkout and target tree.
        web = Path(temp) / "web"
        web.mkdir()
        (web / "index.html").write_text('<link href="./dui-render-gpui-web.wasm">')
        (web / "dui-render-gpui-web.wasm").write_bytes(b"\0asm\x01\0\0\0")
    build_env = {**env, "DUI_EMBED_GPUI_WASM": "1", "DUI_GPUI_WEB_DIR": str(web)}

    def run(*args):
        return subprocess.check_output(args, cwd=repo, env=env, text=True).strip()

    run("git", "switch", "-qc", "version-test")
    run("git", "config", "user.name", "Version fixture")
    run("git", "config", "user.email", "version@example.invalid")
    (repo / "node_modules").symlink_to(root / "node_modules", target_is_directory=True)
    # The version checks only stage the pages, so reuse the site built by `npm run build:site`.
    shutil.copytree(root / "site/dist", repo / "site/dist")

    def check_viewer(cli):
        index = (web / "index.html").read_bytes()
        wasm = next(p for p in web.glob("dui-render-gpui-web*.wasm") if p.name.encode() in index)
        with subprocess.Popen([cli, "open", "--no-open"], cwd=repo, env=env,
                              stdout=subprocess.PIPE, text=True) as server:
            try:
                assert select.select([server.stdout], [], [], 15)[0], "dui open timed out"
                url = server.stdout.readline().strip()
                assert url.startswith("http://127.0.0.1:"), url
                for path, expected, mime in [("/", index, "text/html"),
                                             ("/" + wasm.name, wasm.read_bytes(), "application/wasm")]:
                    with urlopen(url + path, timeout=15) as response:
                        assert response.status == 200 and response.headers.get_content_type() == mime
                        assert response.read() == expected, path
                        print(f"GET {path} {response.status} {mime} ({len(expected)} bytes)")
            finally:
                server.terminate()
        canvas = subprocess.run([cli, "open", "--viewer", "canvas", "--no-open"], cwd=repo, env=env,
                                capture_output=True, text=True)
        assert canvas.returncode == 2, canvas
        canvas_reply = json.loads(canvas.stdout)
        assert "GPUI WebAssembly viewer" in canvas_reply["reason"], canvas_reply

    def check_build(version, tag, latest, update):
        subprocess.run(["cargo", "build", "--locked", "--quiet", "--bin", "dui"],
                       cwd=repo, env=build_env, check=True)
        cli = Path(env["CARGO_TARGET_DIR"]) / "debug/dui"
        actual = json.loads(run(cli, "--version"))
        assert actual == {"name": "dui", "version": version, "tag": tag}, actual
        initialize = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}
        reply = subprocess.check_output([cli, "mcp"], cwd=repo, env=env, text=True,
                                        input=json.dumps(initialize) + "\n")
        assert json.loads(reply)["result"]["serverInfo"]["version"] == version
        check = json.loads(run(cli, "update", "--check"))
        assert check["current"] == f"v{version}" and check["latest"] == latest, check
        assert check["updateAvailable"] == update, check
        assert check["nextTag"] == (latest if update else None), check
        if tag == stable:
            check_viewer(cli)

    def development():
        return base + "-dev+" + run("git", "rev-parse", "--short=12", "HEAD")

    def check_pages(expected, directory):
        output = Path(temp) / directory
        run(
            "cargo", "run", "--quiet", "--locked", "-p", "dui-check", "--example", "showcase", "--",
            "stage", str(output), "--source-only",
        )
        assert run("sh", str(output / "install"), "--print-ref") == expected
        assert f'/blob/{expected}/README.md"' in (output / "showcase.html").read_text()
        for page in output.glob("*.html"):
            assert f"data-install-ref>{expected}</span>" in page.read_text(), page

    run("git", "tag", stable + "-rc.1")
    check_build(development(), None, None, False)
    check_pages("main", "empty")
    run("git", "tag", "-a", stable, "-m", "local release")
    check_build(base, stable, stable, False)
    run("git", "pack-refs", "--all")
    check_build(base, stable, stable, False)
    run("git", "commit", "--allow-empty", "-qm", "first development build")
    check_build(development(), None, stable, True)
    run("git", "commit", "--allow-empty", "-qm", "next development build")
    check_build(development(), None, stable, True)
    for tag in [f"v{major}.0.2", f"v{major}.0.10", f"v0{major}.0.99"]:
        run("git", "tag", tag, "HEAD~1")
    check_build(development(), None, f"v{major}.0.10", True)
    check_pages(f"v{major}.0.10", "released")
    run("git", "tag", f"v{major}.0.0")
    mismatch = subprocess.run(["cargo", "build", "--locked", "--bin", "dui"], cwd=repo,
                              env=build_env, capture_output=True, text=True)
    assert mismatch.returncode and "release tag must match" in mismatch.stderr, mismatch.stderr
    print("Verified development revisions, exact releases, updates, tag mismatch, installer and Pages")
