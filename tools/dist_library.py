#!/usr/bin/env python3
"""Builds the C library of examples/clibrary with a packaged distribution, as an
object file and as a shared library, links its C host and runs it.

    python3 tools/dist_library.py <folder made by tools/dist.py>

Only the distribution and clang are used (NAWA_CLANG names another clang).
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WINDOWS = sys.platform == "win32"


def run(folder, env, *words):
    print("$", " ".join(str(word) for word in words), flush=True)
    done = subprocess.run([str(word) for word in words], cwd=folder, env=env, capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"failed ({done.returncode}):\n{done.stdout}{done.stderr}")
    return done.stdout


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    dist = Path(sys.argv[1]).resolve()
    nawa = dist / ("nawa.exe" if WINDOWS else "nawa")
    clang = os.environ.get("NAWA_CLANG", "clang")
    # Nothing from the source tree: the distribution finds its own front end and library
    env = {name: value for name, value in os.environ.items() if name not in ("NAWA_FRONT", "NAWA_LIBRARY")}
    with tempfile.TemporaryDirectory() as made:
        folder = Path(made)
        for name in ["shapes.nw", "main.c"]:
            shutil.copy2(ROOT / "examples" / "clibrary" / name, folder / name)
        run(folder, env, nawa, "setup", "runtime")

        object_file = "shapes.obj" if WINDOWS else "shapes.o"
        host = folder / ("host.exe" if WINDOWS else "host")
        run(folder, env, nawa, "build", "shapes.nw", "--emit-object", "-o", object_file,
            "--emit-header", "shapes.h")
        runtime = folder / "runtime" / ("nawart.lib" if WINDOWS else "libnawart.a")
        arguments = (folder / "runtime" / "host.args").read_text().split("\n")
        run(folder, env, clang, "main.c", object_file, runtime, *[a for a in arguments if a], "-o", host)
        wanted = run(folder, env, host)
        print(wanted)
        if "area of the square: 16.0" not in wanted:
            sys.exit("the host with the object file printed something else")

        library = "shapes.dll" if WINDOWS else "libshapes.so"
        run(folder, env, nawa, "build", "shapes.nw", "--shared", "-o", library, "--emit-header", "shapes.h")
        host.unlink()
        if WINDOWS:
            run(folder, env, clang, "main.c", "shapes.lib", "-o", host)
        else:
            run(folder, env, clang, "main.c", "-L.", "-lshapes", "-Wl,-rpath,$ORIGIN", "-o", host)
        if run(folder, env, host) != wanted:
            sys.exit("the host with the shared library printed something else")
    print("distribution libraries ok")


if __name__ == "__main__":
    main()
