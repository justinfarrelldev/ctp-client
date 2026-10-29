"""Build portable Windows ZIPs, failing closed on unresolved native imports.

Policy functions are fileless and injectable; main() orchestrates packaging I/O.
System DLLs are supplied by supported Windows, never copied from a host machine.
"""
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import sys
import zipfile

# Explicit Windows OS imports, not a blanket 'anything missing is a system DLL'.
SYSTEM_DLLS = set("""
advapi32 avicap32 avrt bcrypt bcryptprimitives cabinet cfgmgr32 comctl32 comdlg32 crypt32 cryptbase
cryptsp d2d1 d3d9 d3d11 d3d12 dcomp debughelp dbghelp dnsapi dsound dwmapi dwrite
dxgi dxguid gdi32 gdiplus glu32 hid imm32 iphlpapi kernel32 mpr msimg32
msvcrt ncrypt netapi32 normaliz ntdll ole32 oleacc oleaut32 opengl32 powrprof
pdh propsys psapi rpcrt4 secur32 setupapi shell32 shlwapi synchronization ucrtbase
urlmon user32 userenv usp10 uxtheme version winhttp wininet winmm winspool
wintrust windowscodecs wldap32 ws2_32 wtsapi32
""".split())


def parse_imports(output):
    """Extract normal/delay import names from MinGW objdump's PE dump."""
    return {name.strip().lower() for name in re.findall(r"DLL Name:\s*([^\r\n]+)", output)}


def dependency_closure(entrypoints, available, imports):
    """Resolve every non-OS import, including cycles; missing DLLs are fatal."""
    pending = list(entrypoints)
    visited = set()
    while pending:
        path = pending.pop()
        if path in visited:
            continue
        visited.add(path)
        for name in imports(path):
            name = name.lower()
            if name in available:
                pending.append(available[name])
            elif (name.removesuffix(".dll") not in SYSTEM_DLLS
                  and name != "winspool.drv"
                  and not name.startswith(("api-ms-win-", "ext-ms-win-"))):
                raise ValueError(f"Unresolved Windows dependency: {path}: {name}")
    return visited


def archive_name(relative):
    """Reject Windows drive/UNC/traversal names before constructing ZIP entries."""
    if relative.is_absolute() or any(part in ("..", "") or ":" in part or "\\" in part
                                     for part in relative.parts):
        raise ValueError(f"Unsafe archive path: {relative}")
    return f"ctp-client-windows/{relative.as_posix()}"


def imports_from_pe(path, triple):
    """Use the cross-toolchain parser, and reject a wrong-architecture PE."""
    output = subprocess.check_output([f"{triple}-objdump", "-p", str(path)], text=True)
    expected = "pei-x86-64" if triple.startswith("x86_64") else "pei-i386"
    if f"file format {expected}" not in output:
        raise ValueError(f"Not a {expected} executable/DLL: {path}")
    return parse_imports(output)


