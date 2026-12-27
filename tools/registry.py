"""Build a Cargo local registry, retaining only the selected native target's sources."""
import hashlib
import json
import shutil
import subprocess
import tempfile
import os
import tomllib
from pathlib import Path


def cargo(root, *args, env=None):
    return subprocess.check_output(["cargo", *args, "--locked", "--quiet"], cwd=root, env=env,
                                   encoding="utf-8").strip()


def index_path(name):
    name = name.lower()
    if len(name) < 3:
        return Path(str(len(name)), name)
    if len(name) == 3:
        return Path("3", name[0], name)
    return Path(name[:2], name[2:4], name)


def closure(root, target, env=None):
    # Include build scripts, proc macros and dev dependencies for tests.
    cmd = ["tree", "--offline", "--target", target, "--edges", "normal,build,dev",
           "--prefix", "none", "--format", "{p}"]
    if "apple-darwin" not in target:
        cmd.extend(["--features", "static-ffmpeg"])
    else:
        cmd.extend(["--no-default-features", "--features", "apple-gui"])
    rows = cargo(root, *cmd, env=env).splitlines()
    return {line.split(" (")[0].replace(" v", "-", 1) for line in rows
            if not line.startswith("hdr-lumex-2 v")}


def stage(src, audit):
    target = audit["rustc"].split("host: ")[1].splitlines()[0]
    lock = tomllib.loads((src / "Cargo.lock").read_text("utf-8"))
    locked = {p["name"] + "-" + p["version"]: p["checksum"]
              for p in lock["package"] if "source" in p}
    metadata = json.loads(cargo(src, "metadata", "--format-version=1"))
    # Cargo may resolve target-specific and optional dependencies that rustc
    # does not compile. Keep the filtered metadata set as well as the full
    # build/test closure so an offline source archive can resolve the exact
    # locked target graph without carrying unrelated platform crate sources.
    compile_set = closure(src, target)
    flags = ["--no-default-features", "--features", "apple-gui"] if "apple-darwin" in target else []

    def resolved(env=None):
        packages = json.loads(cargo(src, "metadata", "--format-version=1",
                                    "--filter-platform", target, "--offline", *flags, env=env))
        return {p["name"] + "-" + p["version"] for p in packages["packages"] if p["source"]}
    resolved_set = resolved()
    selected = resolved_set | compile_set
    if not selected or not selected <= locked.keys():
        raise RuntimeError(f"Inconsistent Cargo target graph: {selected - locked.keys()}")
    directory = src / "crates"
    directory.mkdir()
    records = {}
    active = []
    for package in metadata["packages"]:
        if package["source"] is None:
            continue
        name, version = package["name"], package["version"]
        key = name + "-" + version
        # Read only index entries for the exact public crates.io packages in
        # Cargo.lock. Never copy the user's Cargo configuration or credentials.
        if package["source"] != "registry+https://github.com/rust-lang/crates.io-index":
            raise ValueError(f"Unexpected source for {key}")
        folder = Path(package["manifest_path"]).parent
        registry = folder.parents[2]
        slug = folder.parent.name
        if not slug.startswith("index.crates.io-") or folder.name != key:
            raise ValueError(f"Requires a crates.io sparse registry checkout: {key}")
        rel = index_path(name)
        cache = registry / "index" / slug / ".cache" / rel
        # Cargo sparse cache format 3. Validate the envelope and fail closed
        # if the format changes. The output registry uses plain JSON lines.
        raw = cache.read_bytes()
        if not raw.startswith(bytes([3, 2, 0, 0, 0])):
            raise ValueError(f"Unrecognized Cargo index format: {key}")
        fields = raw[5:].split(b"\0")
        candidates = [entry for ver, entry in zip(fields[1::2], fields[2::2])
                      if ver == version.encode()]
        if len(candidates) != 1:
            raise ValueError(f"Missing or ambiguous index record: {key}")
        record = json.loads(candidates[0])
        if (record["name"], record["vers"], record["cksum"]) != (name, version, locked[key]):
            raise ValueError(f"Inconsistent lock file: {key}")
        records.setdefault(rel, []).append(candidates[0])
        if key in selected:
            archive = registry / "cache" / slug / (key + ".crate")
            if hashlib.sha256(archive.read_bytes()).hexdigest() != locked[key]:
                raise ValueError(f"Cargo archive checksum mismatch: {key}")
            shutil.copyfile(archive, directory / archive.name)
            active.append(package)
    if len(active) != len(selected) or sum(map(len, records.values())) != len(locked):
        raise ValueError("Incomplete registry")
    for rel, lines in records.items():
        index = directory / "index" / rel
        index.parent.mkdir(exist_ok=True, parents=True)
        index.write_bytes(b"\n".join(lines) + b"\n")
    (src / ".cargo").mkdir(exist_ok=True)
    (src / ".cargo/config.toml").write_bytes(
        b'[source.crates-io]\nreplace-with = "local"\n[source.local]\nlocal-registry = "crates"\n')
    with tempfile.TemporaryDirectory(dir=src.parent) as empty:
        env = dict(os.environ, CARGO_HOME=empty, CARGO_NET_OFFLINE="true")
        if resolved(env) != resolved_set or closure(src, target, env) != compile_set:
            raise ValueError(f"Offline dependency graph changed: metadata={len(resolved(env))}/{len(resolved_set)}, tree={len(closure(src, target, env))}/{len(compile_set)}")
    audit["rust_sources"] = {"target": target, "locked": len(locked),
                             "resolved_for_target": len(resolved_set),
                             "included": len(selected), "build_and_test": len(compile_set)}
    print("Empty-cache offline dependency check:", audit["rust_sources"], flush=True)
    return active, locked, compile_set
