# Times the compiler in Rust and the one written in Nawa on the same work, from a
# .nw file to LLVM IR, and the time each way of running a program takes to start.
#
#   python tools/bench.py <path of nawa>
#
# For each: the median and the best of several runs, and the most memory used.
# Run from the root of the repository. It only needs Python and clang.
import os
import platform
import statistics
import subprocess
import sys
import tempfile
import time

RUNS = 7
nawa = os.path.abspath(sys.argv[1])
root = os.getcwd()
work = tempfile.mkdtemp(prefix="nawa-bench-")
EXE = ".exe" if os.name == "nt" else ""


def peak_memory(process):
    """The most memory the ended process held, in MB"""
    if os.name == "nt":
        import ctypes
        from ctypes import wintypes

        class Counters(ctypes.Structure):
            _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
                (name, ctypes.c_size_t)
                for name in ("peak", "now", "a", "b", "c", "d", "e", "f")
            ]

        counters = Counters()
        counters.cb = ctypes.sizeof(counters)
        ask = ctypes.windll.psapi.GetProcessMemoryInfo
        ask.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD]
        ask(int(process._handle), ctypes.byref(counters), counters.cb)
        process.wait()
        return counters.peak // (1 << 20)
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    return usage.ru_maxrss // 1024


def measure(command, runs=RUNS, good=(0,)):
    times, memory = [], 0
    for _ in range(runs):
        started = time.perf_counter()
        process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        if os.name == "nt":
            process.wait()
        used = peak_memory(process)
        times.append(time.perf_counter() - started)
        memory = max(memory, used)
        if process.returncode not in good:
            sys.exit(f"failed ({process.returncode}): {command}")
    return statistics.median(times), min(times), memory


def write(name, text):
    path = os.path.join(work, name)
    with open(path, "w", encoding="utf-8") as file:
        file.write(text)
    return path


# Many copies of generic functions, the work that "all_features" is slow at
def generics(copies):
    text = "import Nawa.IO;\nfunction id of T(x as T) as T return x; end\n"
    text += "".join(f"record R{i}(v as Int);\n" for i in range(copies))
    for i in range(120):
        text += f"function f{i}(x as Int) as Int\n    var y = x + {i};\n    return y;\nend\n"
    text += "function main() as Void\n"
    text += "".join(f"    echo! id(new R{i}({i})).v;\n" for i in range(copies))
    return text + "end\n"


# The rows that say nothing about a front end are of the one in Rust, which is
# only used when asked for
os.environ["NAWA_LEGACY_FRONT"] = "1"
hello = write("hello.nw", "import Nawa.IO;\nfunction main() as Void\n    echo! \"hi\";\nend\n")
programs = [
    ("hello", hello, RUNS),
    ("netaudit", os.path.join(root, "examples/netaudit/netaudit.nw"), RUNS),
    ("all_features", os.path.join(root, "tests/all_features/main.nw"), RUNS),
    ("generics-200", write("generics.nw", generics(200)), RUNS),
    ("compiler", os.path.join(root, "selfhost/build.nw"), 5),
]
front = os.path.join(work, "front" + EXE)
subprocess.run([nawa, "build", os.path.join(root, "selfhost/build.nw"), "-o", front], check=True)
native = os.path.join(work, "hello" + EXE)
subprocess.run([nawa, "build", hello, "-o", native], check=True)

rows = ["| what | median s | best s | peak MB |", "|---|---|---|---|"]


def row(what, command, runs=RUNS, good=(0,)):
    median, best, memory = measure(command, runs, good)
    rows.append(f"| {what} | {median:.3f} | {best:.3f} | {memory} |")


library = os.path.join(root, "lib/Nawa")
for name, path, runs in programs:
    out = os.path.join(work, "out.ll")
    row(f"to IR, Rust: {name}", [nawa, "build", path, "-o", out, "--emit-llvm"], runs)
    row(f"to IR, Nawa: {name}", [front, library, path, out], runs)
row("start: nawa hello.nw (VM)", [nawa, hello])
row("start: native hello", [native])


