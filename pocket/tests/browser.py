"""Run with Python, Playwright and a local Chrome installation. No external network."""
import base64
import gzip
import json
import threading
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from playwright.sync_api import sync_playwright, expect


class Static(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=Path(__file__).resolve().parents[1], **kwargs)

    def do_GET(self):
        if not self.path.startswith('/nested/YuuDesk/'):
            return self.send_error(404)
        self.path = self.path.removeprefix('/nested/YuuDesk')
        super().do_GET()

    def log_message(self, *args):
        pass


def encode(data):
    return base64.urlsafe_b64encode(gzip.compress(data)).decode().rstrip('=')


def test_invalid_inputs():
    plan = {'format': 'yuudesk.layout/1', 'revision': 'stable', 'screens': [
        {'id': 's0', 'width': 320, 'height': 240, 'fences': [
            {'id': 'f0', 'title': ' 你好 ', 'x': 1, 'y': 2, 'width': 319, 'height': 36,
             'locked': False, 'count': 0},
            {'id': 'f1', 'title': '', 'x': 20, 'y': 10, 'width': 64, 'height': 200,
             'locked': True, 'count': 24}]},
        {'id': 'screen-with-no-fences', 'width': 1, 'height': 1, 'fences': []}]}
    valid = encode(json.dumps(plan, ensure_ascii=False).encode())
    corrupted = base64.urlsafe_b64encode(b'not gzip').decode().rstrip('=')
    invalid_json = encode(b'{ "not": "a layout" }')
    too_large = encode(b' ' * (1024 * 1024 + 1))

    with ThreadingHTTPServer(('127.0.0.1', 0), Static) as server, sync_playwright() as pw:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        browser = pw.chromium.launch(channel='chrome')
        try:
            url = f'http://127.0.0.1:{server.server_port}/nested/YuuDesk/'
            page = browser.new_page()
            page.set_default_timeout(4000)
            for code, should_import in [(valid, True), (corrupted, False), (invalid_json, False),
                                        (too_large, False), (valid + '=', False), ('YWJj', False)]:
                page.goto(url + 'index.html#layout=' + code)
                if should_import:
                    expect(page.locator('#source')).to_have_text('Imported')
                    expect(page.locator('.row bdi').first).to_have_text(' 你好 ')
                    expect(page.locator('#width')).to_have_value('319')
                else:
                    # A malformed same-page link must not erase an existing workspace.
                    expect(page.locator('#toast')).to_contain_text('Invalid')
                    expect(page.locator('#source')).to_have_text('Imported')
                    expect(page.locator('#width')).to_have_value('319')
                assert '#' not in page.url
            page.goto(url)
            page.set_input_files('#file', {'name': 'bad.json', 'mimeType': 'application/json', 'buffer': b'{}'})
            expect(page.locator('#source')).to_have_text('Demo')
            page.goto(url)
            page.locator('#export').click()
            expect(page.locator('#warning')).to_be_empty()
        finally:
            browser.close()
            server.shutdown()
    print('PASS strict JSON, empty displays, zero counts, edge bounds, malformed QR/file rejection')


def drag(page, selector, dx, dy):
    box = page.locator(selector).first.bounding_box()
    x, y = box['x'] + box['width'] / 2, box['y'] + box['height'] / 2
    page.mouse.move(x, y)
    page.mouse.down()
    page.mouse.move(x + dx, y + dy, steps=4)
    page.mouse.up()


