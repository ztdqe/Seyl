"""Chromium smoke test: actual video geometry, top layer, trusted hover/click and iframe.
Native PiP is mocked to verify the call/activation, not the OS floating window.
Run: python scripts/test_video_pip.py (requires playwright and chromium).
"""
from pathlib import Path
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Thread
from playwright.sync_api import sync_playwright
ROOT = Path(__file__).resolve().parents[1]
JS = (ROOT / 'assets/video-pip.js').read_text()
MOCK = """
Object.defineProperty(Document.prototype,'pictureInPictureEnabled',{get:()=>true,configurable:true});
HTMLVideoElement.prototype.requestPictureInPicture=async function(){
  window.pipCalls=(window.pipCalls||0)+1;window.pipGesture=navigator.userActivation.isActive;
};
"""
VIDEO = '''<style>body{margin:0;height:1500px}video{position:absolute;left:40px;top:80px;width:480px;height:270px;background:black}#overlay{position:absolute;left:40px;top:80px;width:480px;height:270px;z-index:2147483647;background:#1112}</style><video muted autoplay playsinline></video><div id="overlay"></div><script>const canvas=document.createElement('canvas');canvas.width=480;canvas.height=270;const ctx=canvas.getContext('2d');const v=document.querySelector('video');v.srcObject=canvas.captureStream(10);setInterval(()=>{ctx.fillStyle='red';ctx.fillRect(0,0,480,270);},100);v.play();</script>'''
HOST = '<style>body{margin:0}iframe{position:absolute;left:70px;top:60px;width:680px;height:520px;border:0}</style><iframe src="http://127.0.0.1:__PORT__/video" allow="picture-in-picture"></iframe>'
class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        data=(HOST.replace('__PORT__',str(server.server_port)) if self.path=='/host' else VIDEO).encode()
        self.send_response(200);self.send_header('Content-Type','text/html');self.end_headers();self.wfile.write(data)
    def log_message(self,*args): pass
server=ThreadingHTTPServer(('127.0.0.1',0),Handler)
Thread(target=server.serve_forever,daemon=True).start()
base=f'http://localhost:{server.server_port}'
frame_url=f'http://127.0.0.1:{server.server_port}/video'
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.environ.get('CHROMIUM_PATH','/usr/bin/chromium'), headless=True,args=['--no-sandbox'])
    page = browser.new_page(viewport={'width':1000,'height':800})
    page.set_default_timeout(5000)
    page.add_init_script(MOCK + JS)
    def exercise(document, offset_x=0, offset_y=0):
        document.wait_for_function("document.querySelector('video').videoWidth>0")
        page.mouse.move(offset_x+200,offset_y+180)
        document.wait_for_function("document.querySelector('z-video-control')?.matches(':popover-open')")
        assert document.evaluate("document.elementFromPoint(490,100)?.localName==='z-video-control'")
        page.mouse.move(offset_x+490,offset_y+100)
        page.wait_for_timeout(1000)
        assert document.evaluate("document.querySelector('z-video-control').matches(':popover-open')")
        page.mouse.click(offset_x+490,offset_y+100)
        document.wait_for_function('window.pipCalls===1 && window.pipGesture===true')
        page.mouse.move(offset_x+600,offset_y+400)
        page.wait_for_timeout(1000)
        assert document.evaluate("!document.querySelector('z-video-control').matches(':popover-open')")
        page.mouse.click(offset_x+200,offset_y+180)
        page.keyboard.press('Alt+Shift+P')
        document.wait_for_function('window.pipCalls===2')
    page.goto(base+'/video');exercise(page)
    page.goto(base+'/host');frame=page.frame(url=frame_url);assert frame;exercise(frame,70,60)
    browser.close()
server.shutdown()
print('PiP overlay tests passed: top layer, trusted click, hover, hide, keyboard, cross-origin frame.')
