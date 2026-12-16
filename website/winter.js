import './winter.css';

(()=>{'use strict';
const colors=[['#e7a5a9','#a75768','#54313d'],['#ead09b','#b48a54','#594634'],['#ace2ef','#609eaf','#364e63'],['#b2d8be','#719b7f','#38554e'],['#d4c2ed','#937bad','#4b405e']];
let serial=0;
function bulb(i=0){
const [a,b,c]=colors[Math.abs(i|0)%colors.length],id='zw-glass-'+(++serial);
return `<svg class="zw-bulb-svg" viewBox="0 0 24 33" aria-hidden="true"><defs><linearGradient id="${id}" x2="95%" y2="94%"><stop stop-color="${a}"/><stop offset=".54" stop-color="${b}"/><stop offset="1" stop-color="${c}"/></linearGradient><linearGradient id="${id}-m"><stop stop-color="#343743"/><stop offset=".42" stop-color="#b1adb1"/><stop offset="1" stop-color="#414652"/></linearGradient></defs><path d="M12 0v5" stroke="#626773" stroke-width="1.5"/><g class="zw-glass"><path d="M8.6 12.5c0 3-4.3 5.7-4.3 11 0 4.7 3.2 7.4 7.7 7.4s7.7-2.7 7.7-7.4c0-5.3-4.3-8-4.3-11Z" fill="url(#${id})" stroke="${a}" stroke-opacity=".5" stroke-width=".6"/><path d="m9.5 14 1.4 8.4 1.1 1 1.3-1 1.3-8.4" fill="none" stroke="#fff1d2" stroke-opacity=".54" stroke-width=".55"/><path d="M8.2 19.3c-.9 1.1-1.6 2.8-1.4 4.6M7.4 26.1l.3.45" stroke="#fff" stroke-opacity=".58" stroke-linecap="round" fill="none" stroke-width="1.05"/><path d="M13.9 28.7c2.6-.7 3.5-2.2 3.7-4.1" stroke="${a}" stroke-opacity=".46" fill="none"/></g><rect x="7.5" y="4.3" width="9" height="9.3" rx="1.5" fill="url(#${id}-m)" stroke="#404652" stroke-width=".6"/><path d="M8.3 6.8h7.4m-7.4 2h7.4m-7.4 2h7.4" stroke="#272a33" stroke-width=".65"/></svg>`;}
function shards(i=0){const [a,b,c]=colors[Math.abs(i|0)%colors.length]; return `<svg class="zw-shard-svg" viewBox="0 0 16 16" aria-hidden="true"><path d="m1 3 12-2-2 7-5 6z" fill="${b}" stroke="${a}" stroke-width="1"/><path d="m1 3 7 3-2 8z" fill="${c}"/><path d="m8 6 5-5-2 7z" fill="${a}"/><path d="m2 3 7-.9" fill="none" stroke="#fff" stroke-opacity=".7" stroke-width=".85"/></svg>`;}
function robot(){const m='zw-robot-'+(++serial);return `<svg class="zw-robot-svg" viewBox="0 0 128 114" aria-hidden="true"><defs><linearGradient id="${m}" x2="25%" y2="100%"><stop stop-color="#f6f7fb"/><stop offset=".3" stop-color="#acb6c4"/><stop offset=".58" stop-color="#727d90"/><stop offset="1" stop-color="#414b5e"/></linearGradient><linearGradient id="${m}-face" x2="65%" y2="100%"><stop stop-color="#2a3a50"/><stop offset="1" stop-color="#0d131e"/></linearGradient><radialGradient id="${m}-led"><stop stop-color="#fff5c3"/><stop offset="1" stop-color="#eeb074" stop-opacity="0"/></radialGradient></defs><path d="M64 26 61 12 70 7" fill="none" stroke="#8995a8" stroke-width="3"/><circle cx="70" cy="7" r="7" fill="url(#${m}-led)"/><circle cx="70" cy="7" r="2" fill="#ffefc0"/><path d="M48 91v9m34-9v9" stroke="#414b5d" stroke-width="8"/><g fill="url(#${m})" stroke="#c4ccda" stroke-width=".7"><rect x="38" y="70" width="51" height="26" rx="10"/><path d="M42 96h12q4 0 4 5v4H35v-4q0-5 7-5Zm29 0h12q7 0 7 5v4H67v-4q0-5 4-5Z"/><path d="M39 76q-9-5-12 3l-5 10 5 5 8-7 6-4Zm47 0 9 2 7-10 5 4-4 13-13 3Z"/><rect x="24" y="35" width="10" height="25" rx="4"/><rect x="93" y="35" width="10" height="25" rx="4"/><rect x="29" y="22" width="69" height="53" rx="17"/></g><path d="M34 36q2-9 12-10h35q6 .5 11 5" fill="none" stroke="#fff" stroke-width="1.2" stroke-opacity=".66" stroke-linecap="round"/><rect x="35" y="29" width="57" height="39" rx="12" fill="url(#${m}-face)" stroke="#68768b"/><g class="zw-eyes" fill="#b5ecf7" stroke="#6fcbec" stroke-width=".6"><rect x="49" y="42" width="7" height="12" rx="3"/><rect x="71" y="42" width="7" height="12" rx="3"/></g><path d="M60 57q3.5 3.8 7 0" fill="none" stroke="#8ac4e7" stroke-linecap="round"/><path d="M57 77h13l2 11H55Z" fill="#37445b" stroke="#a2afbf" stroke-width=".7"/><path d="m65 79-4 5h3l-1 3 5-5h-3z" fill="#ffd491"/><g class="zw-tool"><path d="m100 76 9-17 1-4-1-3 2-4 3-2-1 5 2 2 4-1 1-5 2 4-1 4-3 3-3 1-9 19z" fill="#ca8b51" stroke="#f6cf9f" stroke-width=".75" stroke-linejoin="round"/><path d="m105 75 8-16" stroke="#fff5da" stroke-width=".85" stroke-linecap="round"/><circle cx="116" cy="57" r="7" fill="url(#${m}-led)"/></g></svg>`;}
window.ZWinterAssets=Object.freeze({bulb,shards,robot});
})();

