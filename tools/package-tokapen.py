#!/usr/bin/env python3
"""Stage a local, unsigned Windows x64 GUI archive using an explicit allowlist."""
import argparse
import hashlib
import re
from pathlib import Path
import shutil
import struct
import tempfile
import zipfile

from package_notices import NOTICES


ROOT = Path(__file__).resolve().parents[1]
WINDOWS_EXE = "tokapen.exe"


def check_binary(path, dll):
    with path.open("rb") as binary:
        if binary.read(2) != b"MZ":
            raise ValueError("Missing Windows header.")
        binary.seek(60)
        binary.seek(struct.unpack("<I", binary.read(4))[0])
        signature, machine, flags, magic = struct.unpack("<4sH16xHH", binary.read(26))
        if (signature, machine, magic) != (b"PE\0\0", 0x8664, 0x20B) or not flags & 2 or bool(flags & 0x2000) != dll:
            raise ValueError("Expected a Windows x64 executable or matching DLL.")


def inputs(exe, dll_dir):
    files = {name: ROOT / name for name in NOTICES}
    files[WINDOWS_EXE] = exe
    files["はじめに.txt"] = ROOT / "docs/manual/README.md"
    files["おとなのかたへ.txt"] = ROOT / "docs/manual/windows.md"
    if dll_dir:
        for name in ("libc++.dll", "libunwind.dll", "libwinpthread-1.dll"):
            files[name] = dll_dir / name
        files["licenses/llvm/LICENSE.TXT"] = dll_dir.parent.parent / "LICENSE.TXT"
        for name in ("COPYING.MinGW-w64-runtime.txt", "COPYING.winpthreads.txt"):
            files["licenses/llvm/" + name] = dll_dir.parent / "share/mingw32" / name
    for name, path in files.items():
        if path.is_symlink() or not path.is_file() or not path.stat().st_size:
            raise ValueError("Missing or invalid input for " + name)
        if name.endswith((".exe", ".dll")):
            check_binary(path, name.endswith(".dll"))
    return files


def check_candidate_image(data, version):
    """Check the LLVM-MinGW GUI layout after check_binary has identified an x64 PE32+."""
    pe, = struct.unpack_from("<I", data, 60)
    sections, optional_size = struct.unpack_from("<H12xH", data, pe + 6)
    optional = pe + 24
    table = optional + optional_size
    headers_end = table + 40 * sections
    if not 1 <= sections <= 96 or optional_size < 112 or headers_end > len(data):
        raise ValueError("Missing or truncated PE section table.")
    entry, = struct.unpack_from("<I", data, optional + 16)
    subsystem, stack = struct.unpack_from("<H2xQ", data, optional + 68)
    if subsystem != 2 or stack < 8 * 1024 * 1024:
        raise ValueError("Expected a Windows GUI application with at least 8 MiB of stack.")

    executable_entry = False
    resources = b""
    for offset in range(table, headers_end, 40):
        name, rva, size, start, flags = struct.unpack_from("<8s4xIII12xI", data, offset)
        if not size:
            continue
        if start < headers_end or start + size > len(data):
            raise ValueError("Invalid PE section bounds.")
        if flags & 0x20000000 and rva <= entry < rva + size:
            executable_entry = True
        if name.rstrip(b"\0") == b".rsrc":
            resources = data[start:start + size]
    if not executable_entry:
        raise ValueError("Missing executable section at the entry point.")

    # winresource aligns each string value to a DWORD after the UTF-16 key.
    fields = {"FileVersion": version, "ProductVersion": version,
              "OriginalFilename": WINDOWS_EXE, "ProductName": "tokapen"}
    for key, expected in fields.items():
        field = (key + "\0").encode("utf-16le")
        padding = -(6 + len(field)) % 4  # three WORDs precede the key
        if field + bytes(padding) + (expected + "\0").encode("utf-16le") not in resources:
            raise ValueError(f"Windows {key} does not match the candidate.")
    # Rust string literals can abut unrelated strings, so require numeric boundaries, not NULs.
    matches = re.finditer(re.escape(version.encode("ascii")) + rb"(?![0-9.])", data)
    if not any(data[m.start() - 1] not in b"0123456789." for m in matches):
        raise ValueError("Application version does not match the candidate.")


