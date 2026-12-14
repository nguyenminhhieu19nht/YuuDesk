"""Test the embedded Settings → Layout Studio flow against a mock WebView2 bridge."""
import os
import subprocess
from pathlib import Path
from playwright.sync_api import sync_playwright, expect

ROOT = Path(__file__).resolve().parents[1]
BASE = {'format': 'yuudesk.layout/1', 'revision': 'test', 'screens': [
    {'id': 's0', 'width': 1440, 'height': 900, 'fences': [
        {'id': 'f0', 'title': 'Công việc', 'x': 32, 'y': 32, 'width': 400, 'height': 435, 'locked': False, 'count': 12},
        {'id': 'f1', 'title': 'Hình ảnh', 'x': 456, 'y': 32, 'width': 510, 'height': 290, 'locked': False, 'count': 9},
        {'id': 'f2', 'title': 'Vault', 'x': 1090, 'y': 32, 'width': 320, 'height': 230, 'locked': True, 'count': 0},
        {'id': 'f3', 'title': 'Giải trí', 'x': 456, 'y': 346, 'width': 360, 'height': 216, 'locked': False, 'count': 6},
        {'id': 'f4', 'title': 'Tải về', 'x': 32, 'y': 491, 'width': 400, 'height': 216, 'locked': False, 'count': 4},
    ]}, {'id': 's1', 'width': 1024, 'height': 768, 'fences': []}]}


def test(page, url):
    errors = []
    page.on('pageerror', lambda error: errors.append(str(error)))
    page.set_default_timeout(6000)
    page.goto(url + '/preview?language=vi&mode=light&style=liquidGlass')
    page.locator('a[data-page="fences"]').click()
    page.locator('#studioLaunch').click()
    assert page.evaluate('testMessages.at(-1).op') == 'load'
    page.evaluate('base => testHost({type:"studio",result:{base,gap:12}})', BASE)
    expect(page.locator('.ysTile')).to_have_count(5)
    expect(page.locator('#ysApply')).to_be_disabled()
    page.locator('.ysTile').first.press('ArrowRight')
    expect(page.locator('[data-edge=x]')).to_have_value('33')
    expect(page.locator('#ysApply')).to_be_enabled()
    if os.environ.get('STUDIO_SCREENSHOT'):
        page.locator('#ydStudio').screenshot(path=os.environ['STUDIO_SCREENSHOT'])
    page.locator('[data-edge=x]').fill('120')
    page.locator('[data-edge=x]').press('Tab')
    expect(page.locator('.ysTile.conflict b')).to_have_text(['Công việc', 'Hình ảnh', 'Giải trí'])
    expect(page.locator('#ysApply')).to_be_disabled()
    page.locator('#ysUndo').click()
    page.locator('#ysCompare').click()
    expect(page.locator('[data-edge=x]')).to_have_value('32')
    page.locator('#ysCompare').click()
    page.locator('#ysLock').check()
    expect(page.locator('[data-edge=x]')).to_be_disabled()
    page.locator('#ysPlan').click()
    assert page.evaluate('testMessages.at(-1).pins') == ['f0']
    page.evaluate('base => testHost({type:"studio",result:{base,plan:structuredClone(base)}})', BASE)
    page.locator('#ysScreen').select_option('s1')
    expect(page.locator('#ysMap')).to_be_hidden()
    page.locator('#ysScreen').select_option('s0')
    page.locator('#ysPin').select_option('f2')
    expect(page.locator('#ysLock')).to_be_disabled()
    page.locator('#ysPin').select_option('f3')
    page.locator('.ysTile').nth(3).press('Shift+ArrowDown')
    page.locator('#ysApply').click()
    assert page.evaluate('testMessages.at(-1).plan.screens[0].fences[3].y') == 356
    page.evaluate('testHost({type:"studio",result:{error:"stale"}})')
    expect(page.locator('#ysMessage')).to_contain_text('Desktop')
    page.locator('#ysClose').click()
    expect(page.locator('#ydStudio')).to_have_count(0)
    assert not errors, errors
    print('PASS Studio: pin, geometry, collision, undo, compare, screen selection, stale rejection')


if __name__ == '__main__':
    with subprocess.Popen(['node', 'scripts/test-settings-ui.mjs'], cwd=ROOT,
                          env={**os.environ, 'PECOFENCE_UI_TEST_PORT': '0'},
                          stdout=subprocess.PIPE, text=True) as server:
        try:
            url = server.stdout.readline().split()[-1]
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='chrome')
                test(browser.new_page(viewport={'width': 1220, 'height': 900}), url)
                browser.close()
        finally:
            server.terminate()
