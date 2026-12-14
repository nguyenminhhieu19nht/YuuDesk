#!/usr/bin/env python3
"""Offline Edge browser regression tests for ui/preview.html.

The in-memory WebView2 bridge below mirrors preview.rs' acknowledged, bounded chunks and
the native save response. It deliberately offers no file paths or filesystem capabilities.
Requires Python packages ``playwright`` and ``Pillow``, plus Microsoft Edge.
"""

from __future__ import annotations

import base64
import io
import json
import random
from pathlib import Path

from PIL import Image, ImageDraw
from playwright.sync_api import expect, sync_playwright


ROOT = Path(__file__).resolve().parents[1]
CHUNK = 384 * 1024
SESSION = "preview-browser-test-session"
IMAGE_NAME = "preview-test.png"


def document(locale: str) -> str:
    """Build the same self-contained document settings_host sends to WebView2."""
    html = (ROOT / "ui/preview.html").read_text(encoding="utf-8")
    tokens = (ROOT / "ui/design-tokens.css").read_text(encoding="utf-8")
    i18n = (ROOT / "ui/i18n.js").read_text(encoding="utf-8")
    translations = {}
    if locale != "zh-CN":
        translations = json.loads((ROOT / f"locales/{locale}.json").read_text(encoding="utf-8"))
    payload = json.dumps({"locale": locale, "translations": translations}, ensure_ascii=False)
    payload = payload.replace("<", r"\u003c")
    return (
        html.replace("__DESIGN_TOKENS__", tokens)
        .replace("<!-- PECOFENCE_LOCALE -->", f"<script>window.PECOFENCE_LOCALE={payload}</script>")
        .replace('<script src="i18n.js"></script>', f"<script>{i18n}</script>")
    )


def png_quadrants() -> bytes:
    image = Image.new("RGBA", (120, 80), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, 59, 39), fill=(245, 20, 20, 255))
    draw.rectangle((60, 0, 119, 39), fill=(20, 220, 20, 255))
    draw.rectangle((0, 40, 59, 79), fill=(20, 30, 245, 255))
    out = io.BytesIO()
    image.save(out, format="PNG")
    return out.getvalue()


def png_noise() -> bytes:
    rng = random.Random(20261214)
    image = Image.frombytes("RGB", (640, 360), rng.randbytes(640 * 360 * 3))
    out = io.BytesIO()
    image.save(out, format="PNG", compress_level=1)
    return out.getvalue()


def b64_chunks(data: bytes) -> list[str]:
    return [base64.b64encode(data[i : i + CHUNK]).decode("ascii") for i in range(0, len(data), CHUNK)]


def install_localized_bridge(page, source: bytes, locale: str, *, light: bool) -> None:
    chunks = b64_chunks(source)
    page.evaluate(
        """({size,chunks,light,name,session}) => {
          window.__bridge={sent:[],incomingChunks:0,maxIncoming:0,output:[],errors:[]};
          let receive;
          window.chrome.webview={
            addEventListener(type,listener){if(type==='message')receive=listener;},
            postMessage(message){
              const bridge=window.__bridge,wire=JSON.stringify(message);bridge.sent.push(message);
              if(wire.length>800000)bridge.errors.push('oversize WebView message');
              const deliver=data=>setTimeout(()=>receive?.({data}),0);
              if(message.type==='ready')deliver({type:'preview',session,name,light,accent:'#609cff',openable:true,
                meta:[['类型','PNG'],['大小','test image']],image:{mime:'image/png',size}});
              else if(message.session!==session)bridge.errors.push('wrong/missing session');
              else if(message.type==='readImage'){
                const data=chunks.shift();if(data==null){bridge.errors.push('image requested beyond EOF');return;}
                bridge.incomingChunks++;bridge.maxIncoming=Math.max(bridge.maxIncoming,data.length);deliver({type:'imageChunk',data});
              }else if(message.type==='export'){
                if(Object.hasOwn(message,'path'))bridge.errors.push('page supplied a path');
                if(message.offset===0)bridge.output.push({mime:message.mime,size:message.size,parts:[]});
                const current=bridge.output.at(-1);
                if(!current||current.mime!==message.mime||current.size!==message.size||
                   current.parts.reduce((n,s)=>n+atob(s).length,0)!==message.offset){bridge.errors.push('out-of-order or changed export chunk');return;}
                current.parts.push(message.data);const offset=message.offset+atob(message.data).length;
                deliver(offset===message.size
                  ?{type:'exportResult',status:bridge.result || 'saved',name:'preview-test - Edit.'+({'image/jpeg':'jpg','image/png':'png','image/webp':'webp'}[message.mime])}
                  :{type:'exportNext',offset});
              }
            }
          };
        }""",
        {"size": len(source), "chunks": chunks, "light": light, "name": IMAGE_NAME, "session": SESSION},
    )
    page.set_content(document(locale))


