#!/usr/bin/env python3
# Builds the array benchmarks and prints time, peak memory and GC collections.
# Use: python3 bench/newfront/arrays/run.py <nawa> [runs]     (Linux only)
import os, pathlib, statistics, subprocess, sys, tempfile, time

here = pathlib.Path(__file__).resolve().parent
nawa, runs = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 5
out = pathlib.Path(tempfile.mkdtemp())


def once(program):
    start = time.perf_counter()
    child = subprocess.Popen([program], stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                             env=dict(os.environ, NAWA_GC_STATS="1"))
    _, status, usage = os.wait4(child.pid, 0)
    seconds = time.perf_counter() - start
    printed, said = child.stdout.read().decode(), child.stderr.read().decode()
    assert status == 0, said
    return seconds, usage.ru_maxrss / 1024, printed.strip(), said.strip()


for source in sorted(here.glob("*.nw")):
    program = out / source.stem
    subprocess.run([nawa, "build", str(source), "-o", str(program)], check=True)
    results = [once(str(program)) for _ in range(runs)]
    print(f"{source.stem:10} {statistics.median(r[0] for r in results):6.2f} s "
          f"{max(r[1] for r in results):7.0f} MB  -> {results[0][2]}")
    for line in results[0][3].splitlines():
        print("           " + line)
