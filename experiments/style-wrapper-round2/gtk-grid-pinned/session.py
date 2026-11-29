#!/usr/bin/env python3
"""Install Ubuntu 26.10 GTK 4.24.1 under /tmp and run the pinned grid probe.

The host system packages are not upgraded. /tmp is outside the Boat snapshot.
"""

import gzip
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
EVIDENCE = os.path.join(HERE, "evidence")
ROOT = "/tmp/gtk-4241/root"
SRC_MOUNT = "/tmp/gtk-4241/root/work"
SUITE = "stonking"
MIRROR = "https://archive.ubuntu.com/ubuntu"
PACKAGES = f"https://archive.ubuntu.com/ubuntu/dists/{SUITE}/main/binary-amd64/Packages.gz"
MESON = "https://gitlab.gnome.org/GNOME/gtk/-/raw/4.24.1/meson.build"
PINNED_DEB = "4.24.1+ds-1"
HOST_GTK_CANDIDATES = (
    "/usr/lib/x86_64-linux-gnu/libgtk-4.so.1",
    "/lib/x86_64-linux-gnu/libgtk-4.so.1",
)
INSTALL = [
    "libgtk-4-1",
    "gir1.2-gtk-4.0",
    "libgtk-4-common",
    "python3",
    "python3-gi",
    "xvfb",
    "ca-certificates",
]


def log(message):
    line = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()) + " " + message
    print(line, flush=True)
    os.makedirs(EVIDENCE, exist_ok=True)
    with open(os.path.join(EVIDENCE, "commands.log"), "a", encoding="utf-8") as handle:
        handle.write(line + "\n")


def write_json(name, value):
    os.makedirs(EVIDENCE, exist_ok=True)
    path = os.path.join(EVIDENCE, name)
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(value, handle, indent=2)
        handle.write("\n")
    return path


def sha256_file(path):
    if not path or not os.path.isfile(path):
        return None
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def run_stream(args, check=True, env=None, cwd=None):
    log("command=" + " ".join(args))
    with open(os.path.join(EVIDENCE, "commands.log"), "a", encoding="utf-8") as handle:
        process = subprocess.Popen(
            args,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            env=env,
            cwd=cwd,
            text=True,
        )
        assert process.stdout is not None
        for line in process.stdout:
            sys.stdout.write(line)
            handle.write(line)
        code = process.wait()
    if check and code != 0:
        raise SystemExit(code)
    return code


def capture(args):
    result = subprocess.run(args, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=False)
    return result.returncode, (result.stdout or "").strip()


def find_host_gtk():
    for path in HOST_GTK_CANDIDATES:
        if os.path.isfile(path):
            return path
    code, text = capture(["bash", "-lc", "ldconfig -p | awk '/libgtk-4\\.so/{print $NF; exit}'"])
    if code == 0 and os.path.isfile(text):
        return text
    return None


def git_repos():
    code, text = capture(["bash", "-lc", "find /home/user -maxdepth 3 -name .git -type d -print 2>/dev/null"])
    repos = []
    if code != 0 or not text:
        return repos
    for git_dir in text.splitlines():
        root = os.path.dirname(git_dir)
        head = capture(["git", "-C", root, "rev-parse", "HEAD"])
        status = capture(["git", "-C", root, "status", "--porcelain"])
        repos.append({"path": root, "head": head[1], "status": status[1]})
    return repos


def baseline():
    host_gtk = find_host_gtk()
    code, gtk_mod = capture(["pkg-config", "--modversion", "gtk4"])
    return {
        "dpkgStatusSha256": sha256_file("/var/lib/dpkg/status"),
        "hostGtkPath": host_gtk,
        "hostGtkSha256": sha256_file(host_gtk),
        "pkgConfigGtk": gtk_mod if code == 0 else None,
        "repos": git_repos(),
        "os": capture(["bash", "-lc", ". /etc/os-release && printf %s \"$PRETTY_NAME\""])[1],
    }


def fetch(url, timeout=90):
    with urllib.request.urlopen(url, timeout=timeout) as response:
        return response.read()


def package_versions():
    raw = gzip.decompress(fetch(PACKAGES))
    wanted = {
        "libgtk-4-1",
        "gir1.2-gtk-4.0",
        "libglib2.0-0t64",
        "libpango-1.0-0",
        "libcairo2",
        "debootstrap",
    }
    found = {}
    for block in raw.decode("utf-8", "replace").split("\n\n"):
        fields = {}
        for line in block.splitlines():
            if line.startswith(" ") or ":" not in line:
                continue
            key, value = line.split(":", 1)
            fields[key] = value.strip()
        name = fields.get("Package")
        if name in wanted and name not in found:
            found[name] = {
                "version": fields.get("Version"),
                "filename": fields.get("Filename"),
                "sha256": fields.get("SHA256"),
            }
    return found


