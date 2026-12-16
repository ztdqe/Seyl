import './winter.css';
const $ = (s, root = document) => root.querySelector(s);
const el = (tag, attrs = {}) => {
  const node = document.createElement(tag);
  for (const [k,v] of Object.entries(attrs)) node.setAttribute(k, v);
  return node;
};
const t = (ru, en) => document.documentElement.lang === 'en' ? en : ru;
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const wait = ms => reduced.matches ? Promise.resolve() : new Promise(r => setTimeout(r, ms));
function init() {
  const root = $('#home');
  if (!root || root.hasAttribute('data-winter')) return;
  root.setAttribute('data-winter', '');
  document.body.classList.add('z-winter');
  const decorate = () => {
    document.querySelectorAll('.btn').forEach(n => n.classList.add(n.matches('.primary') ? 'zw-cap' : 'zw-cap-subtle'));
    document.querySelectorAll('#grid .card,.performance,#about .card').forEach(n => n.classList.add('zw-frost'));
    document.querySelectorAll('#questions .accordion').forEach(n => n.classList.add('zw-faq'));
    $('footer')?.classList.add('zw-footer');
  };
  const garland = el('div', {'data-winter-garland':'', class:'winter-garland zw-garland',role:'group'});
  const sound = el('button', {type:'button', 'data-winter-sound':''});
  const status = el('span', {'data-winter-status':'',role:'status', style:'position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap;'});
  const robot = el('div', {'data-winter-robot':'', 'data-state':'idle', class:'winter-robot', hidden:'', 'aria-hidden':'true'});
  robot.innerHTML = '<svg viewBox="0 0 64 58" xmlns="http://www.w3.org/2000/svg"><path d="M32 13V6" stroke="#90a3b6" stroke-width="2"/><circle class="winter-robot-antenna" cx="32" cy="5" r="3"/><rect x="7" y="12" width="50" height="32" rx="9" fill="#8095ab" stroke="#e0edf6" stroke-width="2"/><rect x="13" y="17" width="38" height="19" rx="6" fill="#1b2633"/><circle class="winter-robot-eye" cx="25" cy="26" r="3"/><circle class="winter-robot-eye" cx="39" cy="26" r="3"/><path d="M14 49h36" stroke="#7894a7" stroke-width="7" stroke-linecap="round"/><circle cx="18" cy="49" r="3" fill="#adc8d5"/><circle cx="46" cy="49" r="3" fill="#adc8d5"/></svg>';
  const snow = el('div', {'data-winter-snow':'',class:'winter-snow','aria-hidden':'true'});
  root.prepend(snow, garland, robot);
  root.append(sound, status);
  const bulbs = Array.from({length:8}, (_,i) => {
    const bulb = el('button', {type:'button','data-winter-bulb':'','data-state':'lit',class:'winter-bulb'});
    bulb.dataset.number = i + 1;
    garland.append(bulb);
    return bulb;
  });
  const label = bulb => t('Лампочка ', 'Bulb ') + bulb.dataset.number;
  const desc = state => ({
    lit:t('горит, нажми, чтобы погасить','lit, press to pop'),
    broken:t('погасла, ждёт ремонта','out, waiting for repair'),
    repairing:t('чинится','being repaired'),
  })[state];
  function state(bulb, value) {
    bulb.dataset.state = value;
    bulb.setAttribute('aria-label', label(bulb) + ': ' + desc(value));
    if (value === 'lit') bulb.removeAttribute('aria-disabled');
    else bulb.setAttribute('aria-disabled','true');
  }
  let enabled = true, audio, running = false, current;
  try { enabled = localStorage.getItem('z-winter-muted') !== '1'; } catch {}
  function localize() {
    garland.setAttribute('aria-label', t('Новогодняя гирлянда','Holiday lights'));
    sound.textContent = t('Звук гирлянды','Garland sound');
    sound.setAttribute('aria-pressed', String(enabled));
    bulbs.forEach(b => state(b, b.dataset.state));
    decorate();
  }
  new MutationObserver(localize).observe(document.documentElement, {attributes:true,attributeFilter:['lang']});
  localize();
  sound.addEventListener('click', () => {
    enabled = !enabled;
    sound.setAttribute('aria-pressed', String(enabled));
    try { localStorage.setItem('z-winter-muted', enabled ? '0' : '1'); } catch {}
  });
  function play(notes) {
    if (!enabled || audio?.state !== 'running') return;
    const now = audio.currentTime;
    notes.forEach(([frequency, offset, duration, type]) => {
      const o = audio.createOscillator(), g = audio.createGain(), start = now + offset;
      o.type = type || 'sine';
      o.frequency.value = frequency;
      g.gain.setValueAtTime(0.001,start);
      g.gain.exponentialRampToValueAtTime(0.044,start+0.013);
      g.gain.exponentialRampToValueAtTime(0.001,start+duration);
      o.connect(g); g.connect(audio.destination);
      o.onended = () => {o.disconnect(); g.disconnect();};
      o.start(start); o.stop(start+duration);
    });
  }
  function pop() {
    if (!enabled) return;
    try {
      const Audio = window.AudioContext || window.webkitAudioContext;
      if (!Audio) return;
      audio ||= new Audio();
      const notes = [[205,0,0.07,'triangle']];
      if (audio.state === 'running') play(notes);
      else void audio.resume().then(() => play(notes)).catch(() => {});
    } catch {}
  }
  function move(bulb) {
    const r = bulb.getBoundingClientRect(), host = root.getBoundingClientRect();
    robot.style.setProperty('--winter-robot-x',r.left+r.width/2-host.left+'px');
    robot.style.setProperty('--winter-robot-y',r.bottom-host.top+30+'px');
  }
  const queue = [];
  async function repair() {
    if (running) return;
    running = true;
    await wait(240);
    const start = bulbs[0].getBoundingClientRect(), host = root.getBoundingClientRect();
    robot.style.setProperty('--winter-robot-x', '-22px');
    robot.style.setProperty('--winter-robot-y', start.bottom - host.top + 30 + 'px');
    robot.hidden = false;
    robot.getBoundingClientRect();
    while (queue.length) {
      current = queue.shift();
      robot.dataset.state = 'moving';
      move(current);
      await wait(670);
      state(current, 'repairing');
      robot.dataset.state = 'repairing';
      status.textContent = label(current) + t(': робот ремонтирует.', ': robot is repairing it.');
      play([[225,0,0.05,'triangle'],[335,0.1,0.065,'triangle']]);
      await wait(450);
      state(current,'lit');
      play([[660,0,0.10],[990,0.07,0.14]]);
      status.textContent = label(current) + t(': снова горит.', ': lit again.');
    }
    if (!reduced.matches) {
      robot.dataset.state = 'moving';
      robot.style.setProperty('--winter-robot-x', root.clientWidth + 34 + 'px');
      current = undefined;
      await wait(670);
    }
    robot.dataset.state = 'idle';
    robot.hidden = true;
    current = undefined;
    running = false;
    if (queue.length) void repair();
  }
  bulbs.forEach(bulb => bulb.addEventListener('click', () => {
    if (bulb.dataset.state !== 'lit') return;
    state(bulb,'broken');
    if (!reduced.matches) {
      bulb.dataset.pop = 'true';
      setTimeout(() => { delete bulb.dataset.pop; }, 250);
    }
    pop();
    queue.push(bulb);
    status.textContent = label(bulb) + t(': погасла, робот спешит на помощь.', ': popped, robot on the way.');
    void repair();
  }));
  function snowflakes() {
    snow.replaceChildren();
    if (reduced.matches) return;
    const mobile = matchMedia('(max-width: 640px)').matches;
    const frag = document.createDocumentFragment();
    for(let i=0;i<(mobile?10:18);i++) {
      const flake = el('span', {class:'winter-flake'});
      const edge = Math.random() * (mobile ? 3 : 7);
      const vars = {x:(i%2 ? 99-edge : 1+edge)+'%',size:(2+Math.random()*2)+'px',duration:(11+Math.random()*10)+'s',delay:(-Math.random()*20)+'s',drift:(Math.random()*10-5)+'px'};
      for(const [k,v] of Object.entries(vars)) flake.style.setProperty('--'+k,v);
      frag.append(flake);
    }
    snow.append(frag);
  }
  reduced.addEventListener?.('change', snowflakes);
  addEventListener('resize', () => { if(current) move(current); }, {passive:true});
  snowflakes();
}
if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded',init,{once:true});
else queueMicrotask(init);

