# Builds the language book, one edition per language:
#   docs/en/Nawa-book.pdf and docs/ar/Nawa-book.pdf
# from the current documents, so the book says what the documents say. Each
# edition ends with the older story chapters, as history.
# Needs: Python "markdown", Google Chrome, and "mmdc" (mermaid) for the drawings.
# Arabic text is set in Noto Naskh Arabic from docs/ar/fonts (SIL Open Font
# License), so every machine gives the same pages. The rules: docs/*/PUBLISHING.md
# Run: python3 docs/ar/build-pdf.py
import json, os, pathlib, re, subprocess, tempfile, shutil, markdown

docs = pathlib.Path(__file__).resolve().parent.parent
root = docs.parent
online = "https://github.com/salamanetwork/nawa/blob/main/"
work = pathlib.Path(tempfile.mkdtemp())
chrome = shutil.which("google-chrome") or shutil.which("chromium") or shutil.which("chrome")
drawings = 0

# The approved artwork (branding/README.md): the mark, and the 90 orbits that go with it on a cover
LOGO = root / "branding" / "logo" / "svg" / "nawa-logo-light.svg"
ORBITS = root / "branding" / "orbital-artwork" / "nawa-90-orbits-light.svg"

FONTS = docs / "ar" / "fonts"
FACES = ""
for weight, name in [("normal", "Regular"), ("bold", "Bold")]:
    font = FONTS / f"NotoNaskhArabic-{name}.ttf"
    if not font.exists():
        raise SystemExit(f"missing font: {font}")
    # Arabic letters only: Latin text keeps the fonts listed after this one
    FACES += (f'@font-face {{ font-family: "Nawa Naskh"; font-weight: {weight}; src: url("{font.as_uri()}"); '
              f'unicode-range: U+0600-06FF, U+0750-077F, U+08A0-08FF, U+FB50-FDFF, U+FE70-FEFF, U+200C-200F; }}\n')

# The documents of the book, in reading order
CHAPTERS = ["GETTING-STARTED", "GUIDE", "NAWA-STYLE-GUIDE", "SEMANTICS", "SOURCE-LOCATIONS", "DOCUMENTATION-COMMENTS", "GENERICS-RFC", "OPERATORS-RFC", "TYPE-EXTENSIONS", "OWNERSHIP", "SYSTEMS", "FFI-ABI", "EXPORTS-RFC", "ARCHITECTURE",
            "STDLIB", "MODULE-PATH", "CLI"]

EDITIONS = {
    "en": {"dir": "ltr", "start": "left", "title": "The Nawa book", "motto": "Simplicity Meets Power.", "contents": "Contents",
           "about": "Getting started, the language, ownership, systems programming and the tools.",
           "history": "History: "},
    "ar": {"dir": "rtl", "start": "right", "title": "كتاب Nawa", "motto": "حيث تلتقي البساطة بالقوة.", "contents": "المحتويات",
           "about": "البداية، واللغة، والملكية، وبرمجة الأنظمة، والأدوات.",
           "history": "تاريخ: "},
}


def draw(match, language):
    """A mermaid block becomes an SVG drawing, written straight into the page"""
    global drawings
    drawings += 1
    source, picture = work / f"{drawings}.mmd", work / f"{drawings}.svg"
    source.write_text(match.group(1), encoding="utf-8")
    config = work / "puppeteer.json"
    config.write_text('{"args": ["--no-sandbox"]}')
    command = ["mmdc", "-i", source, "-o", picture, "-p", config, "-b", "white"]
    # The labels are measured with the fonts they are printed in: "fontFamily"
    # is used while measuring, a style sheet alone only after it
    family = '"DejaVu Sans", "Nawa Naskh", sans-serif'
    settings = work / "mermaid.json"
    settings.write_text(json.dumps({"fontFamily": family, "themeVariables": {"fontFamily": family}}),
                        encoding="utf-8")
    command += ["-c", settings]
    if language == "ar":
        css = work / "drawing.css"
        css.write_text(FACES, encoding="utf-8")
        command += ["--cssFile", css]
    subprocess.run(command, check=True, capture_output=True)
    svg = picture.read_text(encoding="utf-8")
    # mmdc gives every drawing the same id; the styles would mix
    svg = svg.replace("my-svg", f"drawing-{drawings}")
    return f'\n<div class="drawing">{svg}</div>\n'