def meson_check():
    try:
        body = fetch(MESON)
    except Exception as error:
        return {"fetched": False, "error": str(error)}
    text = body.decode("utf-8", "replace")
    return {
        "fetched": True,
        "sha256": hashlib.sha256(body).hexdigest(),
        "bytes": len(body),
        "versionLine": "version: '4.24.1'" in text,
        "glibReq": "glib_req           = '>= 2.89.3'" in text,
        "gstreamerOptional": "required: get_option('media-gstreamer')" in text,
        "introspectionFeature": "required: get_option('introspection')" in text,
        "waylandProtocolsAssigned": "wayland_proto_req  = '>= 1.48'" in text,
    }


def enter_namespace():
    mode = os.environ.get("GTK_PINNED_NS")
    if mode:
        log(f"namespace={mode} euid={os.geteuid()}")
        return mode
    # Real root can extract the distro debs. A user namespace stops tar on
    # security.capability and leaves no root. sudo writes only under /tmp.
    sudo = shutil.which("sudo")
    if sudo and subprocess.run([sudo, "-n", "true"], check=False).returncode == 0:
        log("enter sudo -n")
        os.execv(sudo, [
            sudo, "-n", "env",
            f"PATH={os.environ.get('PATH', '')}",
            "GTK_PINNED_NS=sudo",
            sys.executable, os.path.abspath(__file__),
        ])
    unshare = shutil.which("unshare")
    if unshare:
        probe = subprocess.run(
            [unshare, "--user", "--map-root-user", "--mount", "--pid", "--fork", "true"],
            check=False,
        )
        if probe.returncode == 0:
            log("enter unshare user mount pid")
            os.execv(unshare, [
                unshare, "--user", "--map-root-user", "--mount", "--pid", "--fork",
                "--propagation", "private",
                "env", f"PATH={os.environ.get('PATH', '')}", "GTK_PINNED_NS=unshare",
                sys.executable, os.path.abspath(__file__),
            ])
    return None


def mount_tree():
    os.makedirs(f"{ROOT}/proc", exist_ok=True)
    os.makedirs(f"{ROOT}/sys", exist_ok=True)
    os.makedirs(f"{ROOT}/dev", exist_ok=True)
    os.makedirs(SRC_MOUNT, exist_ok=True)
    specs = [
        ["mount", "-t", "proc", "proc", f"{ROOT}/proc"],
        ["mount", "-t", "sysfs", "sysfs", f"{ROOT}/sys"],
        ["mount", "--bind", "/dev", f"{ROOT}/dev"],
        ["mount", "--bind", "/dev/pts", f"{ROOT}/dev/pts"],
        ["mount", "--bind", REPO, SRC_MOUNT],
    ]
    for args in specs:
        if subprocess.run(args, check=False).returncode != 0:
            log("mount-failed " + " ".join(args))


