// The strip of this page moves like the program: springs that can be interrupted, and nothing runs at rest.
const $ = (q, el = document) => el.querySelector(q);
const $$ = (q, el = document) => [...el.querySelectorAll(q)];
const REPO = 'lucifer046/hyprisle';
const still = matchMedia('(prefers-reduced-motion: reduce)');
let speed = 1; // the power tile changes it

/* --- springs, with the numbers of src/draw/motion.rs --- */
const GROW = [15, 0.78], RETREAT = [19, 1], FOLLOW = [22, 0.82];
const moving = new Set();
let last = 0;

class Spring {
  constructor(x, show) { Object.assign(this, { x, v: 0, to: x, k: GROW, show }); }
  go(to, k = GROW) {
    this.to = to;
    this.k = k;
    if (still.matches) return this.jump(to);
    if (!moving.size) { last = performance.now(); requestAnimationFrame(frame); }
    moving.add(this);
  }
  jump(to) { this.x = this.to = to; this.v = 0; moving.delete(this); this.show(); }
  step(dt) {
    const w = this.k[0] * speed;
    this.v += (-w * w * (this.x - this.to) - 2 * this.k[1] * w * this.v) * dt;
    this.x += this.v * dt;
    if (Math.abs(this.x - this.to) < 0.2 && Math.abs(this.v) < 4) { this.x = this.to; this.v = 0; moving.delete(this); }
  }
}
function frame(now) {
  // Small steps keep it exact when a frame comes late.
  const time = Math.min((now - last) / 1000, 0.05), steps = Math.max(1, Math.ceil(time * 240));
  last = now;
  const all = [...moving];
  for (const s of all) for (let i = 0; i < steps && moving.has(s); i++) s.step(time / steps);
  new Set(all.map(s => s.show)).forEach(show => show());
  if (moving.size) requestAnimationFrame(frame);
}

/* --- pills that become panels --- */
tick(); // the pill with the clock has to have its width
const link = $('.pod.link');
const pods = $$('.pod[data-pod]').map(el => {
  const pod = { el, rest: $('.rest', el), panel: $('.panel', el), button: $('.opener', el), side: el.dataset.side };
  const show = () => {
    const h = Math.max(pod.h.x, 8);
    el.style.width = `${Math.max(pod.w.x, 8)}px`;
    el.style.height = `${h}px`;
    el.style.borderRadius = `${Math.min(28, h / 2)}px`;
    // The pill beside it makes room.
    if (pod.side === 'right') link.style.right = `${pod.w.x + 10}px`;
  };
  pod.w = new Spring(pod.rest.offsetWidth, show);
  pod.h = new Spring(pod.rest.offsetHeight, show);
  pod.panel.inert = true;
  show();
  pod.button.addEventListener('click', () => open(pod));
  new ResizeObserver(() => { if (opened !== pod) size(pod, FOLLOW); }).observe(pod.rest);
  new ResizeObserver(() => { if (opened === pod) size(pod, FOLLOW); }).observe(pod.panel);
  return pod;
});
let opened = null, openedAt = 0;

