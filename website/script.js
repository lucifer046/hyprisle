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
const link = $('.pod.link'), ring = $('.pod.ring');
const pods = $$('.pod[data-pod]').map(el => {
  const pod = { el, rest: $('.rest', el), panel: $('.panel', el), button: $('.opener', el), side: el.dataset.side };
  const show = () => {
    const h = Math.max(pod.h.x, 8);
    el.style.width = `${Math.max(pod.w.x, 8)}px`;
    el.style.height = `${h}px`;
    el.style.borderRadius = `${Math.min(28, h / 2)}px`;
    // The pill beside it makes room.
    if (pod.side === 'right') link.style.right = `${pod.w.x + 10}px`;
    if (pod.side === 'left') ring.style.left = `${pod.w.x + 10}px`;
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
  const left = place(pods[0]);
  ring.classList.toggle('covered', hits([left[1], left[1] + 90], place(pods[1])) || (opened === pods[2] && hits([left[1], left[1] + 90], right)));
}
addEventListener('resize', () => { if (opened) size(opened, FOLLOW); cover(); });
addEventListener('keydown', e => { if (e.key === 'Escape') close(); });
addEventListener('pointerdown', e => { if (opened && !opened.el.contains(e.target)) close(false); });
addEventListener('scroll', () => { if (opened && Math.abs(scrollY - openedAt) > 260) close(false); }, { passive: true });
$$('#panel-start a').forEach(a => a.addEventListener('click', () => close(false)));

/* --- a coloured shape that slides to what is chosen --- */
function marker(el) {
  const show = () => Object.assign(el.style, { translate: `${x.x}px ${y.x}px`, width: `${w.x}px`, height: `${h.x}px` });
  const [x, y, w, h] = [0, 0, 0, 0].map(v => new Spring(v, show));
  return (to, slide = true) => [[x, to.offsetLeft], [y, to.offsetTop], [w, to.offsetWidth], [h, to.offsetHeight]].forEach(([s, v]) => (slide && w.x ? s.go(v, FOLLOW) : s.jump(v)));
}

/* --- where on the page you are --- */
const label = $('.now'), spaces = $$('.spaces a'), space = marker($('.spaces .marker'));
let section = 'Hyprisle', over = '';
const seen = new IntersectionObserver(list => {
  for (const { target, isIntersecting } of list) {
    if (!isIntersecting) continue;
    section = target.dataset.name;
    spaces.forEach(a => {
      if (a.hash !== `#${target.id}`) return a.removeAttribute('aria-current');
      a.setAttribute('aria-current', 'true');
      space(a);
    });
    name();
  }
}, { rootMargin: '-45% 0px -54% 0px' });
$$('main section').forEach(s => seen.observe(s));
// The middle pill says where a number leads.
spaces.forEach(a => {
  a.addEventListener('pointerenter', () => { over = a.getAttribute('aria-label'); name(); });
  a.addEventListener('pointerleave', () => { over = ''; name(); });
});
// 1 to 4 go to a section, as they go to a workspace on the desktop.
addEventListener('keydown', e => {
  if (e.ctrlKey || e.altKey || e.metaKey || e.target.matches('input:not([type=checkbox]):not([type=range])')) return;
  const to = spaces[e.key - 1];
  if (to) { close(false); to.click(); }
});
const read = () => {
  const part = Math.round(100 * scrollY / Math.max(1, document.documentElement.scrollHeight - innerHeight));
  ring.style.setProperty('--read', part);
  $('span', ring).textContent = `${part}%`;
};
addEventListener('scroll', read, { passive: true });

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
let told = '', telling = 0, quiet = false;
const mark = $('.mark');
// The middle pill says for a moment what happened.
function tell(text) {
  clearTimeout(telling);
  told = text;
  telling = setTimeout(() => { told = ''; name(); }, 2200);
  name();
}
let playing = 0, at = 99, ends = 0, counting = 0;
const LENGTH = 301;
const icon = (svg, id) => $('use', svg).setAttribute('href', `#i-${id}`);
const minutes = s => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
function name() {
  const left = Math.max(0, Math.ceil((ends - Date.now()) / 1000));
  label.textContent = told || over || (ends ? minutes(left) : playing ? 'Clair de Lune' : section);
  mark.toggleAttribute('hidden', !told && !quiet);
  icon(mark, told ? 'check' : 'quiet');
  $('.timer .left').textContent = ends ? minutes(left) : 'Timer';
}
$('#play').addEventListener('click', e => {
  const button = e.currentTarget;
  clearInterval(playing);
  playing = playing ? 0 : setInterval(() => {
    at = (at + 1) % LENGTH;
    $('.progress i').style.transform = `scaleX(${at / LENGTH})`;
    $('#at').textContent = minutes(at);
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
    if (Date.now() >= ends) { clearInterval(counting); ends = 0; tell('Time is up'); }
    name();
  }, 1000);
  name();
  if (opened) close();
}));

/* --- to-dos, which tick themselves off --- */
const count = () => { $('#open-count').textContent = $$('.todo input:not(:checked)').length; };
const done = task => { $(`[data-task=${task}]`).checked = true; count(); };
$('.todo').addEventListener('change', count);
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
  count();
});

