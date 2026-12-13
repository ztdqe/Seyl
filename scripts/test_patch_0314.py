"""Local Chromium regression: actual shell, actual link-routing.js; native IPC is mocked."""
from pathlib import Path
import os, json
from playwright.sync_api import sync_playwright
ROOT=Path(__file__).resolve().parents[1]
SHELL=(ROOT/'assets/shell.html').read_text('utf-8')
ROUTING=(ROOT/'assets/link-routing.js').read_text('utf-8')
with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.environ.get('CHROMIUM_PATH','/usr/bin/chromium'),args=['--no-sandbox'])
    p=browser.new_page(viewport={'width':1400,'height':900})
    p.set_default_timeout(2500)
    p.set_content(SHELL)
    p.evaluate('''() => {window.messages=[];window.ipc={postMessage:s=>messages.push(JSON.parse(s))};Object.assign(state,{sidebar:['quick','donate','settings','telegram'],sidebarHidden:false,lockEnabled:false,theme:'dark'});renderSide();}''')
    assert p.locator('#sidebar button').evaluate_all('(b)=>b.map(x=>x.title)')==['Быстрый доступ','Telegram-канал Z Browser','Поддержать разработку','Настройки']
    assert p.locator('#sidebar button').nth(1).evaluate("e=>e.classList.contains('bottom')")
    p.locator('#sidebar button[title="Telegram-канал Z Browser"]').click()
    assert p.evaluate('messages.some(m=>m.action==="telegram")')
    p.evaluate('''() => {let e=el('div');e.id='testSidebar';e.style.cssText='position:fixed;left:100px;top:140px;width:500px;z-index:100;background:#222';document.body.append(e);sidebarSettings(e);}''')
    row=p.locator('#testSidebar .sidebar-edit-row').filter(has_text='Telegram-канал Z Browser')
    assert row.locator('input').is_checked()
    row.locator('input').uncheck()
    assert p.evaluate('''() => {const a=JSON.parse(messages.filter(x=>x.action==='sidebar_set').at(-1).value);return !a.includes('telegram')&&a.includes('donate')}''')
    p.evaluate("state.sidebar=['quick','donate','settings'];renderSide()")
    assert p.locator('#sidebar button[title="Telegram-канал Z Browser"]').count()==0
    assert p.locator('#sidebar button[title="Поддержать разработку"]').count()==1
    p.evaluate("document.querySelector('#testSidebar').remove();state.sidebar=['quick','telegram','donate','settings'];renderSide();renderLinkPreview({rect:[200,200,600,400],pinned:false,host:'example.test'})")
    p.locator('#linkPreview').wait_for()
    p.locator('#previewPin').click()
    assert p.evaluate('messages.some(m=>m.action==="preview_pin")')
    p.evaluate("renderLinkPreview({rect:[200,200,600,400],pinned:true,host:'example.test'})")
    assert p.locator('#previewPin').get_attribute('aria-pressed')=='true'
    p.mouse.move(350,218);p.mouse.down();p.mouse.move(450,278,steps=6);p.mouse.up()
    rect=p.evaluate('previewRect')
    assert rect[:2]==[300,260],rect
    assert p.evaluate('messages.some(m=>m.action==="preview_geometry")')
    p.mouse.move(rect[0]+rect[2]-3,rect[1]+rect[3]-3);p.mouse.down();p.mouse.move(rect[0]+rect[2]+97,rect[1]+rect[3]+57,steps=5);p.mouse.up()
    new=p.evaluate('previewRect')
    assert new[2:] == [700,460],new
    p.locator('#previewTab').click();p.locator('#previewClose').click()
    assert p.evaluate('messages.some(m=>m.action==="preview_tab")&&messages.some(m=>m.action==="preview_close")')
    p.evaluate('renderLinkPreview(null)');assert p.locator('#linkPreview').is_hidden()
    # The existing page-translation command is not replaced; the new one opens a side panel.
    p.evaluate("state.private=false;document.querySelector('#translate').disabled=false;translateMenu()")
    p.get_by_role('menuitem',name='Открыть Google Translate').click()
    assert p.evaluate('messages.some(m=>m.action==="translator_open")')
    p.evaluate('translateMenu()');p.get_by_role('menuitem',name='Перевести страницу на русский').click()
    assert p.evaluate('messages.some(m=>m.action==="translate")')
    # Exercise actual UI tab reorder using its DOM with a mocked native bridge.
    p.evaluate('''()=>{let t=id=>({id,title:'Tab '+id,url:'https://example.test/'+id, sleeping:false,pinned:false,muted:false,audible:false});renderZ({...state,tabs:[t(1),t(2),t(3)],active:1,animations:'off',panel:'',shortcuts:[],history:[],bookmarks:[],sidebar:['telegram','donate','settings'],chatOpen:false,translatorOpen:false,preview:null,adEnabled:true,private:false})}''')
    assert p.locator('#tabs .tab').count()==3
    assert p.locator('#tabs .tab.active').get_attribute('data-id')=='1'
    p.locator('#tabs .tab[data-id="1"] .tabname').drag_to(p.locator('#tabs .tab[data-id="3"] .tabname'))
    assert p.evaluate("messages.some(m=>m.action==='reorder'&&m.id===1&&m.value==='3')")
    # Native context menu and actual Windows webviews cannot be exercised on Linux.
    p.close()
    q=browser.new_page()
    q.set_default_timeout(2500)
    q.set_content('''<a id="normal" href="https://example.test/article">Link</a><a id="download" href="https://example.test/file.zip" download>Download</a><a id="auth" href="https://accounts.example.test/login">Login</a><a id="named" href="https://example.test/other" target="authwin">Named</a><a id="hash" href="#anchor">Hash</a>''')
    q.evaluate('''()=>{window.messages=[];window.ipc={postMessage:s=>{const m=JSON.parse(s);messages.push(m);setTimeout(()=>window.zLinkAck(m[2]),0)}}}''')
    q.add_script_tag(content=ROUTING)
    # Observe default prevention after the router, and keep excluded clicks in the local test document.
    q.evaluate('''()=>{window.clicks=[];window.addEventListener('click',e=>{clicks.push([e.target.id,e.defaultPrevented]);e.preventDefault()});window.addEventListener('auxclick',e=>e.preventDefault())}''')
    for key,mode in [('Alt','preview'),('Control','background'),('Shift','window')]:
        q.locator('#normal').click(modifiers=[key]);assert q.evaluate('messages.at(-1)[0]')==mode
    q.locator('#normal').click();assert q.evaluate('clicks.at(-1)[1]') is False
    old=q.evaluate('messages.length')
    for ident in ['download','auth','named','hash']:
        q.locator('#'+ident).click(modifiers=['Alt']);assert q.evaluate('clicks.at(-1)[1]') is False
    q.locator('#normal').click(modifiers=['Alt','Control']);assert q.evaluate('messages.length')==old
    q.evaluate("document.querySelector('#normal').click()") # synthetic activation cannot route
    assert q.evaluate('messages.length')==old
    browser.close()
print('Patch tests passed: Telegram ordering/visibility/IPC, preview drag/resize/pin/close, existing translation, tabs rendering and drag/reorder IPC, trusted Alt/Ctrl/Shift link routing and exclusions.')
