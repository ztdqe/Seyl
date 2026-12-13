// Browser-style link routing. Ordinary anchors only; never intercept form submits,
// script navigation, downloads, payment or authentication flows.
(()=>{
  if(window.top!==window)return;
  const pending=new Map();let sequence=0;
  Object.defineProperty(window,'zLinkAck',{value:id=>{const task=pending.get(id);if(task!==undefined){clearTimeout(task);pending.delete(id);}},configurable:false});
  const post=message=>{
    if(typeof window.ipc?.postMessage==='function'){window.ipc.postMessage(message);return true;}
    if(typeof window.chrome?.webview?.postMessage==='function'){window.chrome.webview.postMessage(message);return true;}
    return false;
  };
  const google=h=>/^(?:www\.)?google\.(?:com|ru|nl|de|fr|co\.uk|com\.tr|pl|es|it|ca|com\.au)$/.test(h.toLowerCase());
  const searchResult=(a,u)=>google(location.hostname)&&location.pathname==='/search'&&!!a.closest('#search,#rso,#main')&&(!!a.querySelector('h3')||!!a.closest('#search,#rso')&&(!google(u.hostname)||u.pathname==='/url'));
  const special=u=>/^(?:accounts|account|auth|oauth|login|signin|sso|passport|checkout|pay|payments|secure|id)\./i.test(u.hostname)||/(?:^|\/)(?:oauth2?|authorize|login|log-in|signin|sign-in|sso|auth|callback|checkout|payment|payments|pay)(?:[\/_-]|$)/i.test(u.pathname)||u.searchParams.has('redirect_uri')||u.searchParams.has('response_type');
  function route(event,early=false){
    if(!event.isTrusted||event.defaultPrevented||!['click','auxclick'].includes(event.type))return;
    const middle=event.type==='auxclick'&&event.button===1;
    const preview=event.type==='click'&&event.button===0&&event.altKey&&!event.ctrlKey&&!event.metaKey&&!event.shiftKey;
    // Chromium's Alt+click downloads and site-controlled middle clicks must be
    // intercepted before the site's handlers or native default action.
    if(early!==(preview||middle))return;
    if(!early&&!navigator.userActivation?.isActive)return;
    if(!middle&&(event.type!=='click'||event.button!==0))return;
    if(event.altKey&&(middle||event.ctrlKey||event.metaKey||event.shiftKey))return;
    const a=event.composedPath().find(e=>e instanceof HTMLAnchorElement&&e.hasAttribute('href'));
    if(!a||a.hasAttribute('download')||(!early&&a.hasAttribute('onclick'))||a.isContentEditable)return;
    const raw=a.getAttribute('href');if(!raw||raw.startsWith('#'))return;
    let u;try{u=new URL(a.href,location.href)}catch{return}
    if(!['https:','http:'].includes(u.protocol)||u.username||u.password||special(u)||special(new URL(location.href)))return;
    // Named targets often participate in OAuth flows, so preserve them.
    const target=(a.getAttribute('target')||document.querySelector('base[target]')?.getAttribute('target')||'_self').toLowerCase();
    if(!['_self','_blank','_top','_parent'].includes(target))return;
    if(/\.(?:crx|zip|rar|7z|exe|msi|dmg|apk|wav|mp3|iso|tar|gz)(?:$|\/)/i.test(u.pathname))return;
    // Preserve the original URL (including any search redirects/referrer policy).
    // Ordinary clicks outside search use the website's native target unchanged.
    let mode=event.altKey?'preview':middle||event.ctrlKey||event.metaKey?'background':event.shiftKey?'window':'';
    if(mode){
      const request=Date.now().toString(36)+'-'+(++sequence).toString(36);
      try{if(!post(JSON.stringify([mode,u.href,request])))return;}catch{return;}
      event.preventDefault();
      if(early)event.stopImmediatePropagation();
      const originalDocument=location.href;
      pending.set(request,setTimeout(()=>{
        pending.delete(request);
        if(location.href!==originalDocument)return;
        // Never promote an unacknowledged background/preview request into a
        // foreground popup or current-tab navigation. The native handler may
        // still be processing the request. Ctrl/Shift retain their old fallback.
        if(!early&&mode==='background')window.open(u.href,'_blank','noopener');
        else if(mode==='window')location.assign(u.href);
      },1200));
      return;
    }
    // Only actual search results should open an active new tab. Changing the
    // target lets Chromium handle the click normally, without canceling it.
    if(searchResult(a,u)&&target!=='_blank'){
      const old=a.getAttribute('target');a.setAttribute('target','_blank');
      setTimeout(()=>{if(a.getAttribute('target')!=='_blank')return;if(old===null)a.removeAttribute('target');else a.setAttribute('target',old)},0);
    }
  }
  // Capture special gestures before site handlers; ordinary clicks, Ctrl and
  // Shift retain the existing bubble-phase routing. The wrappers deliberately
  // prevent the same gesture from being handled twice.
  window.addEventListener('click',e=>route(e,true),{capture:true,passive:false});
  window.addEventListener('auxclick',e=>route(e,true),{capture:true,passive:false});
  window.addEventListener('click',e=>route(e,false),false);window.addEventListener('auxclick',e=>route(e,false),false);
})();
