"""Run with python -X utf8 scripts/test-hub-v2.py. No real desktop/config."""
from pathlib import Path
from playwright.sync_api import sync_playwright
import json, re

root = Path(__file__).resolve().parents[1]
read = lambda path: (root / path).read_text(encoding='utf-8')
html = (read('ui/hub.html').replace('__DESIGN_TOKENS__', read('ui/design-tokens.css'))
        .replace('__ICONS_SVG__', read('ui/icons.svg'))
        .replace('<script src="i18n.js"></script>', '<script>'+read('ui/i18n.js')+'</script>'))
native = read('crates/app/src/app/hub.rs')
branch = native.split('Some(action @ ("autoOrganizeEverything" | "autoSortApps"))')[1].split('Some("folderPortal")')[0]
assert 'result.get("error").is_some()' in branch
error_key = re.search(r'i18n::text\("([^"]+)"\),\s*true', branch)[1]
success_key = re.search(r'i18n::format\(\s*"([^"]+)"', branch)[1]
assert 'Ctrl+Z' not in branch
mock = '''<script>
window.chrome ||= {};
window.messages=[];
const bridge=window.chrome.webview=new EventTarget();
bridge.postMessage=m=>messages.push(m);
window.emit=data=>bridge.dispatchEvent(new MessageEvent('message',{data}));
window.PECOFENCE_MODE='hub';
window.PECOFENCE_LOCALE=PAYLOAD;
</script>'''
checks, failures = 0, []
def check(ok, label):
    global checks
    checks += 1
    if not ok:
        failures.append((case,label))
        print('FAIL', case, label)

