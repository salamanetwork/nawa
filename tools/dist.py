#!/usr/bin/env python3
"""Puts together what a machine needs to run Nawa programs through the front end
written in Nawa (experimental). Neither Rust nor LLVM is needed there.

    python3 tools/dist.py <folder>

The folder gets "nawa" (the VM, and the legacy front end in Rust),
"nawa-front" (the front end written in Nawa, built to native code, which "nawa"
uses) and "lib/Nawa". Making it needs cargo and clang; NAWA_CLANG names another clang.
"BUILD-INFO.txt" says which source and tools made it, and "SHA256SUMS" holds
the hash of every other file.
"""
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXE = ".exe" if sys.platform == "win32" else ""

README = """Nawa

    nawa program.nw [arguments]
    nawa test program.nw
    nawa                                         the REPL
    nawa build program.nw                        needs clang
    nawa --legacy-front program.nw               the old front end, in Rust

Keep "nawa", "nawa-front" and "lib" together in one folder. Rust and LLVM are
not needed to run programs. "nawa build" still needs clang.

Licenses: LICENSE-MIT and LICENSE-APACHE are NAWA's. THIRD-PARTY-NOTICES.txt
covers what is linked into these programs and into the programs you build; you
may ship that file with your own program.

This is an experimental build, not a stable release. BUILD-INFO.txt says which
source made it; SHA256SUMS checks the files ("sha256sum -c SHA256SUMS").

To try experimental modules:

    nawa --module-path <folder> program.nw       adds <folder>/Nawa/*.nw
"""


def said(command):
    """The first line a program prints, or "unknown" """
    try:
        ran = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, check=True)
    except (OSError, subprocess.CalledProcessError):
        return "unknown"
    return ran.stdout.strip().split("\n")[0]


def defined(path, name):
    """The number a line of Rust gives the constant "name" """
    found = re.search(rf"const {name}\b[^=]*=\s*\"?(\d+)", (ROOT / path).read_text(encoding="utf-8"))
    return found.group(1) if found else "unknown"


def runtime_abi(nawa):
    """The identity of the runtime that built programs of this compiler link"""
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([str(nawa), "setup", folder], check=True, capture_output=True)
        return (Path(folder) / "runtime.abi").read_text(encoding="utf-8").strip()


def build_info(out):
    changed = said(["git", "status", "--porcelain", "--untracked-files=no"])
    rows = [
        ("commit", said(["git", "rev-parse", "HEAD"])),
        ("source", "as committed" if changed == "" else "with local changes"),
        ("version", said([str(out / f"nawa{EXE}"), "--version"])),
        ("system", f"{platform.system()} {platform.machine()}"),
        ("rustc", said(["rustc", "--version"])),
        ("clang used", said([os.environ.get("NAWA_CLANG", "clang"), "--version"])),
        ("runtime ABI", runtime_abi(out / f"nawa{EXE}")),
        ("NIR module version", defined("src/module.rs", "VERSION")),
    ]
    (out / "BUILD-INFO.txt").write_text("".join(f"{k}: {v}\n" for k, v in rows), encoding="utf-8", newline="\n")
    files = sorted(p for p in out.rglob("*") if p.is_file() and p.name != "SHA256SUMS")
    sums = "".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.relative_to(out).as_posix()}\n" for p in files)
    (out / "SHA256SUMS").write_text(sums, encoding="utf-8", newline="\n")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = Path(sys.argv[1]).resolve()
    env = dict(os.environ)
    if sys.platform == "win32":
        # The C runtime inside the program: no Visual C++ package to install
        env["RUSTFLAGS"] = (env.get("RUSTFLAGS", "") + " -C target-feature=+crt-static").strip()
    subprocess.run(["cargo", "build", "--release"], cwd=ROOT, check=True, env=env)
    metadata = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"],
                              cwd=ROOT, check=True, capture_output=True, text=True).stdout
    nawa = Path(json.loads(metadata)["target_directory"]) / "release" / f"nawa{EXE}"
    out.mkdir(parents=True, exist_ok=True)
    shutil.copy2(nawa, out / nawa.name)
    subprocess.run([str(nawa), "--legacy-front", "build", "selfhost/module.nw", "-o", str(out / f"nawa-front{EXE}")],
                   cwd=ROOT, check=True)
    shutil.copytree(ROOT / "lib" / "Nawa", out / "lib" / "Nawa", dirs_exist_ok=True)
    for name in ["LICENSE-MIT", "LICENSE-APACHE"]:
        shutil.copy2(ROOT / name, out / name)
    # What is linked into the programs, and its licenses: made from this build
    subprocess.run([sys.executable, str(ROOT / "tools" / "notices.py"), str(out / "THIRD-PARTY-NOTICES.txt")],
                   cwd=ROOT, check=True, env=env)
    # The toolchain's own page, the source of the Rust notices
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], cwd=ROOT, check=True, capture_output=True,
                             text=True).stdout.strip()
    shutil.copy2(Path(sysroot) / "share" / "doc" / "rust" / "COPYRIGHT-library.html",
                 out / "rust-COPYRIGHT-library.html")
    (out / "README.txt").write_text(README, encoding="utf-8")
    build_info(out)
    print(f"ready: {out}")


if __name__ == "__main__":
    main()
