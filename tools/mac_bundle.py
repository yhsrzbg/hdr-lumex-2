"""Stage a self-contained Apple Silicon app, using system frameworks only."""
import hashlib
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import tomllib

BUNDLE = Path("HDR Lumex 2.app")
EXEC = BUNDLE / "Contents/MacOS/hdr-lumex-2"


def read(*args):
    return subprocess.check_output(args, text=True).strip()


def check_target(metadata, audit):
    if audit["arch"] != "arm64" or audit["rust_sources"]["target"] != "aarch64-apple-darwin":
        raise ValueError("Expected native Apple Silicon")
    # Inspect both used dependencies and additional offline resolution sources.
    names = {p["name"] for p in metadata[0]}
    forbidden = sorted(n for n in names if n.startswith(
        ("objc", "block2", "dispatch", "core-foundation", "core-graphics", "cocoa", "metal"))
        or n in {"block", "malloc_buf", "winit", "rfd", "eframe"})
    if forbidden:
        raise ValueError(f"Unexpected macOS binding sources: {forbidden}")
    if not {"egui", "egui_glow", "egui_plot"} <= names:
        raise ValueError("Missing native GUI crates")
    audit["apple"] = {
        "xcode": read("xcodebuild", "-version"),
        "sdk": read("xcrun", "--sdk", "macosx", "--show-sdk-version"),
        "runner": read("sw_vers", "-productVersion"),
        "excluded_bindings_found": forbidden,
        "features": ["apple-gui"],
    }


def stage_bundle(app, src, audit):
    if audit["blocked"] or not audit["runtime"] or any(
            not lib.startswith(("/System/Library/Frameworks/", "/usr/lib/"))
            for lib in audit["runtime"]):
        raise ValueError("Unexpected linked libraries: " + repr(audit["runtime"]))
    binary = app / EXEC
    binary.parent.mkdir(parents=True)
    (app / binary.name).rename(binary)
    binary.chmod(0o755)
    # Keep notices when users move only the .app into Applications.
    resources = app / BUNDLE / "Contents/Resources"
    resources.mkdir()
    for name in ("LICENSE", "NOTICE", "licenses"):
        (app / name).rename(resources / name)
    shutil.copyfile(src / "docs/macos.md", app / "MACOS.md")
    shutil.copyfile(src / "docs/macos-licenses.md", resources / "macos-licenses.md")
    if read("lipo", "-archs", binary) != "arm64":
        raise ValueError("Not an arm64-only application")
    version = tomllib.loads((src / "Cargo.toml").read_text())["package"]["version"]
    minimum = re.search(r"\bminos\s+([\d.]+)", read("xcrun", "vtool", "-show-build", binary))[1]
    plist = {
        "CFBundleName": "HDR Lumex 2",
        "CFBundleIdentifier": "io.github.yhsrzbg.hdr-lumex-2",
        "CFBundleExecutable": binary.name,
        "CFBundlePackageType": "APPL",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleShortVersionString": version.split("-")[0],
        "CFBundleVersion": "1",
        "LSMinimumSystemVersion": minimum,
        "NSHighResolutionCapable": True,
        "CFBundleDocumentTypes": [{
            "CFBundleTypeName": "Video",
            "CFBundleTypeRole": "Viewer",
            "LSHandlerRank": "Alternate",
            "CFBundleTypeExtensions": ["mp4", "mov", "mkv", "ts", "m2ts", "webm", "m4v"],
        }],
    }
    info = app / BUNDLE / "Contents/Info.plist"
    info.write_bytes(plistlib.dumps(plist))
    read("plutil", "-lint", info)
    # Ad hoc seal for Apple Silicon integrity. No identity, timestamp or notarization.
    read("codesign", "--force", "--sign", "-", "--timestamp=none", app / BUNDLE)
    verify(app)
    audit["apple"].update(min_os=minimum, version=version, signature="ad hoc",
                          notarized=False, developer_id=False)
    audit["binary_sha256"] = hashlib.sha256(binary.read_bytes()).hexdigest()
    return EXEC


def verify(app):
    read("codesign", "--verify", "--deep", "--strict", app / BUNDLE)
    details = subprocess.check_output(["codesign", "-dv", "--verbose=4", app / BUNDLE],
                                      text=True, stderr=subprocess.STDOUT)
    if "Signature=adhoc" not in details:
        raise ValueError("Expected ad hoc code signature")
