"""Stage a private application and matching source ZIP after CI verification."""

import argparse
import hashlib
import io
import json
import os
import platform
import runpy
import re
import shutil
import subprocess
import tarfile
import tempfile
import sys
import tomllib
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[1]
ARCHIVES = {
    "FFMPEG_ARCHIVE": ("ffmpeg-7.1.5.tar.xz", "de668509caf9e35e3cd162473441fdb29538c6d96ed080292b3cf9e6fc5d558f"),
    "DAV1D_ARCHIVE": ("dav1d-1.5.1.tar.xz", "401813f1f89fa8fd4295805aa5284d9aed9bc7fc1fdbe554af4292f64cbabe21"),
    "NV_ARCHIVE": ("nv-codec-headers-12.1.14.0.tar.xz", "0ca1a0c85b149646fa6ce4d600584507fdccf5a23d58e668d8701e89cee0c3fb"),
}
NOTICE = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense|licence|authors)([._-]|$)", re.I)
MEDIA = re.compile(r"(avcodec|avformat|avutil|swscale|dav1d)[.0-9-]*\.(so|dylib|dll)", re.I)


def run(*args, cwd=ROOT):
    return subprocess.check_output(args, cwd=cwd, encoding="utf-8").strip()


def sha(path):
    digest = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def write_json(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes((json.dumps(data, indent=2, sort_keys=True, ensure_ascii=False) + "\n").encode())


def reject_build_paths(folder, stage):
    roots = {ROOT.resolve(), Path(stage).resolve()}
    cargo_home = os.environ.get("CARGO_HOME")
    if cargo_home:
        roots.add(Path(cargo_home).resolve())
    prefixes = set()
    for root in roots:
        for value in (str(root), root.as_posix(), str(root).replace("\\", "/"),
                      root.as_posix().replace("/", "\\")):
            if value:
                prefixes.add(value.encode())
    # `/tmp/` is a generic runtime fallback string in standard libraries, not
    # a build path. Reject runner/workspace roots and named temporary build paths.
    temp_markers = ("/" + "workspace" + "/", "/tmp/" + "hdr-lumex-",
                    "/tmp/" + "ffmpeg-", "/tmp/" + "dav1d-", "/tmp/" + "rustc-",
                    "/home/" + "runner" + "/", "/home/" + "agent" + "/")
    markers = {value.encode() for value in temp_markers}
    markers.add(b"/Users/" + b"runner/")
    markers.update({b"D:" + b"/" + b"a" + b"/", b"C:" + b"/" + b"Users" + b"/" + b"runneradmin" + b"/"})
    for path in sorted(Path(folder).rglob("*")):
        if not path.is_file():
            continue
        data = path.read_bytes()
        matched_root = next((prefix for prefix in sorted(prefixes, key=len, reverse=True) if prefix in data), None)
        if matched_root is not None:
            raise ValueError(f"Build-local repository/Cargo path in review package: {path.relative_to(folder)}")
        matched_marker = next((marker for marker in sorted(markers, key=len, reverse=True) if marker in data), None)
        if matched_marker is not None:
            label = matched_marker.decode("ascii", errors="replace")
            raise ValueError(f"Build-local runner temp marker {label!r} in review package: {path.relative_to(folder)}")


def pack(folder, output):
    with ZipFile(output, "w", compression=ZIP_DEFLATED) as archive:
        for file in sorted(folder.rglob("*"), key=lambda p: p.as_posix()):
            if file.is_symlink():
                raise ValueError(f"Refusing symlink {file}")
            if not file.is_file():
                continue
            info = ZipInfo(file.relative_to(folder).as_posix())  # Fixed 1980 epoch.
            info.create_system = 3
            mode = 0o755 if file.name in ("hdr-lumex-2", "hdr-lumex-2.exe") or file.suffix == ".sh" else 0o644
            info.external_attr = (0o100000 | mode) << 16
            info.compress_type = ZIP_DEFLATED
            with file.open("rb") as src, archive.open(info, "w") as dst:
                shutil.copyfileobj(src, dst)


def sources(src, commit, system, audit):
    data = subprocess.check_output(["git", "archive", "--format=tar", commit], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(data)) as archive:
        for member in archive:
            if member.isdir():
                continue
            if not member.isfile() or Path(member.name).is_absolute() or ".." in Path(member.name).parts:
                raise ValueError(f"Unsupported Git entry {member.name}")
            dest = src / member.name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(archive.extractfile(member).read())

    build = src / ".build"
    build.mkdir()
    audit["archives"] = {}
    for var, (name, expected) in ARCHIVES.items():
        if var == "NV_ARCHIVE" and system == "macos":
            continue
        file = Path(os.environ.get(var) or ROOT / ".build" / name)
        shutil.copyfile(file, build / name)
        if sha(build / name) != expected:
            raise ValueError(f"Wrong checksum for {name}")
        audit["archives"][name] = expected
    return runpy.run_path(str(src / "tools/registry.py"))["stage"](src, audit)


def notices(src, app, metadata, audit):
    for name in ["LICENSE", "NOTICE", "README.md"]:
        shutil.copyfile(src / name, app / name)
    legal = app / "licenses"
    legal.mkdir()
    for name in ["echarts.LICENSE.txt", "echarts.NOTICE.txt"]:
        shutil.copyfile(src / "assets" / name, legal / name)
    prefix = ROOT / ".build/ffmpeg"
    record = prefix / "share/ffmpeg-build"
    for name in ["COPYING.LGPLv2.1", "LICENSE.md", "dav1d-COPYING"]:
        shutil.copyfile(record / name, legal / name)
    for name in ["config.h", "config_components.h", "config.mak"]:
        data = (record / name).read_bytes()
        prefix = (ROOT / ".build/ffmpeg").resolve()
        source_root = ROOT.resolve()
        values = {str(prefix), prefix.as_posix(), str(prefix).replace("\\", "/"),
                  prefix.as_posix().replace("/", "\\"), str(source_root),
                  source_root.as_posix(), str(source_root).replace("\\", "/"),
                  source_root.as_posix().replace("/", "\\"),
                  "D:" + "/" + "a" + "/", "D:" + "\\" + "a" + "\\",
                  "C:" + "/" + "Users" + "/" + "runneradmin" + "/"}
        if os.name == "nt":
            import subprocess as sp
            for path in (prefix, source_root):
                for option in ("-m", "-u"):
                    values.add(sp.check_output(["cygpath", option, str(path)], text=True).strip())
        for value in sorted(values, key=len, reverse=True):
            data = data.replace(value.encode(), b"<FFMPEG_BUILD_PREFIX>")
        for entry in os.environ.get("PKG_CONFIG_PATH", "").split(os.pathsep):
            suffix = "/usr/share/pkgconfig"
            if entry.endswith(suffix):
                sysroot = entry[:-len(suffix)]
                if sysroot:
                    data = data.replace(sysroot.encode(), b"")
        if any(marker.encode() in data for marker in (
                "/" + "workspace" + "/", "/tmp/" + "hdr-lumex-", "/tmp/" + "ffmpeg-",
                "/tmp/" + "dav1d-", "/tmp/" + "rustc-", "/home/" + "runner" + "/",
                "/home/" + "agent" + "/")):
            raise ValueError(f"Unnormalized build path in {name}")
        (src / "build-record" / name).write_bytes(data)
    if "nv-codec-headers-12.1.14.0.tar.xz" in audit["archives"]:
        shutil.copytree(prefix / "include/ffnvcodec", legal / "ffnvcodec")
    manual = src / "legal"
    supplements = json.loads((manual / "coverage.json").read_text(encoding="utf-8"))
    for path, item in supplements["texts"].items():
        if sha(manual / path) != item["sha256"]:
            raise ValueError(f"Modified supplemental license: {path}")
    active, locked, compile_set = metadata
    shutil.copytree(manual, legal / "supplemental", ignore=shutil.ignore_patterns("windows", "*.py", "__pycache__"))
    crates = []
    for package in sorted(active, key=lambda p: p["id"]):
        if not package["source"]:
            continue
        key = f"{package['name']}-{package['version']}"
        match = supplements["crates"].get(key)
        files = []
        if match:
            if locked[key] != match["checksum"]:
                raise ValueError(f"Supplemental notice mismatch: {key}")
            status = match["status"]
            files = ["supplemental/" + path for path in match["files"]]
            if status in ("verified", "covered") and not files:
                raise ValueError(f"Missing supplemental notice: {key}")
        else:
            # Read the exact archived package, never untracked files from
            # the local Cargo source tree or build-script output.
            with tarfile.open(src / "crates" / (key + ".crate"), "r:gz") as archive:
                for member in archive:
                    if not member.isfile():
                        continue
                    rel = Path(member.name).relative_to(key)
                    if ".." in rel.parts:
                        raise ValueError("Invalid path in crate")
                    if (NOTICE.match(rel.name) or rel.as_posix() == package["license_file"]
                            or rel.parts[0].lower() == "licenses"):
                        name = "cargo/" + key + "/" + rel.as_posix()
                        dest = legal / name
                        dest.parent.mkdir(parents=True, exist_ok=True)
                        dest.write_bytes(archive.extractfile(member).read())
                        files.append(name)
            status = "file-present" if files else "missing"
        crates.append({**{k: package[k] for k in ("name", "version", "authors", "license", "repository")},
                       "scope": "build-or-test" if key in compile_set else "resolution-only",
                       "evidence": status, "files": sorted(files)})
    audit["unresolved_notices"] = {
        p["name"] + "-" + p["version"]: p["scope"] for p in crates
        if p["evidence"] not in ("verified", "covered", "file-present")
    }
    write_json(legal / "inventory.json", {
        "Cargo (current native target, including resolution-only packages)": crates,
        "FFmpeg 7.1.5": "LGPL-2.1-or-later", "dav1d 1.5.1": "BSD-2-Clause",
        "Apache ECharts": "Apache-2.0, see bundled NOTICE and LICENSE",
        "HDR Lumex 2": "GPL-3.0-or-later, see LICENSE and NOTICE",
        "media_sources": audit["archives"],
    })


def windows_runtime(exe, app, audit):
    """Collect only recognized UCRT64 package files; never copy system DLLs."""
    system = Path(os.environ["SystemRoot"]) / "System32"
    ucrt = Path(run("cygpath", "-m", "/ucrt64/bin"))
    queue, visited = [exe], set()
    runtime = audit["runtime"] = {}
    while queue:
        names = re.findall(r"DLL Name:\s*(\S+)", run("objdump", "-p", queue.pop()), re.I)
        if not names:
            raise ValueError("No PE imports found")
        for name in sorted(map(str.lower, names)):
            if name in visited:
                continue
            visited.add(name)
            if not re.fullmatch(r"[a-z0-9_.+-]+\.dll", name) or MEDIA.search(name):
                audit["blocked"].append(name)
                continue
            file = ucrt / name
            if name.startswith(("api-ms-win-", "ext-ms-win-")) or (not file.exists() and (system / name).is_file()):
                runtime[name] = "Windows"
                continue
            try:
                if not file.is_file():
                    raise ValueError("missing from UCRT64")
                queue.append(file)
                owner = run("pacman", "-Qqo", "/ucrt64/bin/" + name)
                if not re.fullmatch(r"mingw-w64-ucrt-x86_64-(libvpl|gcc-libs|libgcc|libstdc[+][+]|libwinpthread|winpthreads)", owner):
                    raise ValueError(f"unreviewed owner {owner}")
                entries = run("pacman", "-Qql", owner).splitlines()
                docs = [p for p in entries if p.startswith("/ucrt64/share/licenses/") and not p.endswith("/")]
                if not docs:
                    raise ValueError(f"no license files for {owner}")
                for doc in docs:
                    dest = app / "licenses" / owner / doc.split("/licenses/")[1]
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(run("cygpath", "-m", doc), dest)
                runtime[name] = {"package": run("pacman", "-Q", owner), "sha256": sha(file)}
                shutil.copyfile(file, app / name)
            except (ValueError, OSError, subprocess.CalledProcessError) as error:
                audit["blocked"].append(f"{name}: {error}")


def check_app(archive, stage, exe_name, audit):
    # Only extract our own freshly generated archive. Verify the files that
    # will actually ship, then run analysis outside the build directory.
    unpacked = stage / "test-app"
    with ZipFile(archive) as package:
        if not package.getinfo(str(exe_name)).external_attr >> 16 & 0o111:
            raise ValueError("Executable mode lost")
        package.extractall(unpacked)
    executable = unpacked / exe_name
    if sha(executable) != audit["binary_sha256"]:
        raise ValueError("Extracted binary hash mismatch")
    executable.chmod(0o755)
    if audit["host"] == "macos":
        import mac_bundle
        mac_bundle.verify(unpacked)
    subprocess.run([sys.executable, ROOT / "tools/smoke.py", executable, "--isolated"], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    exe = parser.parse_args().binary.resolve(strict=True)
    system = {"Darwin": "macos", "Linux": "linux", "Windows": "windows"}[platform.system()]
    arch = {"amd64": "x86_64", "aarch64": "arm64"}.get(platform.machine().lower(), platform.machine().lower())
    commit = run("git", "rev-parse", "HEAD")
    if run("git", "status", "--porcelain", "--untracked-files=no"):
        raise SystemExit("Dirty tracked files. Package only a verified checkout.")
    if os.environ.get("GITHUB_SHA", commit) != commit:
        raise SystemExit("GitHub checkout does not match GITHUB_SHA")
    if exe.name != "hdr-lumex-2" + (".exe" if system == "windows" else ""):
        raise SystemExit("Unexpected executable name")
    out = ROOT / "out"
    out.mkdir(exist_ok=True)
    version = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["package"]["version"]
    base = f"hdr-lumex-2-{system}-{arch}-v{version}"
    if any(out.iterdir()):
        raise SystemExit("Use an empty out/ directory to avoid mixing builds.")
    with tempfile.TemporaryDirectory(dir=ROOT / ".build") as temp:
        stage = Path(temp)
        app, src = stage / "app", stage / "source"
        app.mkdir()
        src.mkdir()
        shutil.copyfile(exe, app / exe.name)
        audit = {"commit": commit, "host": system, "arch": arch, "binary_sha256": sha(app / exe.name),
                 "blocked": [], "version": version, "scope": "native application and corresponding source",
                 "cargo": run("cargo", "--version"), "rustc": run("rustc", "-Vv")}
        metadata = sources(src, commit, system, audit)
        (src / "build-record").mkdir()
        notices(src, app, metadata, audit)
        if system == "linux":
            for source, dest in [
                ("assets/icon.png", "share/icons/hicolor/512x512/apps/hdr-lumex-2.png"),
                ("assets/hdr-lumex-2.desktop", "share/applications/hdr-lumex-2.desktop"),
                ("docs/linux-desktop.md", "LINUX.md"),
            ]:
                (app / dest).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(src / source, app / dest)
        if audit["unresolved_notices"]:
            audit["blocked"].append("Target Cargo packages have unresolved license notices")
        if system == "macos":
            import mac_bundle
            mac_bundle.check_target(metadata, audit)
        if audit["blocked"]:
            write_json(out / "audit.json", audit)
            print("Application and source withheld:", audit["blocked"])
            return 2
        if system == "windows":
            windows_runtime(exe, app, audit)
            if not audit["blocked"]:
                runpy.run_path(str(src / "legal/windows/runtime.py"))["stage"](src, app, audit)
        else:
            deps = run("ldd", exe) if system == "linux" else run("otool", "-L", exe)
            if MEDIA.search(deps) or "not found" in deps:
                audit["blocked"].append("Dynamic media or missing library")
            audit["runtime"] = sorted(line.strip().split()[0] for line in deps.splitlines()[system == "macos":]
                                      if line.strip())
        executable = exe.name
        if system == "macos":
            executable = mac_bundle.stage_bundle(app, src, audit)
        audit["path_scan"] = "passed: repository, Cargo cache, staging and runner temporary paths absent"
        write_json(app / "audit.json", audit)
        write_json(src / "build-record/audit.json", audit)
        reject_build_paths(app, stage)
        reject_build_paths(src, stage)
        files = []
        for kind, folder in [("source", src), ("app", app)]:
            if kind == "app" and audit["blocked"]:
                continue
            file = stage / f"{base}-{kind}.zip"
            pack(folder, file)
            if kind == "app":
                check_app(file, stage, executable, audit)
            files.append(file)
        write_json(out / "audit.json", audit)
        sums = []
        for file in files:
            sums.append(f"{sha(file)}  {file.name}\n")
            file.replace(out / file.name)
        (out / "SHA256SUMS").write_bytes("".join(sums).encode())
        print("".join(sums), end="")
        for file in files:
            print(file.name, (out / file.name).stat().st_size, "bytes")
        print("Outstanding crate notices:", audit["unresolved_notices"])
        if system == "windows":
            print("Runtime dependencies:", audit["runtime"])
        if audit["blocked"]:
            print("Application withheld:", audit["blocked"])
            return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