def run(browser, lang, theme, w, h):
    catalog = {} if lang == 'zh-CN' else json.loads(read('locales/'+lang+'.json'))
    payload = json.dumps(dict(locale=lang,translations=catalog)).replace('<','\\u003c')
    page = browser.new_page(viewport={'width':w,'height':h},locale=lang,offline=True,
                            reduced_motion='reduce' if w == 320 else 'no-preference')
    page.set_default_timeout(2800)
    errors=[]
    page.on('pageerror',lambda e: errors.append(str(e)))
    page.set_content(html.replace('<!-- PECOFENCE_LOCALE -->',mock.replace('PAYLOAD',payload)))
    loc, key = page.locator, page.keyboard.press
    send = lambda m: page.evaluate('m=>emit(m)',m)
    def expect(msg):
        actual = page.evaluate('messages.splice(0).filter(m=>m.type!=="drawn")')
        check(actual == ([msg] if msg else []), f'{msg} got {actual}')
    def click(selector, name, **extra):
        loc(selector).click()
        expect(dict(type='action',name=name,**extra))
    def layout():
        check(page.evaluate('''() => ['hub','scroller','tiles','controls','fences'].every(id=>{
            const el=document.getElementById(id); return el.scrollWidth<=el.clientWidth+1;
        }) && document.querySelector('footer').getBoundingClientRect().bottom<=innerHeight'''), 'no clipping')
    expect({'type':'ready'})
    state=dict(type='state',themeMode=theme,accent='#38abec',shortcut='Ctrl+Alt+H',desktopShortcut=True,
        settings=dict(theme='followAppMode',quickHide=dict(enabled=True),inboxFence=False,
                      rollUp=dict(hoverPeek=True),spacePreview=True,autostart=False,autoSaveLayout=True,
                      tools=dict(enabled=True,dialogJump=True),perDesktopFences=True,iconTint=False),
        rules={'keepUpdated':True},boxes=[],snapshotCount=3,latest=dict(id='snapshot-3',ts=1761100000),
        fences=[dict(id='a',title='Đồ án <b>demo</b>',kind='group',count=9),
                dict(id='b',title='Desk',kind='loose',count=3),dict(id='c',title='X'*200,kind='portal',count=None),
                dict(id='d',title='Notes',kind='tool',count=None),dict(id='e',title='Recent',kind='smart',count=None)])
    send(state)
    page.wait_for_selector('html.ready.shown')
    check(page.evaluate('messages.some(m=>m.type==="drawn")'),'drawn')
    check(loc('html').evaluate('el=>el.classList.contains("light")')==(theme=='light'),'theme')
    check([loc('#'+i).text_content() for i in ('percent','grouped','loose','total')]==['75%','9','3','5'],'stats')
    check(loc('#pin').get_attribute('aria-pressed')=='true','pinned indicator')
    layout()
    if w == 420:
        page.screenshot(path=str(root/f'target/hub-{lang}.png'))
    for name in ['autoOrganizeEverything','autoSortApps']:
        for err in [True,False]:
            click(f'#tiles [data-action="{name}"]',name)
            source = error_key if err else success_key
            txt = (source if lang=='zh-CN' else catalog[source]).replace('{0}','7').replace('{1}','2').replace('{2}','1')
            send(dict(type='toast',error=err,text=txt))
            send(state)
            check(loc('#toast.show').text_content()==txt and ('error' in loc('#toast').get_attribute('class'))==err,'toast '+name)
            check('Ctrl+Z' not in txt and any(s in txt.lower() for s in ['快照','snapshot','bố cục']), 'snapshot copy')
    for name in ['oneClickOrganize','quickScreenshot','saveSnapshot']:
        click(f'#overview [data-action="{name}"]',name)
    loc('#restore').click()
    check(loc('#cancel').evaluate('el=>el===document.activeElement'),'safe default')
    key('Escape')
    expect(None)
    loc('#restore').click()
    key('Alt+3')
    check(loc('#overview').is_visible(),'modal blocks navigation')
    key('Escape')
    key('Alt+1')
    loc('#restore').click()
    click('#accept','restoreSnapshot',id='snapshot-3')
    key('Control+k')
    check(loc('#find').evaluate('el=>el===document.activeElement'),'focus search')
    loc('#find').fill('do an')
    check(loc('.fence:visible').count()==1 and loc('#fences b').count()==0,'accent search + literal title')
    click('.fence:visible','fenceOptions',id='a')
    loc('#find').fill('zzzzz999')
    check(loc('#empty').is_visible(),'empty search')
    key('Escape')
    expect(None)
    key('Alt+2')
    layout()
    key('Alt+3')
    layout()
    check(loc('[data-row]').count()==24, 'all 24 controls')
    check('Ctrl+Z' not in loc('#controls').text_content(),'no undo claim')
    if lang!='zh-CN':
        check(not re.search('[\u3400-\u9fff]',loc('#hub').text_content()),'translated copy')
    for path in ['quickHide.enabled','rollUp.hoverPeek','tools.enabled','tools.dialogJump','rules.keepUpdated','spacePreview']:
        check(loc(f'[data-feature="{path}"]').get_attribute('aria-checked')=='true',path+' initial')
    loc('[data-info="quickHide.enabled"]').click()
    toggle=loc('[data-feature="quickHide.enabled"]')
    toggle.click()
    expect(dict(type='toggle',feature='quickHide.enabled'))
    state['settings']['quickHide']['enabled']=False
    send(state)
    check(toggle.get_attribute('aria-checked')=='false' and toggle.evaluate('el=>el===document.activeElement'),'ack focus')
    check(loc('[data-info="quickHide.enabled"]').get_attribute('aria-expanded')=='true','drawer survives ack')
    loc('#theme').select_option('dark')
    expect(dict(type='value',feature='theme',value='dark'))
    key('Alt+1')
    state.update(latest=None,boxes=[dict(slot=0,locked=True),dict(slot=3,locked=False)])
    send(state)
    check(loc('#restore').is_disabled() and loc('#security').get_attribute('data-status')=='open','vault/restore status')
    loc('#security').click()
    check(loc('#vaultToggle').is_disabled(),'no default vault')
    for slot,locked in [(0,True),(3,False)]:
        loc('#vaultPick').select_option(str(slot))
        click('#vaultToggle','vaultToggle',slot=slot,locked=locked)
    state.update(boxes=[dict(slot=0,locked=True)],fences=[])
    send(state)
    check(loc('#vaultToggle').is_disabled() and loc('#security').get_attribute('data-status')=='locked','removed vault cleared')
    check(loc('#percent').text_content()=='—','empty stats')
    loc('#keys').click()
    key('Escape')
    expect(None)
    for shortcut,name in [('Control+p','openPeek'),('Control+,','openSettings')]:
        key(shortcut)
        expect(dict(type='action',name=name))
    for selector,name in [('#pin','desktopShortcut'),('#openSettings','openSettings'),('#openPeek','openPeek')]:
        click(selector,name)
    key('F5')
    expect(dict(type='refresh'))
    loc('#close').click()
    expect(dict(type='close'))
    check(not errors,'page errors '+str(errors))
    page.close()

with sync_playwright() as p, p.chromium.launch(channel='msedge', headless=True) as browser:
    print('Edge',browser.version)
    for lang in ['vi','en','zh-CN']:
        for theme,w,h in [('dark',420,720),('light',320,420)]:
            case=f'{lang} {theme} {w}x{h}'
            run(browser,lang,theme,w,h)
            print(case,'complete')
print(f'{checks} checks, {len(failures)} failures')
raise SystemExit(bool(failures))
