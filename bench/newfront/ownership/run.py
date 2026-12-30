#!/usr/bin/env python3
# What ownership costs: compile time, and time, peak memory, GC collections and
# allocation counts of the VM, the native program and the native program with
# "--check-memory". The files are built as "nawa build" builds them; clang may
# still inline code of the program, but not the calls into the runtime.
# Use: python3 bench/newfront/ownership/run.py <nawa> [runs]     (Linux only)
import os, pathlib, statistics, subprocess, sys, tempfile, time

here = pathlib.Path(__file__).resolve().parent
nawa, runs = str(pathlib.Path(sys.argv[1]).resolve()), int(sys.argv[2]) if len(sys.argv) > 2 else 5
out = pathlib.Path(tempfile.mkdtemp())


def once(words):
    start = time.perf_counter()
    child = subprocess.Popen(words, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                             env=dict(os.environ, NAWA_GC_STATS="1"))
    _, status, usage = os.wait4(child.pid, 0)
    seconds = time.perf_counter() - start
    printed, said = child.stdout.read().decode(), child.stderr.read().decode()
    assert status == 0, said
    return seconds, usage.ru_maxrss / 1024, printed.strip(), said.strip()


def measure(label, words):
    once(words)
    results = [once(words) for _ in range(runs)]
    seconds = [r[0] for r in results]
    print(f"  {label:14} {statistics.median(seconds):6.2f} s [{min(seconds):.2f} - {max(seconds):.2f}] "
          f"{max(r[1] for r in results):6.0f} MB  -> {results[0][2]}")
    for line in results[0][3].splitlines():
        print("                 " + line)


def first_line(words):
    return subprocess.run(words, capture_output=True, text=True).stdout.split("\n")[0]


print(f"{first_line([nawa, '--version'])} | {first_line([os.environ.get('NAWA_CLANG', 'clang'), '--version'])}")
print(f"{os.uname().sysname} {os.uname().machine}, {os.cpu_count()} CPUs | "
      f"1 warm-up run not counted, then {runs}: median [lowest - highest]")

for source in sorted(here.glob("*.nw")):
    print(source.stem)
    for label, extra in [("build", []), ("build checked", ["--check-memory"])]:
        program = out / (source.stem + ("-checked" if extra else ""))
        start = time.perf_counter()
        subprocess.run([nawa, "build", str(source), "-o", str(program)] + extra, check=True)
        print(f"  {label:14} {time.perf_counter() - start:6.2f} s")
    measure("VM", [nawa, str(source)])
    measure("native", [str(out / source.stem)])
    measure("native checked", [str(out / (source.stem + "-checked"))])
