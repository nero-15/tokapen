#!/usr/bin/env python3
"""Build a local-only tokapen.app on this Mac. Never submit or publish it."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import shutil
import subprocess
import tempfile

from package_notices import NOTICES

ROOT = Path(__file__).resolve().parents[1]
NUMBER = r"(?:0|[1-9][0-9]*)"
VERSION = re.compile(rf"({NUMBER}\.{NUMBER}\.{NUMBER})(?:-rc\.([1-9][0-9]*))?")
APP = "tokapen.app"


def metadata(version, commit, minimum):
    matched = VERSION.fullmatch(version)
    if not matched or not re.fullmatch(r"[a-f0-9]{40}", commit):
        raise ValueError("Invalid tokapen version or commit.")
    if not re.fullmatch(r"[0-9]+\.[0-9]+(?:\.[0-9]+)?", minimum):
        raise ValueError("Missing macOS deployment target.")
    manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    upstream = re.search(r'^\[workspace\.package\]\s*version\s*=\s*"([^"]+)"', manifest, re.M)
    if not upstream:
        raise ValueError("Missing PhotoCraft workspace version.")
    return {
        "CFBundleName": "tokapen",
        "CFBundleDisplayName": "tokapen",
        "CFBundleIdentifier": "io.github.nero15.tokapen",
        "CFBundlePackageType": "APPL",
        "CFBundleExecutable": "tokapen",
        "CFBundleIconFile": "tokapen.icns",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleDevelopmentRegion": "ja",
        "CFBundleShortVersionString": matched[1],
        "CFBundleVersion": matched[1],
        "CFBundleGetInfoString": f"tokapen {version} (local, {commit[:9]})",
        "LSMinimumSystemVersion": minimum,
        "LSApplicationCategoryType": "public.app-category.graphics-design",
        "NSHighResolutionCapable": True,
        "TokapenVersion": version,
        "TokapenCommit": commit,
        "PhotoCraftVersion": upstream[1],
    }


def checked_file(path):
    if path.resolve() != path or not path.is_file() or not path.stat().st_size:
        raise ValueError("Missing, empty or linked input: " + path.name)
    return path


def require_new(dest):
    if dest.exists() or dest.is_symlink():
        raise FileExistsError("A previous build already exists. Choose another --output directory.")


def copy_resources(root, resources):
    names = {name: name for name in (*NOTICES, "docs/manual/mac.md", "docs/manual/README.md")}
    names["assets/app-icon/mascot.svg"] = "assets/app-icon/mascot.svg"
    names["tokapen.icns"] = "assets/app-icon/photocraft.icns"
    for name, source in names.items():
        dest = resources / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        src = checked_file(root / source)
        if source.startswith("docs/manual/"):
            # Links outside the offline guide point to the public repository.
            text = src.read_text(encoding="utf-8")
            base = "https://github.com/nero-15/tokapen/blob/main/"
            text = text.replace("](../../README.md)", "](" + base + "README.md)")
            text = text.replace("](windows.md)", "](" + base + "docs/manual/windows.md)")
            text = text.replace("](../development/", "](" + base + "docs/development/")
            dest.write_text(text, encoding="utf-8")
        else:
            shutil.copyfile(src, dest)


def check_version(banner, version, commit):
    if banner != f"tokapen {version} (dev build, {commit[:9]})":
        raise ValueError("The executable does not match the expected product, version or commit.")


def check_libraries(report):
    deps = [line.strip().split(" (", 1)[0] for line in report.splitlines()[1:]]
    if not deps or any(not lib.startswith(("/usr/lib/", "/System/Library/")) or ".." in Path(lib).parts
                       for lib in deps):
        raise ValueError("Missing dependency list or a non-system dynamic library.")


def read(*args, env=None):
    return subprocess.check_output(args, cwd=ROOT, text=True, env=env).strip()


def clean_commit(repo):
    if read("git", "-C", repo, "status", "--porcelain"):
        raise ValueError("Commit changes or use a clean checkout before packaging.")
    return read("git", "-C", repo, "rev-parse", "HEAD")


def cargo_binary(lines):
    binaries = []
    for line in lines:
        event = json.loads(line)
        target = event.get("target", {})
        if (event.get("reason") == "compiler-artifact" and target.get("name") == "photocraft"
                and target.get("kind") == ["bin"] and event.get("executable")):
            binaries.append(Path(event["executable"]))
    if len(binaries) != 1:
        raise ValueError("Expected a single desktop executable from Cargo.")
    return binaries[0]


def build(target, catalog, version):
    if clean_commit(catalog) != (ROOT / "craft-i18n.rev").read_text(encoding="ascii").strip():
        raise ValueError("Prepare the pinned craft-i18n checkout first.")
    env = dict(os.environ, CARGO_TARGET_DIR=str(target), CRAFT_I18N_DIR=str(catalog),
               CRAFT_I18N_REQUIRED="1", PHOTOCRAFT_OVERRIDE_VERSION=version)
    for key in ("PHOTOCRAFT_BUILD_SHA", "PHOTOCRAFT_BUILD_DATE", "PHOTOCRAFT_BUILD_CHANNEL", "CRAFT_FONTS_DIR"):
        env.pop(key, None)
    records = read("cargo", "build", "--locked", "--profile", "test", "-p", "photocraft",
                   "--bin", "photocraft", "--message-format=json-render-diagnostics", env=env)
    return checked_file(cargo_binary(records.splitlines()))


def verify(app, info):
    binary = app / "Contents/MacOS/tokapen"
    read("/usr/bin/plutil", "-lint", app / "Contents/Info.plist")
    with (app / "Contents/Info.plist").open("rb") as source:
        if plistlib.load(source) != info:
            raise ValueError("Unexpected application metadata.")
    read("/usr/bin/codesign", "--verify", "--strict", app)
    check_libraries(read("/usr/bin/otool", "-L", binary))
    with tempfile.TemporaryDirectory() as profile:
        env = dict(os.environ, TOKAPEN_CONFIG_DIR=str(Path(profile).resolve()), PHOTOCRAFT_NO_PRINT="1")
        check_version(read(binary, "--version", env=env), info["TokapenVersion"], info["TokapenCommit"])


def assemble(stage, source, version, commit):
    app = stage / APP
    binary = app / "Contents/MacOS/tokapen"
    binary.parent.mkdir(parents=True)
    shutil.copyfile(source, binary)
    binary.chmod(0o755)
    read("/usr/bin/xcrun", "strip", "-S", "-x", binary)
    arch = read("/usr/bin/lipo", "-archs", binary)
    if arch != platform.machine() or arch not in ("x86_64", "arm64"):
        raise ValueError("Expected a native build for the current Mac.")
    load_commands = read("/usr/bin/xcrun", "vtool", "-show-build", binary)
    minimum = re.search(r"platform\s+MACOS\s+minos\s+([0-9.]+)", load_commands)
    if not minimum:
        raise ValueError("Expected a macOS executable with a deployment target.")
    info = metadata(version, commit, minimum[1])
    from collect_licenses import generate
    resources = app / "Contents/Resources"
    copy_resources(ROOT, resources)
    triple = "aarch64-apple-darwin" if arch == "arm64" else "x86_64-apple-darwin"
    notices, missing = generate(triple)
    if missing:
        print(f"Local use only. {len(missing)} dependency notices require review before distribution.")
    (resources / "THIRD-PARTY.txt").write_text(notices, encoding="utf-8")
    (app / "Contents/Info.plist").write_bytes(plistlib.dumps(info))
    read("/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", app)
    verify(app, info)
    archive = stage / f"tokapen-{version}-macos-{arch}-local.zip"
    read("/usr/bin/ditto", "-c", "-k", "--keepParent", "--norsrc", app, archive)
    with tempfile.TemporaryDirectory(dir=stage) as unpacked:
        read("/usr/bin/ditto", "-x", "-k", archive, unpacked)
        verify(Path(unpacked) / APP, info)
    digest = hashlib.sha256()
    with archive.open("rb") as source_file:
        for block in iter(lambda: source_file.read(1024 * 1024), b""):
            digest.update(block)
    archive.with_suffix(".zip.sha256").write_text(f"{digest.hexdigest()}  {archive.name}\n", encoding="ascii")


def package(output):
    if platform.system() != "Darwin":
        raise ValueError("Run this local build on macOS.")
    target = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target").resolve()
    catalog = Path(os.environ.get("CRAFT_I18N_DIR") or target / "tokapen-build/i18n").resolve()
    version = checked_file(ROOT / "TOKAPEN_VERSION").read_text(encoding="ascii").rstrip("\n")
    if not VERSION.fullmatch(version):
        raise ValueError("Invalid TOKAPEN_VERSION.")
    commit = clean_commit(ROOT)
    dest = output or target / "tokapen-macos" / f"{version}-local-{commit[:9]}"
    require_new(dest)
    if ROOT in dest.resolve().parents:
        rel = dest.resolve().relative_to(ROOT)
        if subprocess.run(["git", "check-ignore", "--quiet", "--", str(rel) + "/"], cwd=ROOT).returncode:
            raise ValueError("Choose an ignored output, for example --output target/tokapen-macos/retry.")
    source = build(target, catalog, version)
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
        stage = Path(temp) / "verified"
        assemble(stage, source, version, commit)
        if clean_commit(ROOT) != commit:
            raise ValueError("Checkout changed during the build.")
        require_new(dest)
        stage.rename(dest)
    print("Local ad hoc build only (not notarized):", dest / APP)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="New directory, e.g. target/tokapen-macos/retry")
    args = parser.parse_args()
    try:
        package(args.output)
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