def build(language):
    edition = EDITIONS[language]
    folder = docs / language
    files = [folder / f"{name}.md" for name in CHAPTERS]
    story = folder if language == "ar" else folder / "history"
    files += sorted(story.glob("[0-9]-*.md"))
    where = {path.resolve(): f"part{number}" for number, path in enumerate(files)}

    def link(path):
        """A link to a chapter stays in the book; another document is read online"""
        def turn(match):
            label, target = match.group(1), match.group(2)
            if re.match(r"^[a-z]+:", target):
                return match.group(0)
            if target.startswith("#"):
                return label
            found = (path.parent / target.split("#")[0]).resolve()
            if found in where:
                return f"[{label}](#{where[found]})"
            return f"[{label}]({online}{found.relative_to(root).as_posix()})"
        return turn

    parts, contents = [], []
    for number, path in enumerate(files):
        text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
        # The line that offers the other language has no place in a book
        text = re.sub(r"(?m)^\[English\]\(.*\n", "", text)
        text = re.sub(r"(?ms)^## (Contents|المحتويات)\n.*?(?=^## )", "", text)
        title = re.search(r"^# (.*)$", text, re.M).group(1).replace("\u200f", "")
        if re.match(r"\d-", path.name):
            title = edition["history"] + title
            text = re.sub(r"^# .*$", "# " + title, text, count=1, flags=re.M)
        text = re.sub(r"```mermaid\n(.*?)```", lambda found: draw(found, language), text, flags=re.S)
        text = re.sub(r"(?<!!)\[((?:[^\[\]]|\[[^\]]*\])+)\]\(([^)\s]+)\)", link(path), text)
        # "nawa fragment" and the like are for the documentation check only
        text = re.sub(r"(?m)^(\s*```[a-z]+) .*$", r"\1", text)
        contents.append(f'<li><a href="#part{number}">{title}</a></li>')
        body = markdown.markdown(text, extensions=["tables", "fenced_code"])
        # A "|" inside code in a table is written "\\|" for GitHub
        body = body.replace("\\|", "|")
        parts.append(f'<section id="part{number}">{body}</section>')

    start, direction = edition["start"], edition["dir"]
    style = f"""
@page {{ size: A4; margin: 16mm 14mm; @bottom-center {{ content: counter(page); font-size: 9pt; }} }}
{FACES}body {{ font-family: "Nawa Naskh", "DejaVu Sans", sans-serif; font-size: 11pt; line-height: 1.7; }}
section, .contents {{ break-before: page; }}
.cover {{ height: 255mm; display: flex; flex-direction: column; align-items: center; justify-content: space-between;
         text-align: center; }}
.cover .mark {{ width: 22mm; margin-top: 6mm; }}
.cover h1 {{ border: 0; font-size: 34pt; margin: 4mm 0 0; line-height: 1.4; }}
.cover .motto {{ font-size: 15pt; color: #086da3; margin: 0; }}
.cover .orbits {{ width: 150mm; height: 150mm; }}
.cover .about {{ font-size: 11pt; margin: 0 0 4mm; }}
h1 {{ border-bottom: 2px solid #1d4e89; color: #1d4e89; font-size: 20pt; }}
h2 {{ color: #1d4e89; font-size: 14pt; }} h3 {{ font-size: 12pt; }}
h1, h2, h3 {{ break-after: avoid; }}
pre, code {{ direction: ltr; font-family: "DejaVu Sans Mono", Consolas, "Nawa Naskh", monospace; }}
code {{ unicode-bidi: isolate; font-size: 9pt; background: #f2f4f7; padding: 0 2px; }}
pre {{ text-align: left; background: #f2f4f7; padding: 8px 10px; border-radius: 4px; white-space: pre-wrap;
      font-size: 9pt; line-height: 1.45; break-inside: avoid; }}
pre code {{ background: none; padding: 0; unicode-bidi: plaintext; }}
table {{ border-collapse: collapse; width: 100%; margin: 8px 0; font-size: 10pt; }}
th, td {{ border: 1px solid #c5ccd6; padding: 3px 8px; text-align: {start}; vertical-align: top; }}
th {{ background: #e3ebf5; }} tr {{ break-inside: avoid; }}
blockquote {{ border-{start}: 4px solid #1d4e89; margin: 0; padding: 0 12px; }}
.drawing {{ text-align: center; break-inside: avoid; direction: ltr; }}
.drawing foreignObject p {{ unicode-bidi: plaintext; margin: 0; }}
.drawing svg {{ max-width: 90% !important; max-height: 190mm; height: auto; }}
a {{ color: #1d4e89; text-decoration: none; }}
"""
    page = (f'<!doctype html><html lang="{language}" dir="{direction}"><meta charset="utf-8">'
            f'<title>{edition["title"]}</title><style>{style}</style><body>'
            f'<div class="cover"><div><img class="mark" src="{LOGO.as_uri()}" alt="NAWA">'
            f'<h1>{edition["title"]}</h1><p class="motto">{edition["motto"]}</p></div>'
            f'<img class="orbits" src="{ORBITS.as_uri()}" alt="">'
            f'<p class="about">{edition["about"]}</p></div>'
            f'<div class="contents"><h1>{edition["contents"]}</h1><ol>'
            + "".join(contents) + "</ol></div>" + "".join(parts) + "</body></html>")
    html = work / f"book-{language}.html"
    html.write_text(page, encoding="utf-8")
    out = folder / "Nawa-book.pdf"
    subprocess.run([chrome, "--headless", "--no-sandbox", "--disable-gpu", "--no-pdf-header-footer",
                    f"--print-to-pdf={out}", html.as_uri()], check=True, capture_output=True)
    print(out)


for language in EDITIONS:
    build(language)
shutil.rmtree(work)