def exported(page, index: int = -1) -> tuple[str, bytes]:
    record = page.evaluate("i => window.__bridge.output.at(i)", index)
    assert record, "the WebView bridge did not receive encoded image bytes"
    data = b"".join(base64.b64decode(part, validate=True) for part in record["parts"])
    assert len(data) == record["size"]
    return record["mime"], data


def save_copy(page, locale: str, fmt: str, *, width: int | None = None) -> tuple[str, bytes]:
    if page.locator("#output").is_hidden():
        page.locator('[data-panel="output"]').click()
    page.locator(f'[data-format="{fmt}"]').click()
    if width is not None:
        page.locator("#width").fill(str(width))
    page.evaluate("window.__bridge.output=[]")
    page.locator("#save").click()
    saved = {
        "en": "Copy saved:",
        "vi": "Đã lưu bản sao:",
        "zh-CN": "已保存副本：",
    }[locale]
    expect(page.locator("#status")).to_contain_text(saved, timeout=10000)
    return exported(page)


def pixel(image: Image.Image, x: int, y: int) -> tuple[int, int, int, int]:
    rgba = image.convert("RGBA")
    return rgba.getpixel((x, y))


def test_editor(browser, locale: str, *, light: bool) -> None:
    source = png_quadrants()
    with browser.new_context(offline=True, viewport={"width": 900, "height": 660}) as context:
        page = context.new_page()
        page_errors: list[str] = []
        requests: list[str] = []
        page.on("pageerror", lambda error: page_errors.append(str(error)))
        page.on("request", lambda request: requests.append(request.url) if not request.url.startswith('blob:') else None)
        install_localized_bridge(page, source, locale, light=light)
        expect(page.locator("#edit")).to_be_visible(timeout=10000)
        assert page.locator("#name").inner_text() == IMAGE_NAME
        assert page.locator("#open").is_enabled()
        assert page.locator("#adjust").is_hidden()
        assert page.locator("#frame").is_visible()

        # Presets and keyboard undo/redo operate on edit state, not full pixel snapshots.
        page.locator("#edit").click()
        page.locator("#looks button").nth(1).click()
        expect(page.locator("#saturation")).to_have_value("36")
        page.keyboard.press("Control+z")
        expect(page.locator("#saturation")).to_have_value("0")
        page.keyboard.press("Control+y")
        expect(page.locator("#saturation")).to_have_value("36")
        page.locator("#clearTone").click()
        expect(page.locator("#saturation")).to_have_value("0")

        # A centered square crop has deterministic source-pixel corners; the original alpha
        # quadrant remains transparent in PNG/WebP and becomes white only in JPEG.
        page.locator('[data-panel="crop"]').click()
        page.locator("#ratios button").nth(1).click()
        expect(page.locator("#selection")).to_contain_text("80 × 80")
        mime, png = save_copy(page, locale, "png")
        assert mime == "image/png"
        image = Image.open(io.BytesIO(png))
        assert image.size == (80, 80)
        assert pixel(image, 4, 4)[0] > 220 and pixel(image, 4, 4)[1] < 50
        assert pixel(image, 76, 4)[1] > 180 and pixel(image, 76, 4)[0] < 60
        assert pixel(image, 4, 76)[2] > 180 and pixel(image, 4, 76)[0] < 60
        assert pixel(image, 76, 76)[3] == 0

        # Undo/redo retains the crop, rotate-right remaps all four quadrants, and width entry
        # keeps the output aspect ratio. These assertions catch coordinate-space regressions.
        page.keyboard.press("Control+z")
        expect(page.locator("#selection")).to_contain_text("120 × 80")
        page.keyboard.press("Control+y")
        page.locator('[data-panel="crop"]').click()
        page.locator("#uncrop").click()
        page.locator("#right").click()
        page.locator('[data-panel="output"]').click()
        expect(page.locator("#width")).to_have_value("80")
        expect(page.locator("#height")).to_have_value("120")
        mime, rotated_png = save_copy(page, locale, "png", width=40)
        assert mime == "image/png"
        rotated = Image.open(io.BytesIO(rotated_png))
        assert rotated.size == (40, 60)
        assert pixel(rotated, 5, 5)[2] > 170  # source bottom-left -> rotated top-left
        assert pixel(rotated, 35, 5)[0] > 200  # source top-left -> rotated top-right
        assert pixel(rotated, 5, 55)[3] == 0  # source bottom-right alpha survives
        assert pixel(rotated, 35, 55)[1] > 170  # source top-right -> rotated bottom-right

        # The JPEG matte must be opaque white; WebP is a real WebP with alpha retained.
        mime, jpeg = save_copy(page, locale, "jpeg", width=40)
        assert mime == "image/jpeg"
        jpeg_image = Image.open(io.BytesIO(jpeg))
        assert jpeg_image.format == "JPEG" and jpeg_image.size == (40, 60)
        assert min(jpeg_image.convert("RGB").getpixel((5, 55))) > 230
        mime, webp = save_copy(page, locale, "webp", width=40)
        assert mime == "image/webp"
        webp_image = Image.open(io.BytesIO(webp))
        assert webp_image.format == "WEBP" and webp_image.size == (40, 60)
        assert pixel(webp_image, 5, 55)[3] == 0

        # Keep the entered output size across panel changes and non-geometric edits.
        page.locator('[data-panel="crop"]').click()
        page.locator('#flipX').click()
        page.keyboard.press('Control+s')
        expect(page.locator('#width')).to_have_value('40')
        expect(page.locator('#height')).to_have_value('60')
        _, flipped = save_copy(page, locale, 'png')
        flipped_image = Image.open(io.BytesIO(flipped))
        assert pixel(flipped_image, 5, 5)[0] > 200
        assert pixel(flipped_image, 35, 55)[3] == 0

        # Resize limits reject impossible dimensions before asking the native host to save.
        page.locator("#width").fill("16385")
        expect(page.locator("#save")).to_be_disabled()
        page.locator("#width").fill("40")
        expect(page.locator("#save")).to_be_enabled()

        # Each export is a bounded sequence, tagged to this preview session. The page never
        # supplies a destination path; no network requests are made by the self-contained UI.
        bridge = page.evaluate("window.__bridge")
        assert not bridge["errors"], bridge["errors"]
        assert all("path" not in message for message in bridge["sent"])
        assert all(len(message.get("data", "")) <= ((CHUNK + 2) // 3) * 4 for message in bridge["sent"])
        assert requests == [], f"offline preview made requests: {requests}"
        assert not page_errors, page_errors
    print(f"PASS {locale}: crop, undo/redo, rotate/flip, dimensions, PNG/JPEG/WebP, offline bridge")


def test_multichunk(browser) -> None:
    source = png_noise()
    assert len(source) > CHUNK
    with browser.new_context(offline=True, viewport={"width": 900, "height": 660}) as context:
        page = context.new_page()
        install_localized_bridge(page, source, "en", light=False)
        expect(page.locator("#edit")).to_be_visible(timeout=10000)
        bridge = page.evaluate("window.__bridge")
        assert bridge["incomingChunks"] > 1, "source image did not exercise acknowledged chunks"
        assert bridge["maxIncoming"] <= ((CHUNK + 2) // 3) * 4
        page.locator("#edit").click()
        page.locator('[data-panel="output"]').click()
        page.evaluate("window.__bridge.output=[]")
        page.locator("#save").click()
        expect(page.locator("#status")).to_contain_text("Copy saved:", timeout=10000)
        mime, encoded = exported(page)
        assert mime == "image/png"
        assert len(page.evaluate("window.__bridge.output.at(-1).parts")) > 1
        assert Image.open(io.BytesIO(encoded)).size == (640, 360)
        bridge = page.evaluate("window.__bridge")
        assert not bridge["errors"], bridge["errors"]
    print(f"PASS en: {len(source):,}-byte source and multichunk PNG export")


def test_export_recovery(browser) -> None:
    with browser.new_context(offline=True, viewport={"width": 420, "height": 320}) as context:
        page = context.new_page()
        out = io.BytesIO()
        Image.new('RGB', (1024, 32), 'red').save(out, format='PNG')
        install_localized_bridge(page, out.getvalue(), 'en', light=False)
        page.click('#edit')
        page.click('#looks button:last-child')
        page.click('#export')
        page.fill('#width', '16384')
        expect(page.locator('#save')).to_be_enabled()
        page.click('[data-format=webp]')
        expect(page.locator('#save')).to_be_disabled()
        page.fill('#width', '16383')
        expect(page.locator('#save')).to_be_enabled()
        page.fill('#width', '512')
        for result, message in [('cancelled', 'Export cancelled'), ('error', 'Couldn’t save')]:
            page.evaluate('result => window.__bridge.result = result', result)
            page.click('#save')
            expect(page.locator('#status')).to_contain_text(message)
            page.click('#close')
            expect(page.locator('#discard')).to_be_visible()
            page.click('#cancel')
        page.evaluate('window.__bridge.result = "saved"')
        _, data = save_copy(page, 'en', 'png')
        output = Image.open(io.BytesIO(data))
        assert output.size == (512, 16)
        r, g, b, _ = pixel(output, 8, 8)
        assert r == g == b and 0 < r < 255
        assert not page.evaluate('window.__bridge.errors')
    print('PASS en: WebP edge limit, cancellation, failed save, retry and monochrome pixels')


def test_text_preview(browser) -> None:
    with browser.new_context(offline=True) as context:
        page = context.new_page()
        page.evaluate(
            """() => { let receive; window.chrome={webview:{
              addEventListener(type,fn){if(type==='message')receive=fn;},
              postMessage(message){if(message.type==='ready')setTimeout(()=>receive({data:{
                type:'preview',name:'note.txt',session:'text-session',openable:true,text:'<script>not executable</script>',code:true,meta:[]}}),0);}
            }}; }"""
        )
        page.set_content(document("vi"))
        expect(page.locator("#message")).to_contain_text("<script>not executable</script>")
        assert page.locator("#message").evaluate("el => el.querySelector('script') === null")
        assert page.locator("#edit").is_hidden()
        assert page.locator("#open").is_enabled()
    print("PASS vi: text-only preview remains inert and editable tools stay unavailable")


if __name__ == "__main__":
    with sync_playwright() as playwright:
        with playwright.chromium.launch(channel="msedge", headless=True) as browser:
            test_editor(browser, "en", light=False)
            test_editor(browser, "vi", light=True)
            test_editor(browser, "zh-CN", light=False)
            test_multichunk(browser)
            test_export_recovery(browser)
            test_text_preview(browser)
    print("All preview browser tests passed.")
