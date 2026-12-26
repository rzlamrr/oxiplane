"""Make every Oxiplane icon file from assets/icons/oxiplane.svg.

The SVG is drawn by a headless Chromium (Playwright for Node), the rest is
Pillow. Files keep the names the packaging scripts and the code expect.

Run from the repository root, then make the coloured variants:
    python tools/app-icons/make_icons.py
    python tools/app-icons/make_variants.py
"""

import pathlib
import subprocess
import tempfile

from PIL import Image, ImageFilter

ROOT = pathlib.Path(__file__).resolve().parents[2]
ICONS = ROOT / "assets" / "icons"
ICO_SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]

RENDER = """
const { chromium } = require('playwright');
const fs = require('fs');
(async () => {
  const [svg, out] = process.argv.slice(2);
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1024, height: 1024 } });
  await page.setContent('<style>*{margin:0}svg{display:block}</style>' + fs.readFileSync(svg, 'utf8'));
  await page.screenshot({ path: out, omitBackground: true });
  await browser.close();
})();
"""


def render(svg):
    with tempfile.TemporaryDirectory() as tmp:
        script = pathlib.Path(tmp) / "render.js"
        out = pathlib.Path(tmp) / "out.png"
        script.write_text(RENDER)
        subprocess.run(["node", script, svg, out], check=True)
        return Image.open(out).convert("RGBA")


def macos(full):
    """The macOS icon grid: an 824 px tile centred on 1024, with a shadow."""
    canvas = Image.new("RGBA", (1024, 1024))
    tile = full.resize((824, 824), Image.LANCZOS)
    shadow = Image.new("RGBA", (1024, 1024))
    shadow.paste((0, 0, 0, 77), (100, 112), tile.getchannel("A").point(lambda a: a * 77 // 255))
    canvas.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(12)))
    canvas.alpha_composite(tile, (100, 100))
    return canvas


def main():
    full = render(ICONS / "oxiplane.svg")
    mac = macos(full)
    full.save(ICONS / "quill-1024-fullbleed.png")
    mac.save(ICONS / "quill-1024-macos.png")
    for folder in (ICONS / "hicolor").iterdir():
        size = int(folder.name.split("x")[0])
        full.resize((size, size), Image.LANCZOS).save(folder / "apps" / "oxi.png")
    full.save(ICONS / "Oxiplane.ico", sizes=[(s, s) for s in ICO_SIZES])
    mac.save(ICONS / "Oxiplane.icns")
    (ICONS / "tray-64.rgba").write_bytes(full.resize((64, 64), Image.LANCZOS).tobytes())
    glyph = render(ICONS / "tray-template.svg").getchannel("A")
    (ICONS / "tray-template-64.a8").write_bytes(glyph.resize((64, 64), Image.LANCZOS).tobytes())


if __name__ == "__main__":
    main()