# The NIR module experiment (examples/module_poc): "nawa file.nw" against the
# front end in Nawa writing a module and "nawa run-module" running it
def functions(count):
    text = "import Nawa.IO;\n"
    for i in range(count):
        text += f"""function work{i}(n as Int) as Int
    var total = {i};
    for k in 0..<n do
        if k % 2 == 0 then total += k * 3; else total -= 1; end
    end
    var note = "work{i}: ${{total}}";
    return total + note.length;
end
"""
    text += "function main() as Void\n    var all = 0;\n"
    text += "".join(f"    all += work{i}(10);\n" for i in range(count))
    return text + "    echo! all;\nend\n"


with open(os.path.join(root, "examples/module_poc/poc.nw"), encoding="utf-8") as file:
    # Without the mistake it ends with, as a failed run is not timed
    demo = write("demo.nw", file.read().replace("    echo! average(sum(nothing), nothing.length);\n", ""))
writer = os.path.join(work, "writer" + EXE)
subprocess.run([nawa, "build", os.path.join(root, "selfhost/module.nw"), "-o", writer], check=True)
for name, path in (("demo", demo), ("functions-300", write("functions.nw", functions(300)))):
    module = os.path.join(work, name + ".nwm")
    row(f"run, current: {name}", [nawa, path])
    script = os.path.join(root, "selfhost/module.nw")
    row(f"module, front end on the VM: {name}", [nawa, script, library, path, module])
    row(f"module, front end native: {name}", [writer, library, path, module])
    row(f"module, run-module: {name}", [nawa, "run-module", module])

# The front end in Nawa ("--new-front") against the legacy one and a built program:
# how long a user waits from the command to the end. On Windows the memory of
# "--new-front" is that of "nawa" only: the front end is measured above
os.environ["NAWA_FRONT"] = writer
os.environ["NAWA_LIBRARY"] = library
row("start: nawa --new-front hello.nw", [nawa, "--new-front", hello])
# netaudit reads configuration files: those of its own tests
fixtures = os.path.join(root, "examples/netaudit/fixtures")
configs = [os.path.join(fixtures, name) for name in sorted(os.listdir(fixtures)) if name.endswith(".conf")]
runs_of = [("netaudit", os.path.join(root, "examples/netaudit/netaudit.nw"), configs)]
runs_of += [(name, os.path.join(root, "bench", name + ".nw"), []) for name in ("fib", "float", "loop", "primes")]
for name, path, words in runs_of:
    good = (0, 1) if name == "netaudit" else (0,)
    program = os.path.join(work, "built-" + name + EXE)
    subprocess.run([nawa, "build", path, "-o", program], check=True)
    row(f"run, VM, legacy front: {name}", [nawa, "--legacy-front", path, *words], 3, good)
    row(f"run, --new-front: {name}", [nawa, "--new-front", path, *words], 3, good)
    row(f"run, native: {name}", [program, *words], 5, good)

# The largest program there is: the compiler written in Nawa, through each way
module = os.path.join(work, "compiler.nwm")
row("module, front end native: compiler", [writer, library, os.path.join(root, "selfhost/build.nw"), module], 5)
os.environ["NAWA_TIMINGS"] = "1"
loaded = subprocess.run([nawa, "run-module", module], capture_output=True, text=True).stderr
del os.environ["NAWA_TIMINGS"]
row("build the front end itself (nawa build module.nw)",
    [nawa, "build", os.path.join(root, "selfhost/module.nw"), "-o", writer + "-again" + EXE], 3)

sizes = ", ".join(f"{name} {os.path.getsize(path) / (1 << 20):.1f} MB"
                  for name, path in (("nawa", nawa if os.path.exists(nawa) else nawa + EXE), ("nawa-front", writer)))
rows.append("")
rows.append(f"Sizes: {sizes}. Loading the compiler's module: {loaded.splitlines()[0] if loaded else '-'}")

report = f"### {platform.system()} {platform.machine()}, {os.cpu_count()} cores\n\n" + "\n".join(rows) + "\n"
print(report)
summary = os.environ.get("GITHUB_STEP_SUMMARY")
if summary:
    with open(summary, "a", encoding="utf-8") as file:
        file.write(report)
