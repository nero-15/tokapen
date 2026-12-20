#!/usr/bin/env python3
"""Offline inventory of the selected desktop Cargo graph and its license texts."""
import argparse
from functools import lru_cache
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile

ROOT = Path(__file__).resolve().parents[1]
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"

# Never include a whole checkout or README. Also cover the license texts shipped
# alongside fonts, icons and color profiles in specific selected packages.
NAMES = re.compile(
    r"(?:LICEN[SC]E(?:[-._](?:MIT0?|Apache(?:-2\.0(?:_WITH_LLVM-exception)?)?|A2(?:LLVM)?|0?BSD(?:-3-Clause)?|"
    r"BoringSSL|BOOST|CC0|chromium|NOTICE-[0-9]+|GPLv2|IJG|ISC|LIBM-MIT|THIRD-PARTY|UNICODE|WHATWG|ZLIB|other-bits))?|"
    r"NOTICE|COPYRIGHT|COPYING|UNLICENSE|THIRDPARTYNOTICES|THIRD_PARTY)(?:\.txt|\.md)?", re.I)
LICENSE_DIR = {"LICENSES/CC0-1.0.txt", "LICENSES/MIT.txt", "LICENSES/Apache-2.0.txt"}
EXTRA = {
    "hayro-cmap": {"assets/LICENSE.txt"},
    "hayro-jpeg2000": {"assets/LICENSE.txt"},
    "libmimalloc-sys": {"c_src/mimalloc/v3/LICENSE"},
    "ring": {"third_party/fiat/LICENSE", "src/polyfill/once_cell/LICENSE-APACHE",
             "src/polyfill/once_cell/LICENSE-MIT"},
    "tracing-core": {"src/spin/LICENSE"},
    "muda": {"LICENSE.spdx"},
    "epaint_default_fonts": {"fonts/Hack-Regular.txt", "fonts/emoji-icon-font-mit-license.txt",
                             "fonts/OFL.txt", "fonts/UFL.txt"},
    "craft-ui-contract": {"fonts/inter/OFL.txt", "icons/tabler/LICENSE", "icons/carbon/LICENSE",
                          "icons/phosphor/LICENSE", "icons/lucide/LICENSE"},
    "craft-text": {"assets/spell/LICENSE-SCOWL.txt"},
    "hayro-interpret": {"assets/CGATS_LICENSE.txt", "assets/LICENSE_FOXIT"},
}
PRIVATE = re.compile(
    r"[\x00-\x08\x0b-\x1f]|/(?:Users|home|private/var/folders)/|[a-z]:[\\/]Users[\\/]|"
    r"/private/tmp/|/Volumes/|(?:sk-|xox[baprs]-)[A-Za-z0-9_-]{20,}|"
    r"-----BEGIN [^\n]*PRIVATE KEY-----|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_|"
    r"(?:token|password|secret|api[_-]?key)\s*[:=]|https?://[^/\s]+@", re.I)


def decode(raw):
    text = raw.decode("utf-8-sig").replace("\r\n", "\n").replace("\r", "\n")
    if not text.strip() or PRIVATE.search(text):
        raise ValueError("Unsafe or empty notice")
    return text.rstrip()


def run(*args, cwd=ROOT):
    # Keep the package manager's diagnostics, full paths and source URLs private.
    return subprocess.check_output(args, cwd=cwd, stderr=subprocess.PIPE,
                                   env=dict(os.environ, GIT_NO_LAZY_FETCH="1", GIT_TERMINAL_PROMPT="0"))


def select(tree, packets):
    wanted = {}
    for row in tree.splitlines():
        header, _, label = row.rpartition("|")
        match = re.fullmatch(r"([A-Za-z0-9_-]+) v([0-9][A-Za-z0-9.+-]*)(?: .*)?", header)
        if not match:
            raise ValueError("Unexpected Cargo tree row")
        wanted[match.groups()] = label.removesuffix(" (*)")
    result = {}
    for p in packets:
        key = p["name"], p["version"]
        if key not in wanted:
            continue
        license_id = p["license"] or ""
        if key in result or license_id != wanted[key] or not re.fullmatch(r"[A-Za-z0-9.+() /-]*", license_id):
            raise ValueError("Ambiguous Cargo source or license")
        result[key] = p
    if not result or result.keys() != wanted.keys():
        raise ValueError("Incomplete Cargo metadata")
    return [result[key] for key in sorted(result)]


def locked_hashes(root):
    # Read only the four consecutive scalar fields emitted by Cargo for registry
    # packages. Python 3.9 has no tomllib. Changed formats fail the digest check.
    lock = (root / "Cargo.lock").read_text(encoding="utf-8")
    pattern = (r'\[\[package\]\]\nname = "([^"\n]+)"\nversion = "([^"\n]+)"\nsource = "'
               + re.escape(REGISTRY) + r'"\nchecksum = "([a-f0-9]{64})"')
    return {name + "-" + version: digest for name, version, digest in re.findall(pattern, lock)}


def registry_files(home, directory, package, hashes, extras):
    index, name = directory.relative_to(home / "registry/src").parts
    if name != package:
        raise ValueError("Mismatched registry manifest")
    # Use the locked original of the registry/src package. A file dropped into
    # the unpacked directory (even one named LICENSE) must not get published.
    archive = home / "registry/cache" / index / (package + ".crate")
    if archive.resolve() != archive:
        raise ValueError("Linked registry archive")
    raw = archive.read_bytes()
    if hashlib.sha256(raw).hexdigest() != hashes.get(package):
        raise ValueError("Mismatched registry archive")
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as bundle:
        for info in bundle:
            prefix, _, name = info.name.partition("/")
            if prefix != package or not (NAMES.fullmatch(name) or name in LICENSE_DIR or name in extras):
                continue
            if not info.isfile() or info.size > 2_000_000:
                raise ValueError("Invalid license entry")
            yield name, decode(bundle.extractfile(info).read())