def candidate_notes(exe, output, dll_dir):
    """The public portable build is the native x64 LLVM-MinGW flavor only."""
    from collect_licenses import generate

    version = (ROOT / "TOKAPEN_VERSION").read_text(encoding="ascii").strip()
    if not re.fullmatch(r"[0-9]+(?:[.][0-9]+){2}-rc[.][1-9][0-9]*", version):
        raise ValueError("Expected a numbered release candidate.")
    if not dll_dir or output.name != f"tokapen-{version}-windows-x64.zip":
        raise ValueError("Expected the candidate filename and the LLVM-MinGW runtime.")
    data = exe.read_bytes()
    check_candidate_image(data, version)
    if any(prefix in data for path in ("/Users/", "/private/var/folders/", "C:\\Users\\")
           for prefix in (path.encode("utf-8"), path.encode("utf-16le"))):
        raise ValueError("Found a local build path. Check the path mappings.")
    notices, missing = generate("x86_64-pc-windows-gnullvm")
    if missing:
        raise ValueError("Incomplete dependency notices.")
    return notices


def package(exe, output, dll_dir, candidate=False):
    if output.suffix.lower() != ".zip" or any(c in output.name for c in "\r\n"):
        raise ValueError("Specify a ZIP filename.")
    files = inputs(exe, dll_dir)
    notices = candidate_notes(exe, output, dll_dir) if candidate else None
    digest_file = output.with_suffix(output.suffix + ".sha256")
    if output.is_symlink() or digest_file.is_symlink():
        raise ValueError("Refusing symlink outputs.")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as work:
        staged = Path(work) / "archive.zip"
        with zipfile.ZipFile(staged, "w") as archive:
            archive.writestr(zipfile.ZipInfo("tokapen/portable.txt"), "tokapen portable mode\r\n")
            if notices:
                archive.writestr(zipfile.ZipInfo("tokapen/THIRD-PARTY.txt"), notices, zipfile.ZIP_DEFLATED)
            for name, path in files.items():
                entry = zipfile.ZipInfo("tokapen/" + name)
                entry.compress_type = zipfile.ZIP_DEFLATED
                if name in ("はじめに.txt", "おとなのかたへ.txt"):
                    text = path.read_text(encoding="utf-8")
                    if name == "はじめに.txt":
                        text = re.sub(r'^<img [^>]+>$', "", text, flags=re.M)
                        text = re.sub(r'^\*\*保護者の方へ.*$', "保護者の方へ　同じフォルダーの「おとなのかたへ.txt」をお読みください。", text, flags=re.M)
                    archive.writestr(entry, text.replace("\n", "\r\n").encode("utf-8-sig"))
                    continue
                with path.open("rb") as source, archive.open(entry, "w", force_zip64=path.stat().st_size >= 2**31) as dest:
                    shutil.copyfileobj(source, dest, 1024 * 1024)
        sha = hashlib.sha256()
        with staged.open("rb") as source:
            for block in iter(lambda: source.read(1024 * 1024), b""):
                sha.update(block)
        checksum = Path(work) / "digest"
        checksum.write_text(sha.hexdigest() + "  " + output.name + "\n", encoding="utf-8")
        staged.replace(output)
        checksum.replace(digest_file)
    print("SHA256", sha.hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--dll-dir", type=Path, help="LLVM-MinGW x86_64-w64-mingw32/bin")
    parser.add_argument("--candidate", action="store_true", help="Check the RC identity and collect locked dependency notices")
    args = parser.parse_args()
    try:
        package(args.exe, args.output, args.dll_dir, args.candidate)
    except (OSError, struct.error, ValueError, zipfile.LargeZipFile) as err:
        parser.error(str(err) if isinstance(err, ValueError) else "Cannot read a complete input or write the package.")