def unmount_tree():
    for path in (SRC_MOUNT, f"{ROOT}/dev/pts", f"{ROOT}/dev", f"{ROOT}/sys", f"{ROOT}/proc"):
        subprocess.run(["umount", "-l", path], check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def chroot_env(host):
    env = os.environ.copy()
    for key in (
        "LD_LIBRARY_PATH", "LD_PRELOAD", "GI_TYPELIB_PATH", "PKG_CONFIG_PATH",
        "GTK_PATH", "DISPLAY", "WAYLAND_DISPLAY", "GDK_SCALE", "GTK_GRID_NATIVE_SCALE_APPLIED",
    ):
        env.pop(key, None)
    env.update({
        "HOME": "/tmp",
        "GTK_A11Y": "none",
        "NO_AT_BRIDGE": "1",
        "GDK_BACKEND": "x11",
        "GSK_RENDERER": "cairo",
        "DEBIAN_FRONTEND": "noninteractive",
        "GTK_PINNED_HOST_GTK_SHA256": host.get("hostGtkSha256") or "",
        "GTK_PINNED_HOST_GTK_PATH": host.get("hostGtkPath") or "",
        "LANG": "C.UTF-8",
    })
    return env


def installed_version():
    code, text = capture(["chroot", ROOT, "dpkg-query", "-W", "-f", "${Version}", "libgtk-4-1"])
    return text if code == 0 else ""


def install_runtime(tool, debootstrap_dir):
    if installed_version().startswith(PINNED_DEB):
        log(f"runtime already {installed_version()}")
        return
    os.makedirs(ROOT, exist_ok=True)
    env = os.environ.copy()
    if debootstrap_dir:
        env["DEBOOTSTRAP_DIR"] = debootstrap_dir
    run_stream([
        tool, "--keyring=/usr/share/keyrings/ubuntu-archive-keyring.gpg", "--variant=minbase", "--components=main,universe",
        SUITE, ROOT, MIRROR,
    ], env=env)
    os.makedirs(f"{ROOT}/etc/apt/preferences.d", exist_ok=True)
    with open(f"{ROOT}/etc/apt/sources.list", "w", encoding="utf-8") as handle:
        handle.write(f"deb {MIRROR} {SUITE} main universe\n")
    with open(f"{ROOT}/etc/apt/preferences.d/gtk-4.24.1", "w", encoding="utf-8") as handle:
        handle.write(
            "Package: libgtk-4-1 gir1.2-gtk-4.0 libgtk-4-common\n"
            f"Pin: version {PINNED_DEB}\n"
            "Pin-Priority: 1001\n"
        )
    if os.path.isfile("/etc/resolv.conf"):
        shutil.copy("/etc/resolv.conf", f"{ROOT}/etc/resolv.conf")
    mount_tree()
    env = chroot_env({})
    run_stream(["chroot", ROOT, "apt-get", "update"], env=env)
    run_stream(["chroot", ROOT, "apt-get", "install", "-y", "--no-install-recommends", *INSTALL], env=env)
    version = installed_version()
    if version != PINNED_DEB and not version.startswith(PINNED_DEB):
        raise RuntimeError(f"installed libgtk-4-1 {version or 'missing'}, wanted {PINNED_DEB}")


def write_marker():
    code, text = capture(["chroot", ROOT, "dpkg-query", "-W", "-f", "${Package} ${Version}\\n",
                          "libgtk-4-1", "gir1.2-gtk-4.0", "libglib2.0-0t64", "libpango-1.0-0", "libcairo2", "libc6"])
    with open(f"{ROOT}/etc/gtk-pinned-runtime", "w", encoding="utf-8") as handle:
        handle.write(f"suite={SUITE}\n")
        handle.write(text + "\n")
    return {"dpkgQueryExit": code, "packages": text}


def clear_probe_outputs():
    for name in (
        "native-placement.json", "native-placement-scale-1.json", "native-placement-scale-2.json",
        "neutral-fact.json", "target-fixture.json", "changed-fixture.json", "withheld-css.json",
        "lower-summary.json", "scale-1.json", "scale-2.json", "report.json", "probe-error.json", "library.json",
    ):
        path = os.path.join(EVIDENCE, name)
        if os.path.isfile(path):
            os.remove(path)
    png = os.path.join(EVIDENCE, "png")
    if os.path.isdir(png):
        shutil.rmtree(png)


def cross_check():
    path = os.path.join(EVIDENCE, "scale-1.json")
    if not os.path.isfile(path):
        return {"ok": False, "reason": "no scale-1 observation"}
    observation = json.load(open(path, encoding="utf-8"))
    rows = []
    for item in (observation.get("linked") or {}).get("maps") or []:
        mapped = item.get("path")
        if not mapped or not mapped.startswith("/"):
            continue
        chroot_file = ROOT + mapped
        rows.append({
            "mapped": mapped,
            "probeSha256": item.get("sha256"),
            "chrootSha256": sha256_file(chroot_file),
            "matchesChrootFile": item.get("sha256") == sha256_file(chroot_file),
        })
    gtk_rows = [row for row in rows if "libgtk-4" in row["mapped"]]
    return {
        "ok": bool(gtk_rows) and all(row["matchesChrootFile"] for row in gtk_rows),
        "rows": rows,
    }


def node_prepare():
    prefix = os.path.join(REPO, "experiments/style-wrapper-round2")
    run_stream(["npm", "ci", "--ignore-scripts", "--prefix", prefix], cwd=REPO)
    run_stream([
        "node", "--test",
        os.path.join(prefix, "gtk-grid-native/lower.test.mjs"),
        os.path.join(prefix, "gtk-grid-native/gate.test.mjs"),
        os.path.join(prefix, "gtk-grid-native/score.test.mjs"),
        os.path.join(prefix, "gtk-grid-pinned/compare.test.mjs"),
    ], cwd=prefix)


def probe(host):
    env = chroot_env(host)
    drive = "/work/experiments/style-wrapper-round2/gtk-grid-pinned/drive.py"
    lower = os.path.join(HERE, "lower-run.mjs")
    score = os.path.join(HERE, "score-run.mjs")
    for scale in ("1", "2"):
        run_stream(["chroot", ROOT, "xvfb-run", "-a", "-s", "-screen 0 3200x2000x24", "python3", drive, "extract", "--scale", scale], env=env)
        if scale == "1":
            run_stream(["node", lower], env=os.environ.copy())
    for scale in ("1", "2"):
        run_stream(["chroot", ROOT, "xvfb-run", "-a", "-s", "-screen 0 3200x2000x24", "python3", drive, "realize", "--scale", scale], env=env)
    return run_stream(["node", score], env=os.environ.copy(), check=False)


def main():
    os.makedirs(EVIDENCE, exist_ok=True)
    before = baseline()
    write_json("baseline-before.json", before)
    mode = enter_namespace()
    global ROOT, SRC_MOUNT
    scratch = tempfile.mkdtemp(prefix="gtk-4241-")
    ROOT = os.path.join(scratch, "root")
    SRC_MOUNT = os.path.join(ROOT, "work")
    os.environ["HOME"] = os.path.join(scratch, "home")
    os.environ["NPM_CONFIG_CACHE"] = os.path.join(scratch, "npm-cache")
    os.makedirs(os.environ["HOME"], exist_ok=True)
    os.makedirs(os.environ["NPM_CONFIG_CACHE"], exist_ok=True)
    resolution = {
        "suite": SUITE,
        "mirror": MIRROR,
        "pinnedDeb": PINNED_DEB,
        "namespace": mode,
        "sourceBuildStarted": False,
        "probeStarted": False,
        "baselineBefore": before,
        "diskFreeBytes": shutil.disk_usage("/tmp").free,
        "meson": meson_check(),
    }
    if mode is None:
        resolution["runtime"] = "unavailable"
        resolution["reason"] = "neither user-namespace unshare nor passwordless sudo is available, so the glibc 2.43 distro root was not created and no source build was started"
        write_json("runtime-resolution.json", resolution)
        raise SystemExit(2)
    try:
        packages = package_versions()
        resolution["packages"] = packages
        gtk = (packages.get("libgtk-4-1") or {}).get("version")
        if gtk != PINNED_DEB:
            resolution["runtime"] = "unavailable"
            resolution["reason"] = f"stonking libgtk-4-1 index version is {gtk}, not {PINNED_DEB}"
            write_json("runtime-resolution.json", resolution)
            raise SystemExit(2)
        if resolution["diskFreeBytes"] < 3 * 1024 ** 3:
            resolution["runtime"] = "unavailable"
            resolution["reason"] = f"/tmp has {resolution['diskFreeBytes']} bytes free, under the 3 GiB floor for a distro root"
            write_json("runtime-resolution.json", resolution)
            raise SystemExit(2)
        if not shutil.which("node") or not shutil.which("npm"):
            resolution["runtime"] = "unavailable"
            resolution["reason"] = "node or npm is absent on the host, so pngjs from the parent lockfile cannot score frames"
            write_json("runtime-resolution.json", resolution)
            raise SystemExit(2)
        tool = shutil.which("debootstrap")
        if not tool or not os.path.isfile(f"/usr/share/debootstrap/scripts/{SUITE}"):
            raise RuntimeError(f"debootstrap with {SUITE} suite support is required in the scratch VM")
        debootstrap_dir = None
        resolution["debootstrap"] = {"tool": tool, "dir": debootstrap_dir}
        install_runtime(tool, debootstrap_dir)
        if not os.path.ismount(SRC_MOUNT):
            mount_tree()
        resolution["installed"] = write_marker()
        resolution["runtime"] = "ubuntu-stonking-chroot"
        resolution["root"] = ROOT
        write_json("runtime-resolution.json", resolution)
        node_prepare()
        clear_probe_outputs()
        resolution["probeStarted"] = True
        score_code = probe(before)
        resolution["scoreExit"] = score_code
        resolution["linkedCrossCheck"] = cross_check()
        write_json("runtime-resolution.json", resolution)
        if score_code != 0:
            raise SystemExit(score_code)
    except SystemExit as exit_status:
        resolution["exit"] = exit_status.code
        write_json("runtime-resolution.json", resolution)
        raise
    except Exception as error:
        resolution["error"] = f"{type(error).__name__}: {error}"
        if "runtime" not in resolution:
            resolution["runtime"] = "unavailable"
        write_json("runtime-resolution.json", resolution)
        raise
    finally:
        after = baseline()
        write_json("baseline-after.json", after)
        same_dpkg = after.get("dpkgStatusSha256") == before.get("dpkgStatusSha256")
        same_donor = after.get("repos") == before.get("repos")
        same_host_gtk = after.get("hostGtkSha256") == before.get("hostGtkSha256")
        write_json("baseline-compare.json", {
            "dpkgUnchanged": same_dpkg,
            "donorUnchanged": same_donor,
            "hostGtkUnchanged": same_host_gtk,
            "before": before,
            "after": after,
        })
        unmount_tree()
        subprocess.run(["chmod", "-R", "a+rX", EVIDENCE], check=False)


if __name__ == "__main__":
    main()
