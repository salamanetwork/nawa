# Builds docs/ar/Nawa-book.pdf from the chapters and the language guide.
# Needs: Python "markdown", Google Chrome, and "mmdc" (mermaid) for the drawings.
import pathlib, re, subprocess, tempfile, shutil, markdown

here = pathlib.Path(__file__).resolve().parent
files = sorted(here.glob("[0-9]-*.md")) + [here.parent / "GUIDE.md"]
work = pathlib.Path(tempfile.mkdtemp())
chrome = shutil.which("google-chrome") or shutil.which("chromium") or shutil.which("chrome")
drawings = 0


def draw(match):
    """A mermaid block becomes an SVG drawing, written straight into the page"""
    global drawings
    drawings += 1
    source, picture = work / f"{drawings}.mmd", work / f"{drawings}.svg"
    source.write_text(match.group(1), encoding="utf-8")
    config = work / "puppeteer.json"
    config.write_text('{"args": ["--no-sandbox"]}')
    subprocess.run(["mmdc", "-i", source, "-o", picture, "-p", config, "-b", "white"],
                   check=True, capture_output=True)
    svg = picture.read_text(encoding="utf-8")
    # mmdc gives every drawing the same id; the styles would mix
    svg = svg.replace("my-svg", f"drawing-{drawings}")
    return f'\n<div class="drawing">{svg}</div>\n'


parts, contents = [], []
for number, path in enumerate(files):
    text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
    title = re.search(r"^# (.*)$", text, re.M).group(1)
    if path.name == "GUIDE.md":
        title = "الملحق: " + title
        text = re.sub(r"## المحتويات.*?(?=\n## )", "", text, flags=re.S)
        text = re.sub(r"^# .*$", "# " + title, text, count=1, flags=re.M)
    text = re.sub(r"```mermaid\n(.*?)```", draw, text, flags=re.S)
    contents.append(f'<li><a href="#part{number}">{title}</a></li>')
    body = markdown.markdown(text, extensions=["tables", "fenced_code"])
    # A "|" inside code in a table is written "\\|" for GitHub
    body = body.replace("\\|", "|")
    parts.append(f'<section id="part{number}">{body}</section>')

page = """<!doctype html><html lang="ar" dir="rtl"><meta charset="utf-8"><title>كتاب Nawa</title><style>
@page { size: A4; margin: 16mm 14mm; @bottom-center { content: counter(page); font-size: 9pt; } }
body { font-family: "Noto Naskh Arabic", "Segoe UI", "DejaVu Sans", sans-serif; font-size: 11pt; line-height: 1.7; }
section, .cover { break-before: page; } .cover { break-before: auto; }
h1 { border-bottom: 2px solid #1d4e89; color: #1d4e89; font-size: 20pt; }
h2 { color: #1d4e89; font-size: 14pt; } h3 { font-size: 12pt; }
h1, h2, h3 { break-after: avoid; }
pre, code { direction: ltr; font-family: "DejaVu Sans Mono", Consolas, monospace; }
code { unicode-bidi: isolate; font-size: 9pt; background: #f2f4f7; padding: 0 2px; }
pre { text-align: left; background: #f2f4f7; padding: 8px 10px; border-radius: 4px; white-space: pre-wrap;
      font-size: 9pt; line-height: 1.45; break-inside: avoid; }
pre code { background: none; padding: 0; unicode-bidi: plaintext; }
table { border-collapse: collapse; width: 100%; margin: 8px 0; font-size: 10pt; }
th, td { border: 1px solid #c5ccd6; padding: 3px 8px; text-align: right; vertical-align: top; }
th { background: #e3ebf5; } tr { break-inside: avoid; }
blockquote { border-right: 4px solid #1d4e89; margin: 0; padding: 0 12px; }
.drawing { text-align: center; break-inside: avoid; } .drawing svg { max-width: 90% !important; max-height: 190mm; height: auto; }
a { color: #1d4e89; text-decoration: none; }
</style><body>
<div class="cover"><h1>كتاب Nawa</h1><p>القصة، والمترجم من جوه، وكل الميزات، والمستقبل.</p><ol>""" \
    + "".join(contents) + "</ol></div>" + "".join(parts) + "</body></html>"

html = work / "book.html"
html.write_text(page, encoding="utf-8")
out = here / "Nawa-book.pdf"
subprocess.run([chrome, "--headless", "--no-sandbox", "--disable-gpu", "--no-pdf-header-footer",
                f"--print-to-pdf={out}", html.as_uri()], check=True, capture_output=True)
shutil.rmtree(work)
print(out)
