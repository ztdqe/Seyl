const vm=require('node:vm'),fs=require('node:fs'),assert=require('node:assert/strict');
const code=fs.readFileSync(require('node:path').join(__dirname,'../assets/toolbar-pip.js'),'utf8');
(async()=>{
 let calls=0,video={isConnected:true,readyState:4,videoWidth:100,videoHeight:100,paused:false,async requestPictureInPicture(){calls++;document.pictureInPictureElement=this}};
 const document={pictureInPictureEnabled:true,querySelectorAll:()=>[video],async exitPictureInPicture(){this.pictureInPictureElement=null;}};
 const run=()=>vm.runInNewContext(code,{document});
 assert.equal(await run(),'opened');assert.equal(calls,1);assert.equal(await run(),'closed');
 video.disablePictureInPicture=true;assert.equal(await run(),'no-video');video.disablePictureInPicture=false;
 document.pictureInPictureEnabled=false;assert.equal(await run(),'unavailable');
 console.log('Toolbar PiP tests passed: enter, exit, unavailable, no video.');
})().catch(e=>{console.error(e);process.exitCode=1;});
