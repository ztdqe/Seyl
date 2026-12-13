"""Chromium checks for R2; the native bridge is simulated, Windows is not tested."""
from pathlib import Path
import os
from playwright.sync_api import sync_playwright
root=Path(__file__).resolve().parents[1]
router=(root/'assets/link-routing.js').read_text('utf-8')
shell=(root/'assets/shell.html').read_text('utf-8')
with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.environ.get('CHROMIUM_PATH','/usr/bin/chromium'),args=['--no-sandbox'])
    p=browser.new_page(viewport={'width':1400,'height':900})
    p.set_content(shell)
    p.evaluate('''()=>{window.messages=[];window.ipc={postMessage:s=>messages.push(JSON.parse(s))};let t={id:1,title:'Example',url:'https://example.test/',sleeping:false,pinned:false,muted:false,audible:false};renderZ({...state,tabs:[t],active:1,theme:'dark',animations:'off',panel:'',shortcuts:[],history:[],bookmarks:[],sidebar:[],chatOpen:false,translatorOpen:true,preview:null,adEnabled:true,private:false})}''')
    close=p.locator('#chatClose');r=close.bounding_box();assert r['width']>=32 and r['height']>=32,r
    assert p.locator('#chatBar').bounding_box()['y']==108
    assert close.get_attribute('aria-label')=='Закрыть Google Translate'
    close.hover();assert close.evaluate('e=>getComputedStyle(e).backgroundColor')=='rgb(183, 53, 53)'
    close.click();assert p.evaluate('messages.some(m=>m.action==="translator_close")')
    p.evaluate('renderZ({...state,chatOpen:true,translatorOpen:false})');assert p.locator('#chatBar').bounding_box()['y']==93
    p.close()
    q=browser.new_page(accept_downloads=True)
    q.set_content('''<a id="normal" href="https://example.test/article" target="_blank">Link</a> <a id="custom" href="https://example.test/other" target="_blank" onclick="window.siteCalls++">Site-controlled link</a> <a id="file" download href="https://example.test/file.zip">Download</a> <a id="auth" href="https://accounts.example.test/login">Login</a>''')
    q.evaluate('''()=>{window.siteCalls=0;window.messages=[];window.events=[];window.ipc={postMessage:s=>messages.push(JSON.parse(s))};}''')
    q.add_script_tag(content=router)
    # Site's own handlers would stop propagation or create an active popup.
    q.evaluate('''()=>{document.querySelector('#custom').addEventListener('auxclick',e=>{window.siteCalls++;e.preventDefault();e.stopPropagation();window.open(e.currentTarget.href,'_blank')});document.addEventListener('click',e=>{events.push(e.target.id);e.preventDefault();e.stopPropagation()},true);document.addEventListener('auxclick',e=>{events.push(e.target.id);if(e.target.id!=='custom')e.preventDefault()},true)}''')
    downloads=[];popups=[];q.on('download',lambda d:downloads.append(d));q.on('popup',lambda p:popups.append(p))
    q.locator('#normal').click(modifiers=['Alt']);assert q.evaluate('messages.at(-1)[0]')=='preview'
    q.locator('#custom').click(modifiers=['Alt']);assert q.evaluate('messages.at(-1)[0]')=='preview'
    q.locator('#custom').click(button='middle');assert q.evaluate('messages.at(-1)[0]')=='background'
    q.locator('#normal').click(button='middle');assert q.evaluate('messages.at(-1)[0]')=='background'
    assert q.evaluate('messages.length')==4
    assert q.evaluate('siteCalls')==0
    assert q.evaluate('events.length')==0
    # No ACK on purpose: ensure timeout cannot open an active popup or navigate.
    q.wait_for_timeout(1450);assert not downloads and not popups and q.url=='about:blank'
    for id in ['file','auth']:
        q.locator('#'+id).click(modifiers=['Alt'])
    q.locator('#normal').click();assert q.evaluate('events')==['file','auth','normal']
    assert q.evaluate('messages.length')==4
    # Native default action is not masked by a site handler on this page.
    raw=browser.new_page(accept_downloads=True)
    raw.set_content('<a id="a" href="https://example.test/article" target="_blank">Article</a>')
    raw.evaluate('window.messages=[];window.ipc={postMessage:s=>messages.push(JSON.parse(s))}')
    raw.add_script_tag(content=router)
    native=[];raw.on('download',lambda d:native.append('download'));raw.on('popup',lambda p:native.append('popup'))
    raw.locator('#a').click(modifiers=['Alt']);raw.locator('#a').click(button='middle')
    raw.wait_for_timeout(1450)
    assert raw.evaluate('messages.map(m=>m[0])')==['preview','background']
    assert not native and raw.url=='about:blank',native
    browser.close()
print('R2 tests passed: 32px translator close, hover, command, unchanged ChatGPT bar; trusted early Alt/middle including custom links, no duplicate, no downloads or popup on missing ACK, preserved exclusions.')