function size(pod, spring) {
  const of = opened === pod ? pod.panel : pod.rest;
  pod.w.go(of.offsetWidth, spring);
  pod.h.go(of.offsetHeight, spring);
}
function open(pod, focus = true) {
  close(false);
  opened = pod;
  openedAt = scrollY;
  pod.el.classList.add('open');
  pod.button.setAttribute('aria-expanded', 'true');
  pod.panel.inert = false;
  pod.rest.inert = true;
  size(pod, GROW);
  if (focus) $('a, button, input', pod.panel).focus({ preventScroll: true });
  cover();
}
function close(focus = true) {
  const pod = opened;
  if (!pod) return;
  const inside = pod.el.contains(document.activeElement);
  opened = null;
  pod.el.classList.remove('open');
  pod.button.setAttribute('aria-expanded', 'false');
  pod.rest.inert = false;
  pod.panel.inert = true;
  size(pod, RETREAT);
  if (focus && inside) pod.button.focus({ preventScroll: true });
  cover();
}
// Pills that the open panel will lie on step aside.
function cover() {
  const all = $('.strip').getBoundingClientRect();
  const place = pod => {
    const w = pod === opened ? pod.panel.offsetWidth : pod.rest.offsetWidth;
    const x = { left: all.left, middle: all.left + (all.width - w) / 2, right: all.right - w }[pod.side];
    return [x - 6, x + w + 6];
  };
  const hits = (a, b) => a[0] < b[1] && b[0] < a[1];
  for (const p of pods) p.el.classList.toggle('covered', !!opened && p !== opened && hits(place(p), place(opened)));
  const right = place(pods[2]), beside = [right[0] - 60, right[0]];
  link.classList.toggle('covered', hits(beside, place(pods[1])) || beside[0] < all.left);
}
addEventListener('resize', () => { if (opened) size(opened, FOLLOW); cover(); });
addEventListener('keydown', e => { if (e.key === 'Escape') close(); });
addEventListener('pointerdown', e => { if (opened && !opened.el.contains(e.target)) close(false); });
addEventListener('scroll', () => { if (opened && Math.abs(scrollY - openedAt) > 260) close(false); }, { passive: true });
$$('#panel-start a').forEach(a => a.addEventListener('click', () => close(false)));

/* --- where on the page you are --- */
const label = $('.now');
let section = 'Hyprisle';
const seen = new IntersectionObserver(list => {
  for (const { target, isIntersecting } of list) {
    if (!isIntersecting) continue;
    section = target.dataset.name;
    $$('.spaces a').forEach(a => a.hash === `#${target.id}` ? a.setAttribute('aria-current', 'true') : a.removeAttribute('aria-current'));
    name();
  }
}, { rootMargin: '-45% 0px -54% 0px' });
$$('main > section').forEach(s => seen.observe(s));

/* --- clock and week --- */
function tick() {
  const now = new Date(), h = now.getHours();
  $$('.clock').forEach(c => { c.textContent = now.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' }); });
  $('.hello').textContent = h < 5 ? 'Good night' : h < 12 ? 'Good morning' : h < 18 ? 'Good afternoon' : 'Good evening';
  $('.date').textContent = now.toLocaleDateString('en-US', { weekday: 'long', month: 'long', day: 'numeric' });
  const monday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - (now.getDay() + 6) % 7);
  $('.week').replaceChildren(...Array.from({ length: 7 }, (_, i) => {
    const d = new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + i), li = document.createElement('li');
    li.innerHTML = `<small>${d.toLocaleDateString('en-US', { weekday: 'short' })}</small><b>${d.getDate()}</b>`;
    if (d.toDateString() === now.toDateString()) li.setAttribute('aria-current', 'date');
    return li;
  }));
  setTimeout(tick, 60050 - Date.now() % 60000);
}

/* --- player and timer, both shown in the middle pill --- */
let playing = 0, at = 99, ends = 0, counting = 0;
const LENGTH = 301;
const icon = (svg, id) => $('use', svg).setAttribute('href', `#i-${id}`);
const minutes = s => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
function name() {
  const left = Math.max(0, Math.ceil((ends - Date.now()) / 1000));
  label.textContent = ends ? minutes(left) : playing ? 'Clair de Lune' : section;
  $('.timer .left').textContent = ends ? minutes(left) : 'Timer';
}
$('#play').addEventListener('click', e => {
  const button = e.currentTarget;
  clearInterval(playing);
  playing = playing ? 0 : setInterval(() => {
    at = (at + 1) % LENGTH;
    $('.progress i').style.transform = `scaleX(${at / LENGTH})`;
  }, 1000);
  button.setAttribute('aria-pressed', String(!!playing));
  button.setAttribute('aria-label', playing ? 'Pause' : 'Play');
  icon(button, playing ? 'pause' : 'play');
  $('.bars').hidden = !playing;
  name();
});
$$('[data-minutes]').forEach(b => b.addEventListener('click', () => {
  clearInterval(counting);
  ends = Date.now() + b.dataset.minutes * 60000;
  counting = setInterval(() => {
    if (Date.now() >= ends) { clearInterval(counting); ends = 0; }
    name();
  }, 1000);
  name();
  if (opened) close();
}));