@lru_cache(maxsize=32)
def checkout_files(checkout, revision):
    if run("git", "rev-parse", "HEAD", cwd=checkout).decode().strip() != revision:
        raise ValueError("Unexpected git checkout")
    listing = run("git", "--no-replace-objects", "ls-tree", "-rz", revision, cwd=checkout)
    return {path.decode(): desc.split()[2].decode()
            for entry in listing.split(b"\0") if entry
            for desc, path in [entry.split(b"\t", 1)] if desc.startswith(b"100")}


@lru_cache(maxsize=256)
def git_text(checkout, blob):
    return decode(run("git", "--no-replace-objects", "cat-file", "blob", blob, cwd=checkout))


def git_files(home, directory, name, revision):
    prefix = home / "git/checkouts"
    repo, short, *rest = directory.relative_to(prefix).parts
    if not re.fullmatch("[a-f0-9]{40}", revision) or not revision.startswith(short):
        raise ValueError("Invalid git revision")
    checkout = prefix / repo / short
    files = checkout_files(checkout, revision)
    base = "/".join(rest) + "/" if rest else ""
    if base + "Cargo.toml" not in files:
        raise ValueError("Untracked git package")
    for path in sorted(files):
        relative = path.removeprefix(base)
        if NAMES.fullmatch(path) or (path.startswith(base) and
                                     (NAMES.fullmatch(relative) or relative in EXTRA.get(name, ()))):
            yield relative, git_text(checkout, files[path])


def local_files(directory, *, workspace=False):
    for path in sorted(directory.iterdir()):
        if workspace and path.name not in {"LICENSE-APACHE", "LICENSE-MIT", "NOTICE"}:
            continue
        if NAMES.fullmatch(path.name):
            if path.resolve() != path or not path.is_file() or path.stat().st_size > 2_000_000:
                raise ValueError("Invalid local license file")
            yield path.name, decode(path.read_bytes())


def primary(name):
    """A notice or supplementary font license alone is not the crate's license."""
    if name in LICENSE_DIR:
        return True
    return bool(NAMES.fullmatch(name)) and not name.upper().startswith(
        ("NOTICE", "COPYRIGHT", "THIRD", "LICENSE-NOTICE-", "LICENSE.CHROMIUM"))


def render(target, packages, home, root, hashes):
    texts, missing = {}, []
    lines = ["tokapen | Rust dependency notices", "Target: " + target, "Packages: " + str(len(packages)),
             "Cargo normal edges only. Bracketed numbers refer to the license texts below.", ""]
    for p in packages:
        name, source = p["name"], p["source"]
        package = name + "-" + p["version"]
        directory = Path(p["manifest_path"]).parent
        if directory.resolve() != directory:
            raise ValueError("Unexpected package path")
        if source == REGISTRY:
            origin = "crates.io"
            documents = list(registry_files(home, directory, package, hashes, EXTRA.get(name, ())))
        elif source and source.startswith("git+"):
            revision = source.rsplit("#", 1)[-1]
            origin = "git " + revision
            documents = list(git_files(home, directory, name, revision))
        elif source is None and directory.is_relative_to(root):
            origin = "workspace"
            documents = list(local_files(root, workspace=True))
        else:
            raise ValueError("Unsupported dependency source")
        supplement = root / "licenses/rust" / package
        if source == REGISTRY and supplement.is_dir():
            documents.extend(local_files(supplement))
        lines.append(f"{package} ({origin}) | {p['license'] or 'undeclared'}")
        for filename, text in sorted(set(documents)):
            index = texts.setdefault(text, len(texts) + 1)
            lines.append(f"  [{index}] {filename}")
        if not any(primary(filename) for filename, _ in documents):
            missing.append(package)
            lines.append("  MISSING: no local license text. Review before distribution.")
    lines.extend(["", "Missing license texts: " + str(len(missing)), "", "License texts"])
    for text, index in texts.items():
        lines.extend(["", f"[{index}]", text])
    return "\n".join(lines) + "\n", missing


def generate(target):
    home = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo").resolve()
    common = ("--offline", "--locked", "--quiet")
    tree = run("cargo", "tree", *common, "--target", target, "-p", "photocraft", "--edges", "normal",
               "--prefix", "none", "--format", "{p}|{l}").decode()
    metadata = json.loads(run("cargo", "metadata", *common, "--format-version", "1", "--filter-platform", target))
    return render(target, select(tree, metadata["packages"]), home, ROOT, locked_hashes(ROOT))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--strict", action="store_true", help="Fail without writing if any text is missing")
    args = parser.parse_args(argv)
    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_-]*", args.target):
        parser.error("Expected a target triple.")
    try:
        text, missing = generate(args.target)
        for package in missing:
            print("Missing license text:", package, file=sys.stderr)
        if args.strict and missing:
            return 1
        with args.output.open("x", encoding="utf-8", newline="\n") as file:
            file.write(text)
    except FileExistsError:
        parser.error("Output already exists. Use a new filename.")
    except (OSError, subprocess.CalledProcessError, ValueError, tarfile.TarError):
        parser.error("Could not verify the selected locked Cargo sources or notices. Check the offline cache.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
