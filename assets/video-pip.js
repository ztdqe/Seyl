// A trusted gesture in the video document; no stream copying or privileged IPC.
(()=>{
  if(!/^https?:$/.test(location.protocol)||!('requestPictureInPicture' in HTMLVideoElement.prototype))return;
  if(window.__zPipR7)return;window.__zPipR7=true;
  let host=null,button=null,current=null,hideTimer=0,lastScan=-Infinity,point=null,scheduled=0,busy=false;
  let videos=[],lastDiscovery=-Infinity;

  function putIcon(target){
    const ns='http://www.w3.org/2000/svg';
    const svg=document.createElementNS(ns,'svg');
    for(const [k,v] of Object.entries({viewBox:'0 0 24 24',fill:'none',stroke:'currentColor','stroke-width':'1.8','stroke-linecap':'round','stroke-linejoin':'round','aria-hidden':'true'}))svg.setAttribute(k,v);
    const outer=document.createElementNS(ns,'rect');
    for(const [k,v] of Object.entries({x:'3.5',y:'5',width:'17',height:'13',rx:'2.5'}))outer.setAttribute(k,v);
    svg.append(outer);
    const line=document.createElementNS(ns,'path');
    line.setAttribute('d','M3.5 9.5h17');
    svg.append(line);
    const pip=document.createElementNS(ns,'rect');
    for(const [k,v] of Object.entries({x:'12.5',y:'11.5',width:'6',height:'4.5',rx:'1.2',fill:'currentColor',stroke:'none'}))pip.setAttribute(k,v);
    svg.append(pip);
    svg.style.width='18px';
    svg.style.height='18px';
    svg.style.display='block';
    target.append(svg);
  }

  const clear=()=>{clearTimeout(hideTimer);hideTimer=0;};
  const hide=()=>{clear();if(host){try{if(host.matches(':popover-open'))host.hidePopover();}catch{}host.style.setProperty('display','none','important');}current=null;};
  const later=()=>{if(current&&!hideTimer)hideTimer=setTimeout(hide,850);};
  const eligible=v=>v instanceof HTMLVideoElement&&v.isConnected&&v.readyState>=1&&v.videoWidth>0&&!v.disablePictureInPicture&&document.pictureInPictureEnabled;
  function discover(force=false){
    const now=performance.now();if(!force&&now-lastDiscovery<750)return videos;
    lastDiscovery=now;videos=[...document.querySelectorAll('video')];return videos;
  }
  async function toggle(v){
    if(busy)return;busy=true;
    try{
      if(document.pictureInPictureElement){await document.exitPictureInPicture();return;}
      if(!eligible(v))return;
      await v.requestPictureInPicture();hide();
    }catch{
      if(button){button.title='Картинка в картинке недоступна на этом видео';button.setAttribute('aria-label',button.title);}
    }finally{busy=false;}
  }
  function mount(){
    if(host?.isConnected)return;
    host=document.createElement('z-video-control');
    host.style.cssText='all:initial!important;position:fixed!important;inset:auto!important;margin:0!important;padding:0!important;border:0!important;overflow:visible!important;z-index:2147483647!important;display:none!important;width:38px!important;height:38px!important;pointer-events:auto!important;visibility:visible!important;opacity:1!important;';
    if(typeof host.showPopover==='function')host.setAttribute('popover','manual');
    const root=host.attachShadow({mode:'closed'});
    button=document.createElement('button');
    button.type='button';
    button.title='Картинка в картинке (Alt+Shift+P)';
    button.setAttribute('aria-label',button.title);
    button.style.cssText='all:initial;box-sizing:border-box;width:38px;height:38px;display:flex;align-items:center;justify-content:center;background:rgba(18,18,20,.88);color:#fff;border:1px solid rgba(255,255,255,.26);border-radius:10px;cursor:pointer;padding:0;box-shadow:0 6px 18px rgba(0,0,0,.28);backdrop-filter:blur(10px);pointer-events:auto;';
    putIcon(button);
    host.addEventListener('pointerenter',clear);
    host.addEventListener('pointerleave',later);
    button.addEventListener('pointerdown',e=>{if(e.isTrusted){e.stopPropagation();clear();}});
    button.addEventListener('click',e=>{if(!e.isTrusted)return;e.preventDefault();e.stopPropagation();void toggle(current);});
    root.append(button);
    document.documentElement.append(host);
  }
  function show(v,r){
    if(document.pictureInPictureElement||document.hidden||r.width<160||r.height<90)return hide();
    const left=Math.max(0,r.left),right=Math.min(innerWidth,r.right),top=Math.max(0,r.top),bottom=Math.min(innerHeight,r.bottom);
    if(right-left<54||bottom-top<54)return hide();
    mount();
    const fs=document.fullscreenElement;
    const parent=fs&&!(fs instanceof HTMLVideoElement)&&fs.contains(v)?fs:document.documentElement;
    if(host.parentNode!==parent){
      try{if(host.matches(':popover-open'))host.hidePopover();}catch{}
      parent.append(host);
    }
    current=v;clear();
    host.style.setProperty('left',Math.max(left+6,right-50)+'px','important');
    host.style.setProperty('top',top+12+'px','important');
    host.style.setProperty('display','block','important');
    if(host.hasAttribute('popover')){try{if(!host.matches(':popover-open'))host.showPopover();}catch{host.removeAttribute('popover');}}
  }
  function scan(force=false){
    scheduled=0;if(!point||document.hidden||document.pictureInPictureElement){hide();return;}
    const {x,y}=point;
    let best=null,rect=null,area=0;
    const candidates=discover(force);
    for(const v of candidates){if(!eligible(v))continue;const fs=document.fullscreenElement;if(fs&&fs!==v&&!fs.contains(v))continue;const r=v.getBoundingClientRect();if(x<r.left||x>r.right||y<r.top||y>r.bottom||r.width<160||r.height<90)continue;const a=r.width*r.height;if(a>area){best=v;rect=r;area=a;}}
    if(best)show(best,rect);else later();
  }
  function queue(force=false){if(scheduled)return;scheduled=requestAnimationFrame(()=>scan(force));}
  const onMove=e=>{
    if(!e.isTrusted||document.hidden)return;
    point={x:e.clientX,y:e.clientY};if(host&&e.composedPath().includes(host)){clear();return;}
    const now=performance.now();if(now-lastScan<75)return;lastScan=now;queue();
  };
  window.addEventListener('pointermove',onMove,{passive:true,capture:true});
  window.addEventListener('mousemove',onMove,{passive:true,capture:true});
  window.addEventListener('pointerout',e=>{if(!e.relatedTarget){point=null;later();}},{passive:true,capture:true});
  for(const name of ['loadedmetadata','playing','loadeddata'])document.addEventListener(name,e=>{if(e.target instanceof HTMLVideoElement){lastDiscovery=-Infinity;if(point)queue(true);}},true);
  window.addEventListener('keydown',e=>{
    if(!e.isTrusted||e.repeat||!e.altKey||!e.shiftKey||e.ctrlKey||e.metaKey||e.code!=='KeyP'||e.target?.closest?.('input,textarea,select,[contenteditable]'))return;
    const candidates=discover(true).filter(eligible);candidates.sort((a,b)=>Number(a.paused)-Number(b.paused)||b.videoWidth*b.videoHeight-a.videoWidth*a.videoHeight);
    if(document.pictureInPictureElement||candidates.length){e.preventDefault();void toggle(candidates[0]);}
  },true);
  for(const name of ['scroll','resize'])window.addEventListener(name,()=>{if(current&&point)queue();},{capture:true,passive:true});
  for(const name of ['fullscreenchange','visibilitychange','enterpictureinpicture','leavepictureinpicture'])document.addEventListener(name,()=>{hide();if(point&&!document.hidden)queue();},true);
  window.addEventListener('pagehide',hide);
})();