/* --- to-dos, which tick themselves off --- */
const done = task => { $(`[data-task=${task}]`).checked = true; };
$('.add').addEventListener('submit', e => {
  e.preventDefault();
  const input = $('input', e.target), text = input.value.trim();
  if (!text) return;
  const li = $('.todo li').cloneNode(true), box = $('input', li);
  box.checked = false;
  delete box.dataset.task;
  $('span', li).textContent = text;
  $('.todo').append(li);
  input.value = '';
});

/* --- quick settings --- */
const POWER = [['Balanced', 1], ['Power saver', 0.55], ['Performance', 1.6]];
let power = 0;
const act = {
  wifi(on, b) { icon($('#pill-wifi'), on ? 'wifi' : 'wifi-off'); icon(b, on ? 'wifi' : 'wifi-off'); $('small', b).textContent = on ? 'Lighthouse' : 'Off'; },
  bluetooth(on, b) { $('small', b).textContent = on ? 'Headphones' : 'Off'; },
  sound(on, b) { icon($('#pill-sound'), on ? 'sound' : 'sound-off'); icon(b, on ? 'sound' : 'sound-off'); $('small', b).textContent = on ? 'Speakers' : 'Muted'; },
  power(_, b) {
    power = (power + 1) % POWER.length;
    [$('small', b).textContent, speed] = POWER[power];
    b.setAttribute('aria-pressed', String(power > 0));
  },
  night(on) { $('#warm').classList.toggle('on', on); },
  quiet(on) { $('.quiet-mark').toggleAttribute('hidden', !on); },
};
$$('[data-toggle]').forEach(b => b.addEventListener('click', () => {
  const on = b.getAttribute('aria-pressed') !== 'true';
  b.setAttribute('aria-pressed', String(on));
  act[b.dataset.toggle](on, b);
  done('quick');
}));
function slide(id, use) {
  const input = $(id), box = input.parentElement;
  const show = () => {
    const part = (input.value - input.min) / (input.max - input.min);
    // Never shorter than the icon.
    box.style.setProperty('--at', `calc(40px + (100% - 40px) * ${part})`);
    box.classList.toggle('full', part > 0.86);
    $('output', box).textContent = `${input.value}%`;
    use(+input.value);
  };
  input.addEventListener('input', () => { show(); done('quick'); });
  show();
}
slide('#brightness', v => { $('#dim').style.opacity = (100 - v) / 100 * 0.8; });
slide('#glass', v => document.documentElement.style.setProperty('--glass', `${v}%`));

/* --- themes, with the colours Omarchy has for them --- */
const THEMES = {
  Everforest: ['#2d353b', '#21272c', '#d3c6aa', '#7fbbb3', '#dbbc7f'],
  'Tokyo Night': ['#1a1b26', '#13141c', '#a9b1d6', '#7aa2f7', '#ad8ee6'],
  Gruvbox: ['#282828', '#1e1e1e', '#d4be98', '#7daea3', '#e1875c'],
  Catppuccin: ['#1e1e2e', '#161622', '#cdd6f4', '#89b4fa', '#f5c2e7'],
  'Rosé Pine': ['#faf4ed', '#ede7e1', '#575279', '#56949f', '#ea9d34'],
  'Matte Black': ['#121212', '#0d0d0d', '#bebebe', '#e68e0d', '#8a8a8d'],
};
for (const [title, colours] of Object.entries(THEMES)) {
  const b = document.createElement('button');
  b.type = 'button';
  b.title = title;
  b.setAttribute('aria-label', title);
  b.setAttribute('aria-pressed', String(title === 'Everforest'));
  ['--a', '--b', '--c'].forEach((v, i) => b.style.setProperty(v, colours[[0, 3, 4][i]]));
  b.addEventListener('click', () => {
    ['--bg', '--deep', '--fg', '--accent', '--warm'].forEach((v, i) => document.documentElement.style.setProperty(v, colours[i]));
    document.documentElement.classList.toggle('light', title === 'Rosé Pine');
    $('meta[name=theme-color]').content = colours[1];
    $('#theme-name').textContent = title;
    $$('.themes button').forEach(o => o.setAttribute('aria-pressed', String(o === b)));
    done('theme');
  });
  $('.themes').append(b);
}

