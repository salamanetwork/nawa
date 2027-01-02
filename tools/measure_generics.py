#!/usr/bin/env python3
"""Measures what inferring generic types costs (GENERICS-INFERENCE-RFC.md).

Usage: tools/measure_generics.py <nawa>      (set NAWA_LIBRARY and NAWA_FRONT)
It writes small programs, runs "nawa" on each, and prints passes, copies,
seconds and the largest memory used.
"""
import os, subprocess, sys, tempfile, time

HEAD = "import Nawa.IO;\nclass Box of T public property v as T; function Box(v as T) self.v = v; end end end\n"

def boxes(n):
    """n values, each boxing the one before: one pass for each step."""
    lines = ["var a0 = 1;"] + [f"var a{i} = new Box(a{i - 1});" for i in range(1, n + 1)]
    return HEAD + "function main()\n" + "\n".join(lines) + "\necho! 1;\nend\n"

def types(n):
    """n different classes put into one generic class: n copies, few passes."""
    made = "".join(f"class C{i} end\n" for i in range(n))
    uses = "".join(f"var b{i} = new Box(new C{i}());\n" for i in range(n))
    return HEAD + made + "function main()\n" + uses + "echo! 1;\nend\n"

def methods(n):
    """n generic methods, each making a box and calling the next one."""
    body = ""
    for i in range(n):
        then = f"return self.m{i + 1}(x);" if i + 1 < n else "return 1;"
        body += f"function m{i} of U(x as U) as Int var b = new Box of U(x); {then} end\n"
    return HEAD + "class M public\n" + body + "end end\nfunction main() echo! new M().m0(1); end\n"

def measure(nawa, source):
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "case.nw")
        open(path, "w").write(source)
        env = dict(os.environ, NAWA_GENERIC_STATS="1")
        errors = os.path.join(folder, "err")
        start = time.time()
        with open(errors, "w") as out:
            child = subprocess.Popen([nawa, path], env=env, stdout=subprocess.DEVNULL, stderr=out)
            _, status, usage = os.wait4(child.pid, 0)
        seconds = time.time() - start
        said = open(errors).read().strip().splitlines()
        first = said[0] if said else ""
        return os.waitstatus_to_exitcode(status), first, seconds, usage.ru_maxrss // 1024

def main():
    nawa = sys.argv[1]
    for name, make, sizes in [("chain of boxes", boxes, [1, 4, 8, 12, 16, 24]),
                              ("many types", types, [1, 10, 50, 100, 199, 250]),
                              ("chain of methods", methods, [1, 4, 8, 16, 24])]:
        for n in sizes:
            code, said, seconds, megabytes = measure(nawa, make(n))
            print(f"{name:18} n={n:<4} exit={code} {seconds:6.2f} s {megabytes:5} MB  {said}", flush=True)

main()
