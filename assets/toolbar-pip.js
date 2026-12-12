// Evaluated by the trusted browser toolbar, with an explicit user gesture.
(async()=>{
  try{
    if(document.pictureInPictureElement){await document.exitPictureInPicture();return 'closed';}
    const videos=[...document.querySelectorAll('video')].filter(v=>v.isConnected&&v.readyState>=1&&v.videoWidth>0&&!v.disablePictureInPicture);
    videos.sort((a,b)=>Number(a.paused)-Number(b.paused)||b.videoWidth*b.videoHeight-a.videoWidth*a.videoHeight);
    if(!videos.length)return 'no-video';
    if(!document.pictureInPictureEnabled)return 'unavailable';
    await videos[0].requestPictureInPicture();return 'opened';
  }catch{return 'unavailable';}
})()
