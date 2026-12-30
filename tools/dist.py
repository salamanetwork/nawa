#!/usr/bin/env python3
"""Puts together what a machine needs to run Nawa programs through the front end
written in Nawa (experimental). Neither Rust nor LLVM is needed there.

    python3 tools/dist.py <folder>

The folder gets "nawa" (the VM, and the legacy front end in Rust),
"nawa-front" (the front end written in Nawa, built to native code, which "nawa"
uses) and "lib/Nawa". Making it needs cargo and clang; NAWA_CLANG names another clang.
"""
import json
import os
import shutil
import subprocess
import sys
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
"""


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
    print(f"ready: {out}")


if __name__ == "__main__":
    main()