def test(browser, url):
    errors = []
    ctx = browser.new_context(viewport={'width': 390, 'height': 844}, is_mobile=True, has_touch=True,
                              permissions=['clipboard-write', 'clipboard-read'], locale='en-US')
    page = ctx.new_page()
    page.set_default_timeout(4500)
    page.on('pageerror', lambda error: errors.append(str(error)))
    page.on('request', lambda request: errors.append(request.url) if not request.url.startswith(url) else None)
    page.goto(url)
    page.wait_for_function('navigator.serviceWorker.controller !== null')
    expect(page.locator('.tile')).to_have_count(4)
    for lang, name in [('vi', 'Màn hình 1'), ('zh-CN', '显示器 1'), ('en', 'Display 1')]:
        page.select_option('#language', lang)
        expect(page.locator('h1')).to_have_text(name)
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    page.tap('#presets')
    page.tap('[data-preset="columns"]')
    expect(page.locator('#x')).not_to_have_value('80')
    page.tap('#undo')
    expect(page.locator('#x')).to_have_value('80')
    page.tap('#redo')
    page.tap('#undo')
    page.tap('.row:last-child')
    expect(page.locator('#x')).to_be_disabled()
    page.tap('#help')
    expect(page.locator('#guide')).to_be_visible()
    page.tap('#close')
    print('PASS mobile demo, languages, preset, history, locked, guide')

    title = '工具 · Hồ sơ <img src=a>'
    plan = {'format': 'yuudesk.layout/1', 'revision': 'opaque 🔒', 'screens': [
        {'id': 's0', 'width': 1920, 'height': 1080, 'fences': [
            {'id': 'f0', 'title': title, 'x': 80, 'y': 80, 'width': 512, 'height': 400, 'locked': False, 'count': 8},
            {'id': 'f1', 'title': 'Fixed', 'x': 800, 'y': 80, 'width': 512, 'height': 400, 'locked': True, 'count': 1}]},
        {'id': 's1', 'width': 1280, 'height': 720, 'fences': []}]}
    raw = json.dumps(plan, ensure_ascii=False).encode()
    ctx.set_offline(True)
    page.goto(url + 'index.html#layout=' + encode(raw))
    expect(page.locator('#source')).to_have_text('Imported')
    assert '#' not in page.url
    expect(page.locator('.row bdi').first).to_have_text(title)
    page.select_option('#screen', '1')
    expect(page.locator('#empty')).to_be_visible()
    page.select_option('#screen', '0')
    page.set_viewport_size({'width': 1280, 'height': 900})
    drag(page, '.tile', 55, 30)
    x = int(page.input_value('#x'))
    assert x != 80 and x % 16 == 0
    drag(page, '.handle', 60, 20)
    assert int(page.input_value('#width')) > 512
    page.click('#undo')
    expect(page.locator('#width')).to_have_value('512')
    page.click('[data-label=center]')
    expect(page.locator('#check')).to_contain_text('Overlapping')
    page.click('#export')
    expect(page.locator('#sheet')).not_to_be_visible()
    page.click('[data-label=left]')
    page.fill('#height', '12')
    page.press('#height', 'Enter')
    expect(page.locator('#height')).to_have_value('36')
    print('PASS offline subpath, QR, empty screen, drag, snap, resize, align, overlap, minimum')

    page.click('#export')
    page.click('#copy')
    expect(page.locator('#result')).to_contain_text('copied')
    code = page.evaluate('navigator.clipboard.readText()')
    assert code.startswith('YD1:') and '=' not in code
    decoded = json.loads(gzip.decompress(base64.urlsafe_b64decode(code[4:] + '===')))
    with page.expect_download() as saved:
        page.click('#download')
    updated = json.loads(saved.value.path().read_bytes())
    plan['screens'][0]['fences'][0].update(x=0, height=36, y=int(page.input_value('#y')))
    assert updated == decoded == plan
    page.click('#close')
    page.reload()
    expect(page.locator('#source')).to_have_text('Demo')
    page.set_input_files('#file', saved.value.path())
    expect(page.locator('#source')).to_have_text('Imported')
    expect(page.locator('#height')).to_have_value('36')
    page.evaluate('code => location.hash = "layout=" + code', encode(raw + b' ' * 1048576))
    expect(page.locator('#toast')).to_contain_text('Invalid')
    assert '#' not in page.url
    expect(page.locator('#height')).to_have_value('36')
    assert not errors, errors
    ctx.close()
    print('PASS clipboard gzip, JSON file round-trip, metadata invariants, 1 MiB decompression limit')


if __name__ == '__main__':
    with ThreadingHTTPServer(('127.0.0.1', 0), Static) as server, sync_playwright() as pw:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            test(pw.chromium.launch(channel='chrome'), f'http://127.0.0.1:{server.server_port}/nested/YuuDesk/')
        finally:
            server.shutdown()
    test_invalid_inputs()