/* --- pictures of the panels: one frame that takes the size of what it shows --- */
const stage = $('.stage'), shape = $('.frame'), figures = $$('.frame figure'), tabs = $('.tabs');
const draw = () => {
  shape.style.width = `${wide.x}px`;
  shape.style.height = `${high.x}px`;
};
const wide = new Spring(0, draw), high = new Spring(0, draw);
let shown = figures[0];
const fit = f => {
  const [w, h] = f.dataset.size.split('x').map(Number), k = Math.min(1, stage.clientWidth / w);
  return [w * k, h * k];
};
function pick(f, spring) {
  shown = f;
  const [w, h] = fit(f);
  if (spring) { wide.go(w, spring); high.go(h, spring); } else { wide.jump(w); high.jump(h); }
  figures.forEach(o => o.classList.toggle('on', o === f));
  $$('button', tabs).forEach((b, i) => { b.setAttribute('aria-selected', String(figures[i] === f)); b.tabIndex = figures[i] === f ? 0 : -1; });
  $('.about').innerHTML = $('figcaption', f).innerHTML;
}
figures.forEach((f, i) => {
  const b = document.createElement('button');
  b.role = 'tab';
  b.id = `t-${f.id}`;
  b.textContent = $('figcaption', f).dataset.label;
  b.setAttribute('aria-controls', f.id);
  f.setAttribute('role', 'tabpanel');
  f.setAttribute('aria-labelledby', b.id);
  b.addEventListener('click', () => {
    pick(f, GROW);
    // On a phone the names are in one row that scrolls.
    tabs.scrollTo({ left: b.offsetLeft - (tabs.clientWidth - b.offsetWidth) / 2, behavior: still.matches ? 'auto' : 'smooth' });
  });
  b.addEventListener('keydown', e => {
    const by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (!by) return;
    e.preventDefault();
    const next = tabs.children[(i + by + figures.length) % figures.length];
    next.focus();
    next.click();
  });
  tabs.append(b);
});
new ResizeObserver(() => {
  figures.forEach(f => { f.style.width = `${fit(f)[0]}px`; });
  stage.style.height = `${Math.max(...figures.map(f => fit(f)[1]))}px`;
  pick(shown);
}).observe(stage);

/* --- download --- */
$$('.copy').forEach(b => b.addEventListener('click', async () => {
  const code = $('code', b.parentElement);
  try {
    await navigator.clipboard.writeText(code.textContent);
    b.textContent = 'Copied';
  } catch {
    getSelection().selectAllChildren(code);
    b.textContent = 'Press Ctrl+C';
  }
  setTimeout(() => { b.textContent = 'Copy'; }, 2000);
}));
const get = $('#get');
get.addEventListener('click', () => done('download'));
fetch(`https://api.github.com/repos/${REPO}/releases/latest`).then(async r => {
  if (r.status === 404) {
    // Nothing is published yet, so offer what there is.
    $('#ready h3').textContent = 'Get the source code';
    $('#ready-text').textContent = 'The finished program is not out yet. This is the source code as a zip file, with the same installer inside. Only a copy made with git can update itself.';
    $('#ready-steps').hidden = true;
    get.textContent = 'Download the source code';
    get.href = `https://github.com/${REPO}/archive/refs/heads/main.zip`;
    return;
  }
  if (!r.ok) return;
  const release = await r.json(), file = release.assets.find(a => a.name === 'hyprisle-x86_64');
  if (!file) return;
  get.href = file.browser_download_url;
  get.textContent = `Download ${release.tag_name.replace(/^v/, '')} (${Math.round(file.size / 1e6)} MB)`;
}).catch(() => {}); // The link to all releases stays.

/* --- the beginning --- */
cover();
// With room beside the headline, one panel opens by itself to show what the pills do.
if (innerWidth >= 1100 && innerHeight >= 640 && scrollY < 40 && !location.hash) {
  document.fonts.ready.then(() => setTimeout(() => { if (!opened && scrollY < 40) open(pods[2], false); }, 650));
}
