#!/usr/bin/env python3
"""Writes THIRD-PARTY-NOTICES.txt: the licenses and notices of everything that is
linked into "nawa", "nawa-front" and the programs "nawa build" makes.

    python3 tools/notices.py <file>      after "cargo build --release"

Nothing is listed from memory. The linked components are read from the runtime
library that was just built, and their notices from the documentation of the
Rust toolchain that built it. No network is used.
"""
import hashlib
import html
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Parts of the Rust standard library that live in the Rust project itself. Their
# notices are in the "In-tree files" part of the toolchain's page
IN_TREE = {
    "alloc", "compiler_builtins", "core", "panic_abort", "panic_unwind",
    "rustc_std_workspace_alloc", "rustc_std_workspace_core", "rustc_std_workspace_std",
    "std", "std_detect", "sysroot", "unwind",
}


def run(*command):
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout


def plain(part):
    """HTML to text"""
    part = re.sub(r"<[^>]+>", "", part)
    part = html.unescape(part)
    lines = [line.rstrip() for line in part.splitlines()]
    return re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip()


def member_names(archive):
    """The names inside an "ar" archive: libnawart.a and nawart.lib are both one"""
    data = archive.read_bytes()
    if data[:8] != b"!<arch>\n":
        sys.exit(f"not an archive: {archive}")
    at, long_names = 8, b""
    while at + 60 <= len(data):
        name = data[at:at + 16].decode("ascii").rstrip()
        size = int(data[at + 48:at + 58])
        body = data[at + 60:at + 60 + size]
        if name == "//":
            long_names = body
        elif name.startswith("/") and name[1:].isdigit():
            rest = long_names[int(name[1:]):]
            yield re.split(rb"/\n|\x00", rest, maxsplit=1)[0].decode()
        elif name != "/":
            yield name.rstrip("/")
        at += 60 + size + (size & 1)


def version_key(version):
    return tuple(int(part) for part in re.findall(r"\d+", version)[:3])


def linked_crates():
    """The crates inside the runtime library, and the versions it names itself"""
    target = Path(json.loads(run("cargo", "metadata", "--no-deps", "--format-version", "1"))["target_directory"])
    # Where cargo puts it differs between versions, so it is looked for by name
    built = [p for name in ("libnawart.a", "nawart.lib") for p in (target / "release" / "build").rglob(name)]
    if not built:
        sys.exit("build first: cargo build --release")
    newest = max(built, key=lambda p: p.stat().st_mtime)
    found = set()
    for member in member_names(newest):
        # A Rust object is "<crate>-<hash>.<more>.o"; a path may come before it
        match = re.match(r"([A-Za-z_][A-Za-z0-9_]*)-[0-9a-f]{8,}\.", re.split(r"[/\\]", member)[-1])
        if match:
            found.add(match.group(1))
    if "std" not in found:
        sys.exit(f"cannot read the crates inside {newest}")
    # Source paths stay in the objects, as ".../deps/<name>-<version>/..."
    versions = {}
    for name, version in re.findall(rb"(?:deps|registry(?:[\\/]src)?[\\/][^\\/]+)[\\/]([A-Za-z0-9_-]+?)-(\d+\.\d+\.\d+)",
                                    newest.read_bytes()):
        versions[name.decode().replace("-", "_")] = version.decode()
    return sorted(found), versions


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sysroot = Path(run("rustc", "--print", "sysroot").strip())
    docs = sysroot / "share" / "doc" / "rust"
    page = (docs / "COPYRIGHT-library.html").read_text(encoding="utf-8")
    in_tree = page.partition("Out-of-tree dependencies")[0]
    in_tree = in_tree[in_tree.index("In-tree files"):]

    # The page for the library does not list every crate it links, so the
    # toolchain's full page is read too
    sections = {}    # crate -> version -> its part of a page
    for text in (page, (docs / "COPYRIGHT.html").read_text(encoding="utf-8")):
        for section in re.split(r"<h3>", text)[1:]:
            title = plain(section.split("</h3>")[0]).replace("📦", "").strip()
            match = re.match(r"(.*?)-(\d+\.\d+\.\d+.*)$", title)
            if match and "</h3>" in section:
                name = match.group(1).replace("-", "_")
                sections.setdefault(name, {}).setdefault(match.group(2), section.split("</h3>", 1)[1])

    crates, versions = linked_crates()
    others = [c for c in crates if c not in IN_TREE and c != "nawart"]
    missing = [c for c in others if c not in sections]
    if missing:
        sys.exit(f"no notices in the Rust toolchain for: {', '.join(missing)}")

    texts = {}    # a license text is written once, under a number
    listed = []
    for crate in others:
        linked = versions.get(crate)
        shown = linked if linked in sections[crate] else max(sections[crate], key=version_key)
        title, body = f"{crate}-{shown}", sections[crate][shown]
        license_line = re.search(r"<b>License:</b>(.*?)</p>", body, re.S)
        authors = re.search(r"<b>Authors:</b>(.*?)</p>", body, re.S)
        entry = [title, f"  License: {plain(license_line.group(1))}"]
        if linked is None:
            entry.append("  The library does not record the version linked")
        elif linked != shown:
            entry.append(f"  Linked: {linked}. The toolchain has no notice for that version; "
                         f"this is the notice of {shown}")
        if authors and plain(authors.group(1)):
            entry.append(f"  Authors: {plain(authors.group(1))}")
        for file, text in re.findall(r"<summary><code>(.*?)</code></summary>\s*<pre>(.*?)</pre>", body, re.S):
            text = plain(text)
            key = hashlib.sha256(" ".join(text.split()).encode()).hexdigest()
            number = texts.setdefault(key, (len(texts) + 1, text))[0]
            entry.append(f"  {plain(file)}: text {number} below")
        listed.append("\n".join(entry))

    def heading(title):
        return f"\n\n{'=' * 78}\n{title}\n{'=' * 78}\n\n"

    out = ["THIRD-PARTY NOTICES\n\n"
           "These notices are for \"nawa\", \"nawa-front\" and every program made with\n"
           "\"nawa build\". If you distribute a program you built with NAWA, you may ship\n"
           "this file with it. It does not put any license on your own source code.\n\n"
           f"Made with: {run('rustc', '--version').strip()}\n"
           f"Rust components linked: {', '.join(c for c in crates if c != 'nawart')}"]
    out.append(heading("NAWA: the runtime and the standard library (MIT OR Apache-2.0)"))
    out.append((ROOT / "LICENSE-MIT").read_text(encoding="utf-8").strip() + "\n\n")
    out.append((ROOT / "LICENSE-APACHE").read_text(encoding="utf-8").strip())
    out.append(heading("The Rust standard library: the parts from the Rust project"))
    out.append(plain(in_tree))
    out.append(heading("The Rust standard library: crates from others"))
    out.append("\n\n".join(listed))
    out.append(heading("License texts of the Rust project"))
    for license_file in sorted((docs / "licenses").glob("*.txt")):
        # Only the licenses that the parts above name
        if license_file.stem in ("Apache-2.0", "BSD-2-Clause", "LLVM-exception", "MIT", "NCSA", "Unicode-3.0"):
            out.append(f"--- {license_file.stem}\n\n{license_file.read_text(encoding='utf-8').strip()}\n\n")
    out.append(heading("License texts of the crates"))
    for number, text in texts.values():
        out.append(f"--- text {number}\n\n{text}\n\n")

    Path(sys.argv[1]).write_text("".join(out), encoding="utf-8", newline="\n")
    print(f"ready: {sys.argv[1]} ({len(crates) - 1} Rust components)")


if __name__ == "__main__":
    main()