(() => {
  const write = (type, attrs = {}) => {
    const node = document.createElement(type);
    for (const [k,v] of Object.entries(attrs)) node.setAttribute(k,v);
    return node;
  };
  const t = (ru,en) => document.documentElement.lang === 'en' ? en : ru;
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const pause = ms => reduced.matches ? Promise.resolve() : new Promise(resolve => setTimeout(resolve,ms));
  function init() {
    const root = document.querySelector('body > header');
    if (!root || root.hasAttribute('data-winter')) return;
    const asset = window.ZWinterAssets;
    root.setAttribute('data-winter','');
    document.body.classList.add('z-winter');
    const clip = write('div', {'data-winter-clip':'',class:'winter-garland-clip'});
    const garland = write('div', {'data-winter-garland':'',class:'winter-garland zw-garland',role:'group'});
    const robot = write('div', {'data-winter-robot':'','data-state':'idle',class:'winter-robot',hidden:'','aria-hidden':'true'});
    robot.innerHTML = asset?.robot() || '<svg viewBox="0 0 64 58" xmlns="http://www.w3.org/2000/svg"><path d="M32 13V6" stroke="#90a3b6" stroke-width="2"/><circle cx="32" cy="5" r="3" fill="#ffd197"/><rect x="7" y="12" width="50" height="32" rx="9" fill="#8095ab" stroke="#e0edf6" stroke-width="2"/><rect x="13" y="17" width="38" height="19" rx="6" fill="#1b2633"/><circle cx="25" cy="26" r="3" fill="#a5daef"/><circle cx="39" cy="26" r="3" fill="#a5daef"/><path d="M14 49h36" stroke="#7894a7" stroke-width="7" stroke-linecap="round"/></svg>';
    const status = write('span', {'data-winter-status':'',role:'status',style:'position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap;'});
    const snow = write('div', {'data-winter-snow':'',class:'winter-snow','aria-hidden':'true'});
    clip.append(garland,robot,status);
    root.append(clip);
    document.body.append(snow);
    const bulbs = Array.from({length:8},(_, i) => {
      const bulb = write('button', {type:'button','data-winter-bulb':'','data-state':'lit',class:'winter-bulb'});
      if (asset) bulb.innerHTML = asset.bulb(i);
      bulb.dataset.number = i + 1;
      garland.append(bulb);
      return bulb;
    });
    // Draw the cable and place sockets from the same curves in CSS pixels.
    const wire = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    wire.setAttribute('data-winter-wire', '');
    wire.setAttribute('aria-hidden', 'true');
    garland.append(wire);
    const piece = (tag, values) => {
      const node = document.createElementNS(wire.namespaceURI, tag);
      for (const [key,value] of Object.entries(values)) node.setAttribute(key, value);
      wire.append(node);
      return node;
    };
    function layCable() {
      const bounds = garland.getBoundingClientRect();
      if (!bounds.width) return;
      const width = bounds.width, start = 10, end = width - 10, top = 11;
      const wide = width >= 820;
      const fractions = wide ? [0,.23,.5,.75,1] : width >= 530 ? [0,.30,.64,1] : [0,.48,1];
      const sag = wide ? [14,19,16,13] : width >= 530 ? [13,17,14] : [12,16];
      const anchors = fractions.map(f => start + (end - start) * f);
      wire.setAttribute('viewBox', '0 0 ' + width + ' ' + bounds.height);
      wire.replaceChildren();
      let path = 'M ' + anchors[0] + ' ' + top;
      for (let i=0;i<anchors.length-1;i++) {
        const a = anchors[i], b = anchors[i+1];
        path += ' Q ' + ((a + b)/2) + ' ' + (top + 2*sag[i]) + ' ' + b + ' ' + top;
      }
      piece('path', {'data-winter-cable':'',d:path});
      for (const [i,x] of anchors.entries()) {
        const edge = i === 0 || i === anchors.length - 1;
        piece('rect', {'data-winter-anchor':edge?'terminal':'clip',x:x-(edge?5:3),y:top-(edge?6:5),width:edge?10:6,height:edge?11:9,rx:2});
        piece('circle', {'data-winter-screw':'',cx:x,cy:top-2,r:edge?1.45:1});
      }
      for (const bulb of bulbs) {
        const socket = bulb.getBoundingClientRect();
        const x = socket.left + socket.width/2 - bounds.left;
        let i=0;
        while (i<anchors.length-2 && x>anchors[i+1]) i++;
        const u=Math.max(0,Math.min(1,(x-anchors[i])/(anchors[i+1]-anchors[i])));
        bulb.style.setProperty('--wire-dip', (top + 4*sag[i]*u*(1-u))+'px');
      }
    }
    new ResizeObserver(layCable).observe(garland);
    layCable();
    const label = bulb => t('Лампочка ','Bulb ') + bulb.dataset.number;
    function state(bulb,value) {
      const desc = {
        lit:t('горит, нажми, чтобы разбить','lit, press to break'),
        broken:t('разбилась, ждёт ремонта','shattered, waiting for repair'),
        repairing:t('чинится','being repaired')
      };
      bulb.dataset.state = value;
      bulb.setAttribute('aria-label', label(bulb) + ': ' + desc[value]);
      if (value === 'lit') bulb.removeAttribute('aria-disabled');
      else bulb.setAttribute('aria-disabled','true');
    }
    function localize() {
      garland.setAttribute('aria-label',t('Новогодняя гирлянда','Holiday lights'));
      bulbs.forEach(b => state(b,b.dataset.state));
      document.querySelectorAll('.btn').forEach(n => n.classList.add(n.matches('.primary') ? 'zw-cap' : 'zw-cap-subtle'));
      document.querySelectorAll('#grid .card,.performance,#about .card').forEach(n => n.classList.add('zw-frost'));
      document.querySelectorAll('#questions .accordion').forEach(n => n.classList.add('zw-faq'));
      document.querySelector('footer')?.classList.add('zw-footer');
    }
    new MutationObserver(localize).observe(document.documentElement,{attributes:true,attributeFilter:['lang']});
    localize();
    let audio, glass;
    function shatter() {
      try {
        const Audio = window.AudioContext || window.webkitAudioContext;
        if (!Audio) return;
        audio ||= new Audio();
        const resume = audio.state === 'running' ? Promise.resolve() : audio.resume();
        if (!glass) {
          const rate = audio.sampleRate, size = Math.floor(rate * 0.30);
          glass = audio.createBuffer(1,size,rate);
          const data = glass.getChannelData(0);
          const bits = Array.from({length:15},(_,i) => [0.009+i*0.009+Math.random()*0.008,2400+Math.random()*8500,0.04+Math.random()*0.13]);
          let last = 0;
          for (let i=0;i<size;i++) {
            const time = i/rate, noise = Math.random()*2-1;
            let x = (noise-last)*Math.exp(-time*110)*0.43 + noise * Math.exp(-time*33)*0.085;
            last = noise;
            for (const [start,hz,gain] of bits) {
              const d = time-start;
              if (d>=0 && d<0.064) x += (0.32*noise + 0.68*Math.sin(2*Math.PI*hz*d)) * gain * Math.exp(-d*156);
            }
            data[i] = Math.tanh(x) * 0.59;
          }
        }
        void resume.then(() => {
          const source = audio.createBufferSource();
          source.buffer = glass;
          source.connect(audio.destination);
          source.onended = () => source.disconnect();
          source.start();
        }).catch(() => {});
      } catch {}
    }
    function burstWinterShards(bulb, i, reduced) {
      if (reduced?.matches) return;
      const r = (bulb.querySelector('.zw-glass') || bulb).getBoundingClientRect();
      const vw = document.documentElement.clientWidth;
      const x = Math.max(0, Math.min(vw, r.left + r.width / 2));
      const y = r.top + r.height / 2;
      const cloud = document.createElement('span');
      cloud.className = 'winter-shard-cloud winter-shard-overlay';
      cloud.setAttribute('aria-hidden', 'true');
      Object.assign(cloud.style, { left: x + 'px', top: y + 'px' });
      const vectors = [[-44,22],[-32,43],[-17,52],[-5,34],[13,50],[27,38],[42,22],[7,62]];
      const inward = x < 42 ? 24 : x > vw - 42 ? -24 : 0;
      vectors.forEach(([dx, dy], k) => {
        const shard = document.createElement('span');
        shard.className = 'winter-shard';
        const end = Math.max(9, Math.min(vw - 9, x + dx + inward));
        shard.style.setProperty('--shard-x', (end - x) + 'px');
        shard.style.setProperty('--shard-y', dy + 'px');
        shard.style.setProperty('--shard-rotate', ((k % 2 ? -1 : 1) * (80 + k * 23)) + 'deg');
        shard.style.setProperty('--shard-size', (5 + (k * 7) % 5) + 'px');
        shard.innerHTML = window.ZWinterAssets?.shards(i) || '';
        cloud.append(shard);
      });
      document.body.append(cloud);
      setTimeout(() => cloud.remove(), 650);
    }
    const queue = [];
    let running = false, current, exiting = false, positionX = 0;
    function travelTime(target, exit = false) {
      const ms = reduced.matches ? 0 : Math.round(Math.max(exit ? 960 : 780, Math.min(2050, 620 + Math.abs(target-positionX) * 1.18)));
      robot.style.setProperty('--winter-robot-duration', ms+'ms');
      return ms;
    }
    function position(x) {
      positionX = x;
      robot.style.setProperty('--winter-robot-x',x+'px');
    }
    function placeFor(bulb, animated = false) {
      const bounds=bulb.getBoundingClientRect(), region=clip.getBoundingClientRect();
      robot.style.setProperty('--winter-robot-y',bounds.bottom-region.top+30+'px');
      const target = bounds.left + bounds.width/2 - region.left;
      const ms = animated ? travelTime(target) : 0;
      position(target);
      return ms;
    }
    const margin = () => Math.max(robot.offsetWidth,80)+6;
    async function repair() {
      if (running) return;
      running = true;
      do {
        await pause(470);
        if (!reduced.matches) {
          robot.dataset.state = 'idle';
          robot.hidden = false;
          placeFor(queue[0]);
          position(-margin());
          robot.getBoundingClientRect();
        }
        while (queue.length) {
          current = queue.shift();
          robot.dataset.state = 'moving';
          const ms = placeFor(current, true);
          await pause(ms + 50);
          state(current,'repairing');
          robot.dataset.state = 'repairing';
          status.textContent = label(current) + t(': робот ремонтирует.',': robot is repairing it.');
          await pause(470);
          state(current,'lit');
          status.textContent = label(current) + t(': снова горит.',': lit again.');
        }
        current = undefined;
        if (!robot.hidden) {
          exiting = true;
          robot.dataset.state = 'exiting';
          const target = clip.clientWidth + margin();
          const ms = travelTime(target, true);
          position(target);
          await pause(ms + 50);
          exiting = false;
          robot.hidden = true;
        }
        robot.dataset.state = 'idle';
      } while (queue.length);
      running = false;
    }
    bulbs.forEach(bulb => bulb.addEventListener('click',() => {
      if (bulb.dataset.state !== 'lit') return;
      state(bulb,'broken');
      burstWinterShards(bulb, bulbs.indexOf(bulb), reduced);
      shatter();
      queue.push(bulb);
      status.textContent=label(bulb)+t(': разбилась, робот спешит на помощь.',': shattered, robot on the way.');
      void repair();
    }));
    addEventListener('resize',() => {
      if (exiting) position(clip.clientWidth + margin());
      else if (current) placeFor(current);
    },{passive:true});
    function flakes() {
      snow.replaceChildren();
      if (reduced.matches) { robot.hidden = true; return; }
      const mobile = matchMedia('(max-width: 640px)').matches;
      const frag = document.createDocumentFragment();
      for (let i=0, n=mobile?18:32;i<n;i++) {
        const f=write('span',{class:'winter-flake'});
        const vars={x:(Math.random()*99)+'%',size:(1.3+Math.random()*2.2)+'px',duration:(13+Math.random()*17)+'s',delay:(-Math.random()*30)+'s',drift:(Math.random()*46-23)+'px'};
        for (const [k,v] of Object.entries(vars)) {
          f.style.setProperty('--'+k,v);
          f.style.setProperty('--winter-snow-'+k,v);
        }
        frag.append(f);
      }
      snow.append(frag);
    }
    reduced.addEventListener?.('change',flakes);
    flakes();
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded',init,{once:true});
  else queueMicrotask(init);
})();
