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


def measure(command, runs=RUNS):
    times, memory = [], 0
    for _ in range(runs):
        started = time.perf_counter()
        process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        if os.name == "nt":
            process.wait()
        used = peak_memory(process)
        times.append(time.perf_counter() - started)
        memory = max(memory, used)
        if process.returncode != 0:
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


def row(what, command, runs=RUNS):
    median, best, memory = measure(command, runs)
    rows.append(f"| {what} | {median:.3f} | {best:.3f} | {memory} |")


library = os.path.join(root, "lib/Nawa")
for name, path, runs in programs:
    out = os.path.join(work, "out.ll")
    row(f"to IR, Rust: {name}", [nawa, "build", path, "-o", out, "--emit-llvm"], runs)
    row(f"to IR, Nawa: {name}", [front, library, path, out], runs)
row("start: nawa hello.nw (VM)", [nawa, hello])
row("start: native hello", [native])

report = f"### {platform.system()} {platform.machine()}, {os.cpu_count()} cores\n\n" + "\n".join(rows) + "\n"
print(report)
summary = os.environ.get("GITHUB_STEP_SUMMARY")
if summary:
    with open(summary, "a", encoding="utf-8") as file:
        file.write(report)
