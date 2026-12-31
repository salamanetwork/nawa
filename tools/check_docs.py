#!/usr/bin/env python3
"""Checks the bilingual documentation. No packages are needed.

    python3 tools/check_docs.py                 links and the English/Arabic pairs
    python3 tools/check_docs.py <nawa>          also runs every example

<nawa> needs its front end: set NAWA_FRONT and NAWA_LIBRARY when "nawa-front" and
"lib" are not next to it.

A code block says what is done with it:

    ```nawa            run; it must succeed. A ```text block after it is its
                       exact output, an ```error block a part of its failure
    ```nawa test       the same, with "nawa test"
    ```nawa fragment   not run (a piece of a program)
    ```nawa native     not run here: it needs "nawa build" (see --native)

The two languages must have the same blocks. Comments inside them may differ.
"""
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EN = ROOT / "docs" / "en"
AR = ROOT / "docs" / "ar"

# Documents at the top of the repository that have an Arabic partner "X.ar.md"
ROOT_PAIRS = ["README", "CONTRIBUTING", "CHANGELOG", "SECURITY"]

# Older Arabic notes, kept as history. Their English counterparts are in
# docs/en/history: records, so only their presence and links are checked
HISTORICAL = {
    "1-story.md", "2-compiler.md", "3-features.md", "4-usage-future.md", "5-qa.md",
    "6-log.md", "AI-HANDOFF.md", "BASELINE.md", "PROFILE.md", "RFC-SYSTEMS.md",
    "NIR-MODULE-POC.md", "README.md",
}

errors = []


def fail(path, message):
    errors.append(f"{path.relative_to(ROOT)}: {message}")


def read(path):
    return path.read_text(encoding="utf-8").replace("\r\n", "\n")


def blocks(text):
    """The fenced blocks of a document: (info string, body)"""
    found, info, body = [], None, []
    for line in text.split("\n"):
        mark = line.strip()
        if info is None and mark.startswith("```"):
            info, body = mark[3:].strip(), []
        elif info is not None and mark == "```":
            found.append((info, "\n".join(body) + "\n"))
            info = None
        elif info is not None:
            body.append(line)
    return found


def comparable(text):
    """The blocks as both languages must have them: comments may be translated,
    and diagrams and plain layouts may have translated words"""
    made = []
    for info, body in blocks(text):
        if not info or info == "mermaid":
            made.append((info, ""))
            continue
        body = re.sub(r"(?m)[ \t]*(//|# ).*$", "", body)
        made.append((info, body))
    return made


def without_code(text):
    return re.sub(r"(?ms)^\s*```.*?^\s*```\s*$", "", text)


def check_links(path):
    for target in re.findall(r"\]\(([^)\s]+)\)", without_code(read(path))):
        if re.match(r"^[a-z]+:", target) or target.startswith("#"):
            continue
        name = target.split("#")[0]
        if not (path.parent / name).exists():
            fail(path, f"broken link: {target}")


def pairs():
    found = []
    for name in ROOT_PAIRS:
        found.append((ROOT / f"{name}.md", ROOT / f"{name}.ar.md"))
    for folder in ("bench", "examples/netaudit", "examples/clibrary"):
        found.append((ROOT / folder / "README.md", ROOT / folder / "README.ar.md"))
    for english in sorted(EN.glob("*.md")):
        found.append((english, AR / english.name))
    return found


def check_pairs():
    for english, arabic in pairs():
        missing = [one for one in (english, arabic) if not one.is_file()]
        for one in missing:
            fail(one, "missing")
        if missing:
            continue
        here = os.path.relpath(arabic, english.parent).replace(os.sep, "/")
        back = os.path.relpath(english, arabic.parent).replace(os.sep, "/")
        if f"]({here})" not in read(english):
            fail(english, f"no link to the Arabic version ({here})")
        if f"]({back})" not in read(arabic):
            fail(arabic, f"no link to the English version ({back})")
        first, second = comparable(read(english)), comparable(read(arabic))
        if first != second:
            at = next((i for i, (a, b) in enumerate(zip(first, second)) if a != b),
                      min(len(first), len(second)))
            fail(arabic, f"code block {at + 1} differs from the English one "
                         f"({len(first)} and {len(second)} blocks)")
    for arabic in sorted(AR.glob("*.md")):
        if arabic.name not in HISTORICAL and not (EN / arabic.name).is_file():
            fail(arabic, "has no English version")
    for name in sorted(HISTORICAL - {"README.md"}):
        if (AR / name).is_file() and not (EN / "history" / name).is_file():
            fail(AR / name, "has no English version in docs/en/history")


def run_examples(nawa, native):
    count = 0
    documents = [english for english, _ in pairs() if english.is_file()]
    with tempfile.TemporaryDirectory() as folder:
        for path in documents:
            found = blocks(read(path))
            for number, (info, code) in enumerate(found):
                words = info.split()
                if not words or words[0] != "nawa" or "fragment" in words:
                    continue
                if "native" in words and not native:
                    continue
                after = found[number + 1] if number + 1 < len(found) else ("", "")
                source = Path(folder) / "example.nw"
                source.write_text(code, encoding="utf-8")
                where = f"example {count + 1} (block {number + 1})"
                count += 1
                if "native" in words:
                    program = Path(folder) / "example.exe"
                    made = subprocess.run([nawa, "build", "example.nw", "-o", str(program)], cwd=folder,
                                          capture_output=True, text=True, encoding="utf-8")
                    if made.returncode != 0:
                        if after[0] != "error" or after[1].strip() not in made.stderr:
                            fail(path, f"{where}: does not build: {made.stderr[:400]}")
                        continue
                    command = [str(program)]
                elif "test" in words:
                    command = [nawa, "test", "example.nw"]
                else:
                    command = [nawa, "example.nw"]
                ran = subprocess.run(command, cwd=folder, capture_output=True, text=True,
                                     encoding="utf-8", stdin=subprocess.DEVNULL, timeout=120)
                if after[0] == "error":
                    said = ran.stderr + ran.stdout
                    if ran.returncode == 0 or after[1].strip() not in said:
                        fail(path, f"{where}: should fail with {after[1].strip()!r}: {said[:400]}")
                elif ran.returncode != 0:
                    fail(path, f"{where}: failed: {(ran.stderr + ran.stdout)[:500]}")
                elif after[0] == "text" and ran.stdout.replace("\r", "") != after[1]:
                    fail(path, f"{where}: printed {ran.stdout!r}, the document says {after[1]!r}")
    return count


def main():
    words = [one for one in sys.argv[1:] if one != "--native"]
    documents = [one for pair in pairs() for one in pair if one.is_file()]
    records = sorted(p for p in AR.glob("*.md") if p.name in HISTORICAL)
    records += sorted((EN / "history").glob("*.md"))
    for path in documents + records:
        check_links(path)
    check_pairs()
    ran = run_examples(str(Path(words[0]).resolve()), "--native" in sys.argv) if words else 0
    for one in errors:
        print(one)
    english = sum(1 for e, _ in pairs() if e.is_file())
    arabic = sum(1 for _, a in pairs() if a.is_file())
    print(f"{english} English and {arabic} Arabic documents, {ran} examples run, {len(errors)} problem(s)")
    sys.exit(1 if errors else 0)


if __name__ == "__main__":
    main()
