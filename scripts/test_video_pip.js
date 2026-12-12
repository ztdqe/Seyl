// Unit test for overlay behavior; native PiP and DOM are mocked.
const assert=require('node:assert/strict'),vm=require('node:vm'),fs=require('node:fs');
async function test(embedded, youtube=false){
  const handlers={},docHandlers={},timers=new Map();let seq=0,now=100,calls=0,host,button,raf;
  const on=(map,name,fn)=>(map[name]??=[]).push(fn);
  class Element{constructor(){this.isConnected=false;this.attrs=new Map();this.events={};this.style={setProperty:(k,v)=>this.style[k]=v};this.open=false;}set innerHTML(v){throw new TypeError("TrustedHTML required")}append(){}setAttribute(k,v){this.attrs.set(k,v)}hasAttribute(k){return this.attrs.has(k)}removeAttribute(k){this.attrs.delete(k)}matches(s){return s===':popover-open'&&this.open}showPopover(){this.open=true}hidePopover(){this.open=false}attachShadow(){return {append(){}}}addEventListener(n,f){on(this.events,n,f)}}
  class Video{constructor(){this.isConnected=true;this.readyState=4;this.videoWidth=480;this.videoHeight=270;this.paused=false;}getBoundingClientRect(){return {left:40,top:80,right:520,bottom:350,width:480,height:270}}async requestPictureInPicture(){calls++;document.pictureInPictureElement=this;}}
  const video=new Video();
  const document={hidden:false,fullscreenElement:null,pictureInPictureEnabled:true,pictureInPictureElement:null,querySelectorAll:(selector)=>{assert.equal(selector,'video','Only video discovery; no YouTube controls injection');return [video]},documentElement:{append(e){e.isConnected=true;e.parentNode=this}},createElementNS(){return new Element()},createElement(tag){const e=new Element();if(tag==='z-video-control')host=e;else button=e;return e},addEventListener:(n,f)=>on(docHandlers,n,f),async exitPictureInPicture(){this.pictureInPictureElement=null;}};
  const window={addEventListener:(n,f)=>on(handlers,n,f)};window.top=embedded?{}:window;
  const context={window,document,HTMLVideoElement:Video,location:{protocol:'https:',hostname:youtube?'www.youtube.com':'example.com'},innerWidth:1000,innerHeight:800,performance:{now:()=>now},setTimeout:f=>{timers.set(++seq,f);return seq},clearTimeout:id=>timers.delete(id),requestAnimationFrame:f=>{raf=f;return 1}};
  vm.runInNewContext(fs.readFileSync(require('node:path').join(__dirname,'../assets/video-pip.js'),'utf8'),context);
  const move=(x,y,path=[])=>{now+=100;for(const f of handlers.pointermove)f({isTrusted:true,clientX:x,clientY:y,composedPath:()=>path});if(raf){const f=raf;raf=null;f();}};
  const click=trusted=>{for(const f of button.events.click)f({isTrusted:trusted,preventDefault(){},stopPropagation(){}})};
  move(200,180);assert.equal(host.open,true);assert.equal(host.style.left,'470px');assert.equal(host.style.top,'92px');
  move(490,100,[host]);assert.equal(timers.size,0);
  click(false);assert.equal(calls,0);click(true);await new Promise(setImmediate);assert.equal(calls,1);assert.equal(host.open,false);
  document.pictureInPictureElement=null;move(200,180);assert.equal(host.open,true);move(600,400);assert.equal(timers.size,1);for(const f of [...timers.values()])f();assert.equal(host.open,false);
  // Fullscreen player container and direct video fullscreen must no longer suppress the overlay.
  const player={contains:e=>e===video,append(e){e.isConnected=true;e.parentNode=this;}};
  document.fullscreenElement=player;move(200,180);assert.equal(host.open,true);assert.equal(host.parentNode,player);
  click(true);await new Promise(setImmediate);assert.equal(calls,2);assert.equal(host.open,false);
  document.pictureInPictureElement=null;document.fullscreenElement=video;move(200,180);assert.equal(host.open,true);assert.equal(host.parentNode,document.documentElement);
  document.fullscreenElement=null;move(200,180);assert.equal(host.open,true);
  for(const f of handlers.keydown)f({isTrusted:true,altKey:true,shiftKey:true,code:'KeyP',preventDefault(){}});await new Promise(setImmediate);assert.equal(calls,3);
}
(async()=>{await test(false);await test(true);await test(false,true);console.log('PiP unit tests passed (main frame, embedded frame, hover, hide, fullscreen container and video, trusted click, shortcut).')})().catch(e=>{console.error(e);process.exitCode=1});
