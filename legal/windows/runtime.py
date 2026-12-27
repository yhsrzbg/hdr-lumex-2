"""Match UCRT64 DLLs to signed MSYS2 packages and stage corresponding sources."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

LOCK = Path(__file__).with_name("msys2.json")
INDEX = json.loads(LOCK.read_text(encoding="utf-8"))


def verify(file, digest):
    with file.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
            raise ValueError(f"MSYS2 digest mismatch: {file}")


def fetch(folder, name, repo):
    entry = INDEX["archives"][name]
    for filename, key in [(name, "sha256"), (name + ".sig", "signature_sha256")]:
        target = folder / filename
        cache = os.environ.get("MSYS2_RUNTIME_ARCHIVES")
        if cache:
            shutil.copyfile(Path(cache) / filename, target)
        else:
            subprocess.run([
                "curl", "--proto", "=https", "-fsSL", "--retry", "3", "--connect-timeout", "30",
                "--max-time", "450", "-o", filename, INDEX["url"] + repo + "/" + filename,
            ], check=True, cwd=folder)
        verify(target, entry[key])


def extract_zstd(folder, archive, members):
    """Decompress explicitly before selective tar extraction on MSYS2.

    GNU tar's automatic zstd child exits with status 70 on the Windows runner
    for a verified libgcc package. Keeping the two stages separate also makes
    decompressor failures visible and lets tar read a normal archive.
    """
    folder = Path(folder)
    archive = Path(archive)
    if not archive.is_absolute():
        archive = folder / archive
    tarball = archive.with_suffix("")
    try:
        with tarball.open("wb") as output:
            subprocess.run(["zstd", "-q", "-d", "-c", archive.name],
                           cwd=folder, stdout=output, check=True)
        subprocess.run(["tar", "-xf", tarball.name, *members], cwd=folder, check=True)
    finally:
        tarball.unlink(missing_ok=True)


def stage(src, app, audit):
    """Called after PE import traversal. Never substitute runtime DLLs."""
    bundled = {k: v for k, v in audit["runtime"].items() if v != "Windows"}
    if set(bundled) != set(INDEX["dlls"]) or set(bundled) != {p.name for p in app.glob("*.dll")}:
        raise ValueError(f"Review changed UCRT64 dependency set: {sorted(bundled)}")
    sources = src / ".build/msys2"
    sources.mkdir(parents=True)
    records = src / "build-record/msys2"
    records.mkdir(parents=True)
    source_hashes = audit["msys2_sources"] = {}
    for dll, entry in INDEX["dlls"].items():
        owner, version, base = entry["owner"], entry["version"], entry["base"]
        if bundled[dll] != {"package": f"{owner} {version}", "sha256": entry["sha256"]}:
            raise ValueError(f"Unreviewed runtime: {dll} {bundled[dll]}")
        verify(app / dll, entry["sha256"])
        binary = f"{owner}-{version}-any.pkg.tar.zst"
        with tempfile.TemporaryDirectory(dir=records) as temp:
            work = Path(temp)
            fetch(work, binary, "ucrt64")
            member = "ucrt64/bin/" + dll
            extract_zstd(work, binary,
                         [member, ".BUILDINFO", ".PKGINFO", *entry["licenses"]])
            verify(work / member, entry["sha256"])
            record = records / owner
            record.mkdir()
            for name in [".BUILDINFO", ".PKGINFO"]:
                shutil.copyfile(work / name, record / name)
            build = (record / ".BUILDINFO").read_text(encoding="utf-8").splitlines()
            for key, value in {"pkgname": owner, "pkgbase": base, "pkgver": version,
                               "pkgbuild_sha256sum": entry["pkgbuild_sha256"]}.items():
                if f"{key} = {value}" not in build:
                    raise ValueError(f"MSYS2 build metadata mismatch: {binary} {key}")
            for rel, expected in entry["licenses"].items():
                verify(work / rel, expected)
                dest = app / "licenses" / owner
                if rel == "ucrt64/share/vpl/licensing/third-party-programs.txt":
                    dest = dest / "libvpl/third-party-programs.txt"
                    shutil.copyfile(work / rel, dest)
                else:
                    dest /= Path(rel).relative_to("ucrt64/share/licenses")
                verify(dest, expected)
        source = f"{base}-{version}.src.tar.zst"
        if source not in source_hashes:
            fetch(sources, source, "sources")
            extract_zstd(sources, source, [base + "/PKGBUILD"])
            source_hashes[source] = INDEX["archives"][source]["sha256"]
        verify(sources / base / "PKGBUILD", entry["pkgbuild_sha256"])
    license_file = LOCK.with_name("MINGW-packages-LICENSE.txt")
    verify(license_file, INDEX["recipes"]["license_sha256"])
    shutil.copyfile(license_file, app / "licenses" / license_file.name)
    shutil.copyfile(LOCK, app / "licenses/msys2.json")
    shutil.copyfile(src / "docs/windows-runtime.md", app / "licenses/windows-runtime.md")
