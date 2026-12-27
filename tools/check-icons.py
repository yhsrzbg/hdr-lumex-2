"""Inspect the original and both ZIPs. Windows also exercises the shell and GUI."""
import ctypes as c
import hashlib
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
PNG = (ASSETS / "icon.png").read_bytes()
ICO = (ASSETS / "icon.ico").read_bytes()
SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]


def check_resource(exe):
    # Read the PE's group directory and resolve each RT_ICON by ID.
    from ctypes.wintypes import DWORD, HANDLE, LPCWSTR
    kernel = c.WinDLL("kernel32", use_last_error=True)

    def api(name, result, *types):
        fn = getattr(kernel, name)
        fn.argtypes, fn.restype = types, result
        return fn

    load = api("LoadLibraryExW", HANDLE, LPCWSTR, HANDLE, DWORD)
    find = api("FindResourceW", HANDLE, HANDLE, HANDLE, HANDLE)
    length = api("SizeofResource", DWORD, HANDLE, HANDLE)
    resource = api("LoadResource", HANDLE, HANDLE, HANDLE)
    lock = api("LockResource", HANDLE, HANDLE)
    module = load(str(exe), None, 2)  # LOAD_LIBRARY_AS_DATAFILE
    if not module:
        raise c.WinError(c.get_last_error())

    def data(kind, index):
        entry = find(module, index, kind)
        if not entry:
            raise c.WinError(c.get_last_error())
        ptr = lock(resource(module, entry))
        if not ptr:
            raise c.WinError(c.get_last_error())
        return c.string_at(ptr, length(module, entry))

    try:
        group = data(14, 1)
        assert group[:6] == ICO[:6] == struct.pack("<HHH", 0, 1, len(SIZES))
        for i, n in enumerate(SIZES):
            size, offset = struct.unpack_from("<II", ICO, 6 + i * 16 + 8)
            w, h, _, _, _, _, count, rid = struct.unpack_from("<BBBBHHIH", group, 6 + i * 14)
            assert (w or 256, h or 256, count) == (n, n, size)
            assert data(3, rid) == ICO[offset:offset + size]
    finally:
        api("FreeLibrary", c.c_int, HANDLE)(module)
    print("PE RT_GROUP_ICON and RT_ICON match ICO at", SIZES, flush=True)
    extract = c.windll.shell32.ExtractIconExW
    extract.argtypes = [LPCWSTR, c.c_int, c.POINTER(HANDLE), c.POINTER(HANDLE), c.c_uint]
    big, small = HANDLE(), HANDLE()
    assert extract(str(exe), 0, c.byref(big), c.byref(small), 1) and big.value and small.value
    for handle in (big, small):
        c.windll.user32.DestroyIcon(handle)
    print("Shell ExtractIconExW large and small icons OK", flush=True)


def check_window(exe):
    from ctypes.wintypes import DWORD, HWND
    # The headless CI desktop needs software GL. This is a disposable copy
    # outside the ZIP, after the isolated CLI and PE checks have completed.
    for dll in ("opengl32.dll", "libgallium_wgl.dll"):
        shutil.copyfile(Path(sys.executable).parent / dll, exe.parent / dll)
    # Mesa otherwise tries the runner's headless D3D12 device first.
    env = dict(os.environ, GALLIUM_DRIVER="llvmpipe", LIBGL_ALWAYS_SOFTWARE="1")
    user = c.windll.user32
    user.FindWindowW.restype = HWND
    user.SendMessageW.restype = c.c_ssize_t
    with subprocess.Popen([exe], cwd=exe.parent, env=env, stderr=subprocess.PIPE) as process:
        try:
            deadline = time.monotonic() + 35
            while process.poll() is None and time.monotonic() < deadline:
                window = HWND(user.FindWindowW(None, "HDR Lumex 2"))
                owner = DWORD()
                if window:
                    user.GetWindowThreadProcessId(window, c.byref(owner))
                    if owner.value == process.pid and all(
                            user.SendMessageW(window, 0x7F, kind, 0) for kind in (0, 1)):
                        print("Live WM_GETICON ICON_SMALL and ICON_BIG OK")
                        user.PostMessageW(window, 0x10, 0, 0)
                        return
                time.sleep(0.2)
            if process.poll() is not None:
                print(process.stderr.read().decode(errors="replace")[-1500:])
            raise RuntimeError(f"Window icons unavailable, exit={process.poll()}")
        finally:
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()


def main():
    if not __debug__:
        raise SystemExit("Assertions required")
    assert hashlib.sha256(PNG).hexdigest() == "9dca4b47dce1e654f7e78d5574df65b9ffb0d1cb66b96d09f154897b6db7756d"
    if "--pe" in sys.argv:
        check_resource(ROOT / "target/release/hdr-lumex-2.exe")
        return
    with ZipFile(next((ROOT / "out").glob("*-source.zip"))) as source:
        for name in ["assets/icon.png", "assets/icon.ico", "assets/icon-128.png", "assets/icon.rc",
                     "assets/hdr-lumex-2.desktop", "tools/windows-icons.py", "NOTICE", "build.rs"]:
            assert source.read(name) == (ROOT / name).read_bytes(), name
    print("Source ZIP includes matching original PNG, icon sizes, build inputs and NOTICE", flush=True)
    with ZipFile(next((ROOT / "out").glob("*-app.zip"))) as app, tempfile.TemporaryDirectory() as tmp:
        app.extractall(tmp)
        if os.name == "nt":
            exe = Path(tmp) / "hdr-lumex-2.exe"
            check_resource(exe)
            check_window(exe)
        else:
            assert app.read("share/icons/hicolor/512x512/apps/hdr-lumex-2.png") == PNG
            desktop = "share/applications/hdr-lumex-2.desktop"
            assert app.read(desktop) == (ASSETS / "hdr-lumex-2.desktop").read_bytes()
            subprocess.run(["desktop-file-validate", Path(tmp) / desktop], check=True)
            exe = Path(tmp) / "hdr-lumex-2"
            assert app.getinfo(exe.name).external_attr >> 16 & 0o111
            exe.chmod(0o755)
            subprocess.run([sys.executable, ROOT / "tools/gui-smoke.py", exe, Path(tmp) / "shots"], check=True)


if __name__ == "__main__":
    main()
