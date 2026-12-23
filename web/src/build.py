#!/usr/bin/env python3
"""Assemble the single-file page from web/src into web/index.html.

The root index.html (served by GitHub Pages) is an identical copy.
Run after editing anything in web/src or web/black-sea.js; build-wasm.sh
runs it after rebuilding the core.
"""
import pathlib
import re

SRC = pathlib.Path(__file__).resolve().parent
WEB = SRC.parent
ROOT = WEB.parent


def classic(path):
    """ES module source as classic-script text."""
    return re.sub(r'^export ', '', path.read_text(encoding='utf-8'), flags=re.M)


version = re.search(r'^version = "([^"]+)"', (ROOT / 'Cargo.toml').read_text(), re.M).group(1)
parts = {
    'STYLE': (SRC / 'style.css').read_text(encoding='utf-8'),
    'WASM': classic(WEB / 'black-sea-base64.js'),
    'WRAPPER': classic(WEB / 'black-sea.js'),
    'EMULATOR': (WEB / 'emulator.json').read_text(encoding='utf-8').strip(),
    'CHARTS': (SRC / 'charts.js').read_text(encoding='utf-8'),
    'APP': (SRC / 'app.js').read_text(encoding='utf-8'),
}
page = (SRC / 'index.html').read_text(encoding='utf-8')
for name, text in parts.items():
    marker = '/*{{' + name + '}}*/'
    if page.count(marker) != 1:
        raise SystemExit(f'web/src/index.html must contain {marker} once')
    page = page.replace(marker, text)
page = page.replace('{{VERSION}}', version)
for out in (WEB / 'index.html', ROOT / 'index.html'):
    out.write_text(page, encoding='utf-8')
print(f'web/index.html and index.html: {len(page)} characters, core v{version}')
