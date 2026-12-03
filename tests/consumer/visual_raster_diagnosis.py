"""Isolate a contracting shadow, an overflow marker and a gradient glyph on the M2 font."""
import io
import sys
import tempfile
from pathlib import Path
from PIL import Image
from playwright.sync_api import sync_playwright
from museum_cases import ends_with_ellipsis
from museum_type import measure_paint

ROOT = Path(__file__).resolve().parents[2]
FONT = (ROOT / "examples/museum/ui/fonts/wqy-microhei.ttf").as_uri()
HTML = """<!doctype html><meta charset="utf-8"><style>
@font-face { font-family: museum; src: url('FONT'); }
* { box-sizing:border-box; }
body { margin:0; font-family:museum; background:#edf2e7; color:#18382b; }
.well { position:absolute; top:10px; left:10px; width:116px; height:72px; background:#101010; }
.blob { position:absolute; left:20px; top:14px; width:60px; height:36px; background:#80b6a0;
        box-shadow:10px 0 12px -6px white; }
.printed { position:absolute; top:100px; width:128px; font-size:18px; line-height:24px; }
#name { left:202px; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
#marker { left:583.203125px; }
.ink { position:absolute; top:142px; width:104px; font-size:40px; line-height:56px; text-align:center; }
#plain { left:50px; } #gradient { left:290px; color:transparent; background-clip:text;
  background-image:linear-gradient(90deg,#e33a32 0%,#e33a32 37%,#3038d0 37%,#3038d0 100%); }
</style><div class="well"><div class="blob"></div></div>
<div class="printed" id="name">远行者的星图手抄本</div><div class="printed" id="marker">…</div>
<div class="ink" id="plain">MO</div><div class="ink" id="gradient">MO</div>"""

with tempfile.TemporaryDirectory() as scratch, sync_playwright() as web:
    file = Path(scratch) / "render.html"
    file.write_text(HTML.replace("FONT", FONT), encoding="utf-8")
    seen = set()
    for backend in ([], ["--disable-gpu"], ["--enable-gpu-rasterization", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
                    ["--disable-gpu-rasterization"], ["--disable-skia-runtime-opts"]):
        for font_args in ([], ["--disable-lcd-text", "--disable-font-subpixel-positioning"]):
            args = backend + font_args
            browser = web.chromium.launch(executable_path=sys.argv[1], args=args)
            page = browser.new_page(viewport={"width":960, "height":640})
            page.goto(file.as_uri())
            page.evaluate("document.fonts.ready")
            image = Image.open(io.BytesIO(page.screenshot())).convert("RGB")
            shadow = image.getpixel((106, 42))[0]
            dots = ends_with_ellipsis(image, [[202,100,128,24],[583.203125,100,128,24]])
            plain = image.crop((50,142,154,198))
            grad = image.crop((290,142,394,198))
            try:
                gradient = measure_paint(grad, plain, "gradient")
            except AssertionError as exc:
                gradient = str(exc)
            gpu = browser.new_browser_cdp_session().send("SystemInfo.getInfo")["gpu"]
            summary = (gpu["featureStatus"].get("rasterization"),gpu["auxAttributes"].get("glRenderer"))
            if summary not in seen:
                print("GPU", summary)
                seen.add(summary)
            print("RASTER", args, hex(shadow), dots, gradient, flush=True)
            browser.close()
