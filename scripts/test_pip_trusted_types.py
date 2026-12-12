"""Real Chromium DOM and Trusted Types regression; native PiP call is mocked."""
from pathlib import Path
import os
from playwright.sync_api import sync_playwright
ROOT=Path(__file__).resolve().parents[1]
JS=(ROOT/'assets/video-pip.js').read_text('utf-8')
MOCK='''Object.defineProperty(Document.prototype,'pictureInPictureEnabled',{get:()=>true,configurable:true});
for(const [k,v] of Object.entries({readyState:4,videoWidth:1280,videoHeight:720,paused:false}))Object.defineProperty(HTMLVideoElement.prototype,k,{get:()=>v,configurable:true});
HTMLVideoElement.prototype.requestPictureInPicture=async function(){window.pipCalls=(window.pipCalls||0)+1;window.pipGesture=navigator.userActivation.isActive;};'''
HTML='''<!doctype html><style>body{margin:0}.html5-video-player{position:relative;width:800px;height:450px;background:#111}video{width:800px;height:450px}.ytp-right-controls{position:absolute;bottom:0;right:0;height:40px;display:flex}.ytp-fullscreen-button{width:40px}</style><div class="html5-video-player"><video></video><div class="ytp-right-controls"><button class="ytp-fullscreen-button">Full</button></div></div>'''
with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.environ.get('CHROMIUM_PATH','/usr/bin/chromium'),args=['--no-sandbox'])
    page=browser.new_page(viewport={'width':1000,'height':650})
    # Synthetic local document: simulate YouTube host detection in the test only.
    page.set_content(HTML.replace('<!doctype html>', """<!doctype html><meta http-equiv="Content-Security-Policy" content="require-trusted-types-for 'script'; style-src 'unsafe-inline'">"""))
    fixture=JS.replace("/^https?:$/.test(location.protocol)","true").replace("location.hostname||''","'www.youtube.com'")
    page.evaluate(MOCK+fixture)
    assert page.evaluate('''() => {try{document.createElement('div').innerHTML='<b>test</b>';return false}catch(e){return e instanceof TypeError}}''')
    page.mouse.move(400,200)
    overlay=page.locator('z-video-control');overlay.wait_for(state='visible',timeout=5000)
    assert page.locator('.z-pip-player-button').count()==0
    assert page.locator('.ytp-right-controls button').count()==1
    assert page.evaluate("document.elementFromPoint(770,25)?.localName==='z-video-control'")
    page.mouse.click(770,25);assert page.evaluate('window.pipCalls===1 && window.pipGesture===true')
    page.evaluate("document.querySelector('.ytp-fullscreen-button').addEventListener('click',()=>document.querySelector('.html5-video-player').requestFullscreen())")
    page.locator('.ytp-fullscreen-button').click()
    page.locator('.html5-video-player:fullscreen').wait_for(timeout=5000)
    page.mouse.move(400,200)
    overlay.wait_for(state='visible',timeout=5000)
    assert page.locator('.z-pip-player-button').count()==0
    r=overlay.bounding_box();page.mouse.click(r['x']+r['width']/2,r['y']+r['height']/2)
    assert page.evaluate('window.pipCalls===2 && window.pipGesture===true')
    browser.close()
print('Chromium Trusted Types test passed: real DOM, single overlay, no bottom-bar button, fullscreen, trusted click. Native PiP mocked.')
