"""Check committed license evidence against Cargo.lock, Cargo metadata and source files."""
import hashlib
import json
import re
import subprocess
import tomllib
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
DOC = json.loads((HERE / "coverage.json").read_text("utf-8"))
CRATES = DOC["crates"]
NOTICE = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense|authors)([._-]|$)", re.I)


def cargo(*args):
    return subprocess.check_output(["cargo", *args, "--offline", "--locked"], cwd=ROOT, encoding="utf-8")


def check(condition, label):
    if not condition:
        raise SystemExit(f"License evidence mismatch: {label}")


def has_notice(base, package):
    return any(f.is_file() and (
        NOTICE.match(f.name) or f.relative_to(base).parts[0].lower() == "licenses"
        or f.relative_to(base).as_posix() == package["license_file"]
    ) for f in base.rglob("*"))


def verify():
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text("utf-8"))
    checksums = {p["name"] + "-" + p["version"]: p["checksum"]
                 for p in lock["package"] if "checksum" in p}
    packages = json.loads(cargo("metadata", "--format-version=1"))["packages"]
    folders, missing = {}, set()
    for package in packages:
        if not package["source"]:
            continue
        key = package["name"] + "-" + package["version"]
        base = Path(package["manifest_path"]).parent
        folders[key] = base
        if has_notice(base, package):
            continue
        missing.add(key)
        if key not in CRATES:
            continue
        item = CRATES[key]
        check(checksums[key] == item["checksum"], key + " checksum")
        check(package["license"] == item["license"], key + " declaration")
        if item["evidence"] == "cargo-vcs":
            vcs = json.loads((base / ".cargo_vcs_info.json").read_text("utf-8"))
            check(vcs["git"]["sha1"] == item["revision"], key + " git revision")
        if item["status"] == "verified":
            check(item["files"], key + " empty evidence")
        for file in item["files"] + item.get("reference_only", []):
            check(file in DOC["texts"], file)
    check(missing == set(CRATES), sorted(missing.symmetric_difference(CRATES)))
    for file, evidence in DOC["texts"].items():
        data = (HERE / file).read_bytes()
        check(hashlib.sha256(data).hexdigest() == evidence["sha256"], file)
        for source in evidence["sources"]:
            if "git_blob" in source:
                blob = b"blob %d\0" % len(data) + data
                check(hashlib.sha1(blob).hexdigest() == source["git_blob"], source["url"])
            else:
                original = (folders[source["crate"]] / source["file"]).read_bytes()
                if "lines" in source:
                    start, end = source["lines"]
                    original = b"".join(original.splitlines(keepends=True)[start-1:end])
                check(original == data, source)
    for file, font in DOC["fonts"].items():
        data = (folders[font["crate"]] / file).read_bytes()
        check(hashlib.sha256(data).hexdigest() == font["sha256"], file)
        check(font["file"] in CRATES[font["crate"]]["files"], file + " text")
    for target, triple in DOC["target_triples"].items():
        tree = cargo("tree", "--target", triple, "--edges", "normal", "--prefix", "none",
                     "--format", "{p}", "--no-dedupe")
        names = {line.replace(" v", "-", 1) for line in tree.splitlines()}
        expected = {n for n, e in CRATES.items() if target in e["targets"]}
        check(names & missing == expected, target + " dependency set")
        print(target, dict(Counter(CRATES[n]["status"] for n in expected)))
    print(len(folders), "dependencies,", len(DOC["fonts"]), "fonts,",
          dict(Counter(e["status"] for e in CRATES.values())))
    for name, entry in CRATES.items():
        if entry["status"] != "verified":
            print(name, entry["status"], ",".join(entry["targets"]) or "other")


if __name__ == "__main__":
    verify()
