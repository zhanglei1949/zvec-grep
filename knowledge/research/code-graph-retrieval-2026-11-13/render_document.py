"""Render the local Markdown report; requires markdown-it-py, no network access."""

from pathlib import Path
import html
import re

from markdown_it import MarkdownIt


ROOT = Path(__file__).resolve().parent
CSS = """
:root { color-scheme: light; --ink: #172b42; --muted: #53647a; --line: #dbe3ed; --accent: #155e9b; }
* { box-sizing: border-box; }
html { scroll-behavior: smooth; }
body { margin: 0; background: #f6f8fb; color: var(--ink); font: 16px/1.85 -apple-system, BlinkMacSystemFont, 'PingFang SC', 'Microsoft YaHei', sans-serif; }
a { color: var(--accent); text-decoration-thickness: 1px; text-underline-offset: 3px; }
.layout { max-width: 1510px; margin: 0 auto; display: grid; grid-template-columns: 220px minmax(0, 1fr); gap: 36px; padding: 36px; }
nav { position: sticky; top: 24px; align-self: start; max-height: calc(100vh - 48px); overflow-y: auto; font-size: 14px; line-height: 1.65; padding: 18px 0; }
nav strong { display: block; font-size: 16px; margin-bottom: 14px; }
nav a { display: block; padding: 6px 0; text-decoration: none; color: var(--muted); }
nav a:hover { color: var(--accent); }
.switch { border-top: 1px solid var(--line); margin-top: 16px; padding-top: 12px; }
main { min-width: 0; background: #fff; border: 1px solid var(--line); border-radius: 14px; padding: 36px 42px; }
h1 { margin: 0 0 22px; font-size: 31px; line-height: 1.4; letter-spacing: .01em; }
h2 { font-size: 23px; margin: 48px 0 18px; padding-top: 14px; border-top: 2px solid #e6edf5; scroll-margin-top: 22px; }
h3 { font-size: 18px; margin: 30px 0 10px; scroll-margin-top: 22px; }
p { margin: 14px 0; }
table { border-collapse: collapse; width: 100%; margin: 20px 0 26px; font-size: 14px; line-height: 1.65; }
th, td { padding: 11px 12px; border: 1px solid var(--line); vertical-align: top; overflow-wrap: anywhere; }
th { text-align: left; background: #edf4fa; font-weight: 600; }
tr:nth-child(even) td { background: #fafcff; }
img { display: block; width: 100%; height: auto; margin: 24px 0 10px; border: 1px solid var(--line); border-radius: 10px; background: #fff; }
code { font: .9em/1.6 ui-monospace, 'SFMono-Regular', Menlo, Consolas, monospace; background: #edf2f7; padding: 2px 5px; border-radius: 4px; overflow-wrap: anywhere; }
pre { padding: 18px 22px; overflow-x: auto; background: #f0f5fa; border: 1px solid var(--line); border-radius: 8px; line-height: 1.6; }
pre code { padding: 0; background: transparent; white-space: pre; }
li { margin: 6px 0; }
.foot { margin: 42px 0 0; padding-top: 16px; border-top: 1px solid var(--line); font-size: 13px; color: var(--muted); }
@media (max-width: 1050px) { .layout { grid-template-columns: 1fr; padding: 20px; gap: 16px; } nav { position: static; max-height: none; display: flex; flex-wrap: wrap; gap: 6px 18px; padding: 0; } nav strong { width: 100%; margin: 0; } .switch { border: 0; margin: 0; padding: 0; display: flex; gap: 14px; } main { padding: 26px; } }
@media (max-width: 600px) { body { font-size: 15px; } .layout { padding: 12px; } main { padding: 20px 16px; } h1 { font-size: 25px; } table { font-size: 12px; } th, td { padding: 7px; } }
@media print { .layout { display: block; padding: 0; } nav { display: none; } main { border: 0; padding: 0; } h2 { break-after: avoid; } img, table { break-inside: avoid; } }
"""


def render(source: str, output: str) -> None:
    md = MarkdownIt("commonmark", {"html": False}).enable("table")
    tokens = md.parse((ROOT / source).read_text(encoding="utf-8"))
    sections = []
    for i, token in enumerate(tokens):
        if token.type == "heading_open":
            text = tokens[i + 1].content
            anchor = re.sub(r"[^\w\u4e00-\u9fff-]", "-", text.lower()).strip("-")
            token.attrSet("id", anchor)
            if token.tag == "h2":
                sections.append((anchor, text))
    body = md.renderer.render(tokens, md.options, {})
    body = body.replace('href="SOURCES.md', 'href="sources.html').replace('href="README.md', 'href="index.html')
    body = re.sub(r'href="(/Users/[^"<>]+):(\d+)"', lambda m: f'href="file://{m[1]}#L{m[2]}"', body)
    title = next((tokens[i + 1].content for i, t in enumerate(tokens) if t.type == "heading_open" and t.tag == "h1"), "代码图谱检索调研")
    nav = "".join(f'<a href="#{html.escape(anchor)}">{html.escape(label)}</a>' for anchor, label in sections)
    page = f'''<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{html.escape(title)}</title><style>{CSS}</style></head>
<body><div class="layout"><nav aria-label="文档目录"><strong>代码图谱检索调研</strong>{nav}<div class="switch"><a href="index.html">调研正文</a><a href="sources.html">源码索引</a><a href="{source}">Markdown 原文</a></div></nav><main>{body}<p class="foot">本地文档 · 2026 年 11 月 13 日 · 流程图可通过正文链接打开交互版本</p></main></div></body></html>'''
    (ROOT / output).write_text(page, encoding="utf-8")


if __name__ == "__main__":
    render("README.md", "index.html")
    render("SOURCES.md", "sources.html")