/* --- quick settings --- */
const POWER = [['Balanced', 1], ['Power saver', 0.55], ['Performance', 1.6]];
let power = 0;
const act = {
  wifi(on, b) { icon($('#pill-wifi'), on ? 'wifi' : 'wifi-off'); icon(b, on ? 'wifi' : 'wifi-off'); $('small', b).textContent = on ? 'Lighthouse' : 'Off'; $('.lighthouse').classList.toggle('dark', !on); },
  bluetooth(on, b) { $('small', b).textContent = on ? 'Headphones' : 'Off'; },
  sound(on, b) { icon($('#pill-sound'), on ? 'sound' : 'sound-off'); icon(b, on ? 'sound' : 'sound-off'); $('small', b).textContent = on ? 'Speakers' : 'Muted'; },
  power(_, b) {
    power = (power + 1) % POWER.length;
    [$('small', b).textContent, speed] = POWER[power];
    b.setAttribute('aria-pressed', String(power > 0));
  },
  night(on) { $('#warm').classList.toggle('on', on); },
  quiet(on) { quiet = on; name(); },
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

/* --- themes, with the colours Omarchy has for them: window, darker, text, accent, and what the sky is lit with --- */
const THEMES = {
  Ethereal: ['#060b1e', '#060b1e', '#ffcead', '#7d82d9', '#eb8b54', '#ffcead'],
  'Tokyo Night': ['#1a1b26', '#13141c', '#c0caf5', '#7aa2f7', '#f7768e', '#ffd2b8'],
  Catppuccin: ['#1e1e2e', '#161622', '#cdd6f4', '#89b4fa', '#f5c2e7', '#f9e2af'],
  Gruvbox: ['#282828', '#1e1e1e', '#d4be98', '#7daea3', '#e1875c', '#e8c48a'],
  'Rosé Pine': ['#faf4ed', '#ede7e1', '#575279', '#4a7f89', '#ea9d34', '#fff3dc'],
  'Matte Black': ['#121212', '#0d0d0d', '#d6d6d6', '#e68e0d', '#d35f5f', '#ffc107'],
};
const COLOURS = ['--bg', '--deep', '--fg', '--accent', '--warm', '--sun'];
let theme = 'ethereal';
const slug = title => title.toLowerCase().replace('é', 'e').replace(' ', '-');
const pictures = () => $$('.frame img').forEach(i => { i.src = i.src.replace(/panels\/[^/]+/, `panels/${theme}`); });
function wear(title) {
  theme = slug(title);
  COLOURS.forEach((v, i) => document.documentElement.style.setProperty(v, THEMES[title][i]));
  document.documentElement.classList.toggle('light', title === 'Rosé Pine');
  $('meta[name=theme-color]').content = THEMES[title][1];
  $$('.theme-name').forEach(n => { n.textContent = title; });
  $$('.themes button').forEach(b => b.setAttribute('aria-pressed', String(b.title === title)));
  pictures();
}
for (const box of $$('.themes')) for (const [title, colours] of Object.entries(THEMES)) {
  const b = document.createElement('button');
  b.type = 'button';
  b.title = title;
  b.setAttribute('aria-label', title);
  b.setAttribute('aria-pressed', String(title === 'Ethereal'));
  ['--a', '--b', '--c'].forEach((v, i) => b.style.setProperty(v, colours[[0, 3, 5][i]]));
  b.addEventListener('click', () => { wear(title); tell(title); done('theme'); });
  box.append(b);
}

/* --- pictures of the panels: one frame that takes the size of what it shows --- */
const stage = $('.stage'), shape = $('.frame'), figures = $$('.frame figure'), tabs = $('.tabs');
const draw = () => {
  shape.style.width = `${wide.x}px`;
  shape.style.height = `${high.x}px`;
};
const wide = new Spring(0, draw), high = new Spring(0, draw);
let shown = figures[0];
const chosen = marker($('.marker', tabs));
const fit = f => {
  const [w, h] = f.dataset.size.split('x').map(Number), k = Math.min(1, stage.clientWidth / w);
  return [w * k, h * k];
};
function pick(f, spring) {
  shown = f;
  const [w, h] = fit(f);
  if (spring) { wide.go(w, spring); high.go(h, spring); } else { wide.jump(w); high.jump(h); }
  figures.forEach(o => o.classList.toggle('on', o === f));
  $$('button', tabs).forEach((b, i) => {
    const on = figures[i] === f;
    b.setAttribute('aria-selected', String(on));
    b.tabIndex = on ? 0 : -1;
    if (on) chosen(b, !!spring);
  });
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
    const next = $$('button', tabs)[(i + by + figures.length) % figures.length];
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

/* --- installing --- */
$$('.copy').forEach(b => b.addEventListener('click', async () => {
  const code = $('code', b.parentElement), says = $('span', b);
  try {
    await navigator.clipboard.writeText(code.textContent);
    says.textContent = 'Done';
    icon(b, 'check');
    tell('Copied');
  } catch {
    getSelection().selectAllChildren(code);
    tell('Press Ctrl+C');
  }
  if (b.closest('.line')) done('copy');
  setTimeout(() => { says.textContent = 'Copy'; icon(b, 'copy'); }, 2200);
}));
fetch(`https://api.github.com/repos/${REPO}/releases/latest`).then(r => r.ok ? r.json() : null).then(release => {
  const file = release?.assets.find(a => a.name === 'hyprisle-x86_64');
  if (!file) return;
  $('#get').href = file.browser_download_url;
  $('#get').textContent = `the program on its own (${Math.round(file.size / 1e6)} MB)`;
  $('#version').textContent = `Version ${release.tag_name.replace(/^v/, '')}, free under GPL-3.0`;
}).catch(() => {}); // The link to the newest release stays.

/* --- the beginning --- */
cover();
read();
// With room beside the headline, one panel opens by itself to show what the pills do.
if (innerWidth >= 1100 && innerHeight >= 640 && scrollY < 40 && !location.hash) {
  document.fonts.ready.then(() => setTimeout(() => { if (!opened && scrollY < 40) open(pods[2], false); }, 650));
}
