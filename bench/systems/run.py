#!/usr/bin/env python3
"""FFI Phase 1 measurements (Linux). Usage, from the root of the project:
   python3 bench/systems/run.py <nawa> <front> [<old nawa> <old front> <old library>]
Each time is the median of 9 runs, with the lowest and highest."""
import os, statistics, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
OUT = tempfile.mkdtemp()


def env(front, library):
    return dict(os.environ, NAWA_FRONT=os.path.abspath(front), NAWA_LIBRARY=os.path.abspath(library))


def build(nawa, around, source, name, link=None, checked=False):
    words = [nawa, "build", source, "-o", os.path.join(OUT, name)]
    if link:
        words += ["--link", link]
    if checked:
        words.append("--check-memory")
    subprocess.run(words, env=around, check=True)
    return os.path.join(OUT, name)


def measure(program, *arguments, runs=9):
    times, peaks = [], []
    for _ in range(runs):
        started = time.perf_counter()
        child = subprocess.Popen([program, *arguments], stdout=subprocess.PIPE)
        said = child.stdout.read().decode().strip()
        _, status, usage = os.wait4(child.pid, 0)
        times.append(time.perf_counter() - started)
        peaks.append(usage.ru_maxrss)
        assert status == 0, (program, arguments, status)
    return "%.3f s (%.3f-%.3f), peak %d KB: %s" % (
        statistics.median(times), min(times), max(times), statistics.median(peaks), said)


def main():
    nawa = sys.argv[1]
    now = env(sys.argv[2], os.path.join(ROOT, "lib", "Nawa"))
    loops = os.path.join(OUT, "loops.o")
    subprocess.run(["clang", "-O2", "-c", os.path.join(HERE, "loops.c"), "-o", loops], check=True)
    for checked in (False, True):
        print("== checked" if checked else "== ordinary")
        tag = "-checked" if checked else ""
        made = {name: build(nawa, now, os.path.join(HERE, name + ".nw"), name + tag,
                            loops if name in ("foreign", "call", "lend") else None, checked)
                for name in ("text", "foreign", "call", "lend", "buffer")}
        runs = 3 if checked else 9
        for size, rounds in (("100", "200000"), ("1000000", "200")):
            print("text", size, "bytes x", rounds, measure(made["text"], size, rounds, runs=runs))
        for how in ("slice", "pointer"):
            if checked and how == "pointer":
                continue   # A pointer into C's memory is refused when checking
            print("foreign", how, measure(made["foreign"], how, runs=runs))
        print("call", measure(made["call"], runs=runs))
        for how in ("lend", "raw"):
            print(how, measure(made[how] if how in made else made["lend"], how, runs=runs))
        print("buffer", measure(made["buffer"], runs=runs))
    print("== programs without FFI")
    sources = [os.path.join(ROOT, "bench", n + ".nw") for n in ("fib", "loop", "primes", "float")]
    sources.append(os.path.join(HERE, "buffer.nw"))
    versions = [("now", nawa, now)]
    if len(sys.argv) > 5:
        versions.insert(0, ("before", sys.argv[3], env(sys.argv[4], sys.argv[5])))
    for source in sources:
        base = os.path.basename(source)[:-3]
        for label, compiler, around in versions:
            program = build(compiler, around, source, base + "-" + label)
            print(base, label, os.path.getsize(program), "bytes,", measure(program))


main()
