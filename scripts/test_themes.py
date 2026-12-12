"""Exercise the actual embedded UI in Chromium (not a native WebView2 test).
Requires playwright and a local Chromium; CHROMIUM_PATH overrides the executable.
"""
from pathlib import Path
import os
from playwright.sync_api import sync_playwright
ROOT=Path(__file__).resolve().parents[1]
with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.environ.get('CHROMIUM_PATH','/usr/bin/chromium'),args=['--no-sandbox'])
    page=browser.new_page(viewport={'width':1500,'height':900},color_scheme='light')
    page.set_content((ROOT/'assets/shell.html').read_text(encoding='utf-8'))
    page.evaluate('''() => {
      window.messages=[];window.ipc={postMessage:s=>messages.push(JSON.parse(s))};
      Object.assign(state,{theme:'light',siteTheme:'dark',siteThemeHost:'example.com',animations:'off',startupAnimation:true});
      const p=el('div','panel'); p.id='testSettings'; document.querySelector('.main').replaceChildren(p); organizedSettings(p);setTheme();
    }''')
    select=page.locator('#testSettings select').first
    assert select.locator('option').all_text_contents()==['Тёмная','Soft Light','White Prime','Системная']
    assert select.input_value()=='light'
    def apply(theme, expected, bg):
        page.evaluate('(theme)=>{state.theme=theme;setTheme()}',theme)
        assert page.locator('html').get_attribute('data-theme')==expected
        assert page.locator('body').evaluate('(e)=>getComputedStyle(e).backgroundColor')==bg
    apply('light','light','rgb(246, 246, 246)')
    select.select_option('soft-light')
    assert page.evaluate('messages.some(m=>m.action==="theme"&&m.value==="soft-light")')
    apply('soft-light','soft-light','rgb(239, 239, 241)')
    assert page.locator('.chrome').evaluate('(e)=>getComputedStyle(e).backgroundColor')=='rgb(230, 231, 234)'
    assert page.locator('#testSettings .setting').first.evaluate('(e)=>getComputedStyle(e).backgroundColor')=='rgb(250, 250, 251)'
    assert select.evaluate('(e)=>getComputedStyle(e).colorScheme')=='light'
    page.locator('#testSettings button',has_text='Затемнять сайт').click()
    assert not page.evaluate('messages.some(m=>m.action==="site_exclude")')
    apply('dark','dark','rgb(12, 12, 12)')
    assert select.evaluate('(e)=>getComputedStyle(e).colorScheme')=='dark'
    apply('system','soft-light','rgb(239, 239, 241)')
    page.emulate_media(color_scheme='dark')
    page.locator('html[data-theme=dark]').wait_for()
    page.emulate_media(color_scheme='light')
    page.locator('html[data-theme=soft-light]').wait_for()
    apply('light','light','rgb(246, 246, 246)')
    browser.close()
print('Theme tests passed: legacy light, Soft Light, dark, system switch, IPC selection and light-site guard.')
