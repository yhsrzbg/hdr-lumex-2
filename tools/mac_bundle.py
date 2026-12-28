"""Stage a self-contained Apple Silicon app, using system frameworks only."""
import hashlib
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import tempfile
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


ICON = "AppIcon.icns"
PNG_SHA = "9dca4b47dce1e654f7e78d5574df65b9ffb0d1cb66b96d09f154897b6db7756d"


def make_icon(source, dest):
    if hashlib.sha256(source.read_bytes()).hexdigest() != PNG_SHA:
        raise ValueError("Unexpected application artwork")
    # Use the original pixels for 512 and 256@2x. No raster larger than the source.
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp) / "AppIcon.iconset"
        folder.mkdir()
        for points in (16, 32, 128, 256, 512):
            for scale in (1, 2):
                pixels = points * scale
                if pixels > 512:
                    continue
                suffix = "@2x" if scale == 2 else ""
                file = folder / f"icon_{points}x{points}{suffix}.png"
                if pixels == 512:
                    shutil.copyfile(source, file)
                else:
                    read("sips", "-Z", str(pixels), source, "--out", file)
        read("iconutil", "-c", "icns", folder, "-o", dest)
        restored = Path(tmp) / "Restored.iconset"
        read("iconutil", "-c", "iconset", dest, "-o", restored)
        for file in folder.glob("*.png"):
            dimensions = read("sips", "-g", "pixelWidth", "-g", "pixelHeight", restored / file.name)
            size = int(file.stem.split("_")[1].split("x")[0]) * (2 if "@" in file.name else 1)
            if f"pixelWidth: {size}" not in dimensions or f"pixelHeight: {size}" not in dimensions:
                raise ValueError(f"Unexpected icon dimensions for {file.name}")
    print("ICNS round trip OK: 9 representations, 16 to 512 pixels")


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
    make_icon(src / "assets/icon.png", resources / ICON)
    audit["apple"]["icon_sha256"] = hashlib.sha256((resources / ICON).read_bytes()).hexdigest()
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
        "CFBundleIconFile": ICON,
        "CFBundlePackageType": "APPL",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleShortVersionString": version.split("-")[0],
        "CFBundleVersion": version.split("-")[0],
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
    contents = app / BUNDLE / "Contents"
    info = plistlib.loads((contents / "Info.plist").read_bytes())
    seal = plistlib.loads((contents / "_CodeSignature/CodeResources").read_bytes())
    digest = hashlib.sha256((contents / "Resources" / ICON).read_bytes()).digest()
    if info.get("CFBundleIconFile") != ICON or seal["files2"]["Resources/" + ICON]["hash2"] != digest:
        raise ValueError("App icon metadata or seal mismatch")
    print("CFBundleIconFile and sealed ICNS verified", digest.hex())
    read("codesign", "--verify", "--deep", "--strict", app / BUNDLE)
    details = subprocess.check_output(["codesign", "-dv", "--verbose=4", app / BUNDLE],
                                      text=True, stderr=subprocess.STDOUT)
    if "Signature=adhoc" not in details:
        raise ValueError("Expected ad hoc code signature")