def write_zip(root, destination):
    """Stable ordering/timestamps; SHA manifest identifies actual shipped bytes."""
    with zipfile.ZipFile(destination, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
        for path in sorted(root.rglob("*")):
            if path.is_symlink():
                raise ValueError(f"Unexpected symlink in distribution: {path}")
            if path.is_file():
                info = zipfile.ZipInfo(archive_name(PurePosixPath(path.relative_to(root).as_posix())),
                                       date_time=(1980, 1, 1, 0, 0, 0))
                info.compress_type = (zipfile.ZIP_STORED if path.suffix.lower() in (".rpm", ".xz", ".gz", ".zip")
                                      else zipfile.ZIP_DEFLATED)
                info.external_attr = 0o100644 << 16
                with archive.open(info, "w") as output, path.open("rb") as source:
                    shutil.copyfileobj(source, output)


def file_sha256(path):
    """Hash without leaving descriptors open on large resource/source trees."""
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def copy_tree(source, destination):
    """Dereference Fedora symlinks so ZIP extraction requires no symlink support."""
    if source.exists():
        shutil.copytree(source, destination, dirs_exist_ok=True)


def rust_crates(directory):
    """Fail closed if a packaging retry lost Cargo's downloaded sources."""
    crates = sorted(directory.glob("*/*"))
    if not crates:
        raise ValueError("Rust dependency sources missing; run the Cargo build/fetch in this container")
    return crates


def is_notice(name):
    """Retain upstream copyright/license notices, including dual-license texts."""
    lowered = name.lower()
    return lowered == "cargo.toml" or lowered.startswith(("license", "copying", "notice", "copyright"))


def compile_schemas(directory):
    """Require real schema input and propagate native compiler errors."""
    if not list(directory.glob("*.gschema.xml")):
        raise ValueError("GTK GSettings schemas missing")
    subprocess.run(["glib-compile-schemas", "--strict", str(directory)], check=True)


def main():
    """Assemble runtime/resources, validate their PE closure, then archive sources."""
    triple, target, architecture = sys.argv[1:]
    prefix = Path(f"/usr/{triple}/sys-root/mingw")
    crates = rust_crates(Path("/opt/cargo/registry/src"))
    root = Path("/work/bundle")
    binary = root / "bin"
    binary.mkdir(parents=True)
    shutil.copy2(Path("/work/target") / target / "release/ctp-client.exe", binary)
    for directory in [prefix / "bin", Path("/opt/ffmpeg/bin")]:
        for path in sorted(directory.glob("*")):
            if path.suffix.lower() == ".dll" or path.name.startswith(("ffplay", "gspawn-", "gdk-pixbuf-query-loaders")):
                destination = binary / path.name
                if destination.exists():
                    raise ValueError(f"Duplicate runtime binary: {destination}")
                shutil.copy2(path, destination)
    for directory in ["glib-2.0/schemas", "icons", "themes", "mime", "gtk-4.0", "locale"]:
        copy_tree(prefix / "share" / directory, root / "share" / directory)
    schemas = root / "share/glib-2.0/schemas"
    # GVariant schema databases are portable between these little-endian targets;
    # generating one here avoids requiring a compiler or a writable install dir
    # on the player's machine. Never ship an empty/uncompiled schema directory.
    compile_schemas(schemas)
    for directory in ["gdk-pixbuf-2.0", "gtk-4.0", "gio"]:
        copy_tree(prefix / "lib" / directory, root / "lib" / directory)
    copy_tree(Path("/usr/share/licenses"), root / "licenses/native")
    # Static Rust standard-library/compiler-builtins code has its own notices,
    # separate from crates.io and the client's license (minimal rustup ships them).
    copy_tree(Path("/opt/rustup/toolchains/1.86.0-x86_64-unknown-linux-gnu/share/doc/rust"),
              root / "licenses/rust-standard-library")
    shutil.copy2("/opt/ffmpeg/COPYING.LGPLv2.1", root / "licenses/FFmpeg-LGPL-2.1.txt")
    for crate in crates:
        for notice in crate.iterdir():
            if is_notice(notice.name):
                destination = root / "licenses/rust" / crate.name
                destination.mkdir(parents=True, exist_ok=True)
                if notice.is_dir():
                    copy_tree(notice, destination / notice.name)
                else:
                    shutil.copy2(notice, destination / notice.name)
    for name in ["LICENSE", "FONT-LICENSES.md", "Cargo.lock"]:
        shutil.copy2(Path("/src") / name, root)
    for source, destination in [("launch.cmd", "launch.cmd"), ("RUNTIME.txt", "README.txt")]:
        shutil.copy2(Path("/opt/build") / source, root / destination)
    # Include runtime-loaded GTK modules as roots: they may not appear in the
    # executable's import table. Every shipped EXE and DLL is checked, not just
    # direct SDL/GTK links; missing optional transitive codecs are not ignored.
    pe_files = sorted(path for path in root.rglob("*") if path.suffix.lower() in (".exe", ".dll"))
    available = {}
    for path in pe_files:
        key = path.name.lower()
        if key in available:
            raise ValueError(f"Case-insensitive DLL collision: {path}")
        available[key] = path
    dependency_closure(pe_files, available, lambda path: imports_from_pe(path, triple))
    for name in ["ffplay.exe", "gdk-pixbuf-query-loaders.exe"]:
        if not (binary / name).exists():
            raise ValueError(f"Runtime helper missing: {name}")
    metadata = {
        "target": target, "rust": "1.86.0", "architecture": architecture,
        "revision": os.environ.get("CTP_BUILD_REVISION", "unknown"),
        "native_packages": Path("/opt/native-versions.txt").read_text().splitlines(),
        "sha256": {path.relative_to(root).as_posix(): file_sha256(path)
                   for path in sorted(root.rglob("*")) if path.is_file()},
    }
    (root / "build-manifest.json").write_text(json.dumps(metadata, indent=2) + "\n")
    output = Path("/out")
    output.mkdir(exist_ok=True)
    write_zip(root, output / f"ctp-client-windows-{architecture}.zip")
    # Corresponding native sources/specs/patches, Rust dependencies and client
    # source/recipe travel as a separate sidecar. Never traverse game installs.
    sources = Path("/work/sources")
    copy_tree(Path("/opt/sources"), sources / "native")
    copy_tree(Path("/opt/cargo/registry/src"), sources / "rust-crates")
    copy_tree(Path("/src/src"), sources / "client/src")
    copy_tree(Path("/opt/build"), sources / "client/build/windows")
    for name in ["Cargo.toml", "Cargo.lock", "LICENSE"]:
        shutil.copy2(Path("/src") / name, sources / "client" / name)
    shutil.copy2("/opt/native-versions.txt", sources)
    write_zip(sources, output / f"ctp-client-windows-{architecture}-sources.zip")
    for path in sorted(output.glob("*.zip")):
        digest = file_sha256(path)
        path.with_suffix(path.suffix + ".sha256").write_text(f"{digest}  {path.name}\n")
    print(f"Validated {len(pe_files)} Windows executables/DLLs; packages in {output}")


if __name__ == "__main__":
    main()
