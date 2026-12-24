import { hang, spring, velvet } from './curtain.js';
import { SPEECH, layout, paint } from './desktop.js';

const one = (selector) => document.querySelector(selector);
const all = (selector) => [...document.querySelectorAll(selector)];
const mix = (from, to, share) => from + (to - from) * share;
const clamp = (value) => Math.min(1, Math.max(0, value));
const rise = (from, to, value) => {
  const share = clamp((value - from) / (to - from));
  return share * share * (3 - 2 * share);
};

const page = document.documentElement;
const still = matchMedia('(prefers-reduced-motion: reduce)');
const roomy = matchMedia('(min-height: 540px)');
const coarse = matchMedia('(pointer: coarse)');
const slim = matchMedia('(max-width: 860px)');

const story = one('[data-story]');
const hero = one('[data-hero]');
const mac = one('[data-mac]');
const front = one('[data-front]');
const behind = one('[data-behind]');
const lineup = one('[data-lines]');
const finale = one('[data-finale]');
const lines = all('[data-lines] li');
const switcher = one('[data-users]');
const users = all('[data-users] button');
const pause = one('[data-pause]');

const CHAPTERS = [0.13, 0.34, 0.56, 0.78];

const red = velvet();
const softly = { stiffness: 34, damping: 8.5 };
const scroll = spring(0, { stiffness: 170, damping: 26 });

const stage = hang(one('[data-velvet]'), {
  picture: red,
  drawn: () => {
    const aside = rise(0, 0.2, scroll.value);
    return slim.matches
      ? [mix(0.12, 0.06, aside), 0.03, 0.05]
      : [mix(0.44, 0.26, aside), mix(0.12, 0.08, aside), mix(0.17, 0.11, aside)];
  },
  pleats: () => (slim.matches ? 5 : 9),
  slack: 1,
  sharpness: 1,
  open: 0,
  feel: softly,
});

const closing = hang(one('[data-closing]'), {
  picture: red,
  drawn: () => (slim.matches ? [0.2, 0.08, 0.1] : [0.5, 0.14, 0.2]),
  pleats: () => (slim.matches ? 5 : 10),
  slack: 1,
  sharpness: 1,
  open: 1,
  feel: softly,
});

const paper = document.createElement('canvas');
const desktop = hang(front, {
  picture: paper,
  drawn: () => [0.13, 0.11, 0.12],
  pleats: () => 7,
  slack: 0,
  sharpness: 2,
  open: 0,
  feel: { stiffness: 70, damping: 14 },
});

stage?.print();
closing?.print();

const writing = { typed: 46, replies: 0, caret: true, time: 0 };
let printed = '';

function print() {
  const busy = writing.replies === 1 ? Math.floor(writing.time * 24) : 0;
  const key = [Math.floor(writing.typed), writing.replies, writing.caret, busy].join();
  if (!desktop || key === printed) return;
  printed = key;
  paint(paper, slim.matches, { ...writing, typed: Math.floor(writing.typed) });
  desktop.print();
}

const ROUND = 9;
const DEEDS = [
  { at: 0.5, go: '[data-plus]', press: 1.5 },
  { at: 1.6, go: '[data-plus]', press: 2.1 },
  { at: 2.5, go: '[data-slot]', press: 3.5 },
  { at: 4, go: '[data-book]', press: 5 },
  { at: 5.9, go: null },
];

const agent = {
  clock: 0,
  x: spring(66, { stiffness: 60, damping: 13 }),
  y: spring(80, { stiffness: 46, damping: 12 }),
};

function aim(selector) {
  if (!selector) return slim.matches ? [74, 84] : [66, 80];
  const [box, frame] = [one(selector).getBoundingClientRect(), behind.getBoundingClientRect()];
  return [
    ((box.left + box.width * 0.55 - frame.left) / frame.width) * 100,
    ((box.top + box.height * 0.6 - frame.top) / frame.height) * 100,
  ];
}

function act(seconds) {
  agent.clock = (agent.clock + seconds) % ROUND;
  const clock = agent.clock;
  const pressed = DEEDS.filter((deed) => clock >= deed.press);
  const deed = DEEDS.findLast((each) => clock >= each.at);
  [agent.x.goal, agent.y.goal] = aim(deed?.go);
  const [x, y] = [agent.x.step(seconds), agent.y.step(seconds)];
  one('[data-pointer]').style.transform = `translate(${x}cqw, ${y}cqh)`;

  one('[data-guests]').textContent = 2 + pressed.filter((each) => each.go === '[data-plus]').length;
  one('[data-slot]').classList.toggle('on', clock >= 3.5);
  one('[data-book]').classList.toggle('done', clock >= 5.15);
  for (const target of ['[data-plus]', '[data-slot]', '[data-book]']) {
    const down = DEEDS.some(
      (each) => each.go === target && clock >= each.press && clock < each.press + 0.14,
    );
    one(target).classList.toggle('press', down);
  }
  one('[data-flash]').style.opacity = clock >= 6.9 ? Math.max(0, 0.75 - (clock - 6.9) * 2) : 0;
}

let calm = !page.classList.contains('live');
const DONE = 6.4;

function begin() {
  agent.clock = paused ? DONE : 0;
  if (!paused) return;
  const [x, y] = aim();
  agent.x.jump(x);
  agent.y.jump(y);
}

let lift = 0;

function level() {
  lift = mac.offsetTop - lineup.offsetTop - lineup.offsetHeight - (slim.matches ? 16 : 8);
}

function measure() {
  for (const cloth of [stage, closing, desktop]) cloth?.fit();
  const { width, height } = layout(slim.matches);
  const scale = front.clientWidth / width;
  const sharp = Math.min(devicePixelRatio, 2);
  paper.width = Math.round(width * scale * sharp);
  paper.height = Math.round(height * scale * sharp);
  printed = '';
  level();
}

const progress = () => clamp(scrollY / (story.offsetHeight - innerHeight));

function scene(at) {
  const leaving = rise(0.015, 0.1, at);
  hero.style.opacity = 1 - rise(0.01, 0.07, at);
  hero.style.transform = `translateY(${-leaving * 90}px)`;
  hero.inert = at > 0.07;
  const settled = rise(0, 0.13, at);
  mac.style.transform = `translateY(${-settled * lift}px) scale(${mix(0.94, 1, settled)})`;
  switcher.style.opacity = rise(0.09, 0.14, at);
  switcher.inert = at < 0.1;
  const chapter = CHAPTERS.findLastIndex((start) => at >= start - 0.03);
  lines.forEach((line, i) => {
    line.classList.toggle('on', i === chapter);
    line.classList.toggle('past', i < chapter);
  });
  const shown = chapter === 1 || chapter === 2;
  users.forEach((user, i) => user.setAttribute('aria-pressed', String(shown === (i === 1))));
}

function peek(time) {
  const turn = time % 6.5;
  return turn > 2.6 && turn < 4.7 ? 0.2 : 0;
}

let before = 0;
let frame = 0;
let began = null;
let clock = 0;
let paused = false;
let closed = 0;
let sway = 0;
let moved = scrollY;
let drawnBack = false;

function tick(now) {
  const seconds = Math.min(0.05, (now - before) / 1000);
  before = now;
  began ??= now;
  const time = (now - began) / 1000;
  if (!paused) clock += seconds;
  const kick = (scrollY - moved) / innerHeight;
  moved = scrollY;

  if (story.getBoundingClientRect().bottom > 0) {
    scroll.goal = progress();
    const at = scroll.step(seconds);
    scene(at);
    if (stage) {
      stage.top.goal = time > 0.2 ? 1 : 0;
      stage.hem.speed -= kick * 1.6;
      stage.draw(seconds, clock);
    }
    const parted = rise(0.3, 0.38, at) - rise(0.75, 0.82, at);
    const waiting = at < 0.06 && clock > 2 && !paused ? peek(clock) : 0;
    if (parted > 0.3 && !drawnBack) begin();
    drawnBack = parted > 0.3;
    act(paused ? 0 : seconds);
    writing.time = clock;
    writing.caret = paused || clock % 1.1 < 0.65;
    writing.replies = at > 0.79 ? 2 : at > 0.2 ? 1 : 0;
    if (parted < 0.2 && !paused)
      writing.typed = Math.min(SPEECH.length, writing.typed + seconds * 13);
    print();
    if (desktop) {
      desktop.top.goal = Math.max(parted, waiting) || -0.03;
      desktop.draw(seconds, clock);
    } else {
      front.style.display = 'none';
    }
  }

  const end = finale.getBoundingClientRect();
  if (closing && end.top < innerHeight) {
    closing.top.goal = end.top < innerHeight * 0.45 ? 0 : 1;
    closing.hem.speed -= kick * 1.2;
    closed = Math.abs(kick) > 0.001 ? 0 : closed + seconds;
    if (!paused) sway += seconds * clamp(2 - closed / 2);
    closing.draw(seconds, sway);
  }
  page.classList.add('ready');
}

function loop(now) {
  try {
    tick(now);
    frame = requestAnimationFrame(loop);
  } catch (error) {
    page.classList.remove('scripted', 'live');
    unset();
    console.error(error);
  }
}

function unset() {
  for (const part of [hero, mac, switcher]) {
    part.removeAttribute('style');
    part.inert = false;
  }
}

function rest() {
  unset();
  measure();
  stage?.set(1);
  stage?.draw(0, 0);
  closing?.set(0);
  closing?.draw(0, 0);
  agent.clock = DONE;
  agent.x.jump(aim()[0]);
  agent.y.jump(aim()[1]);
  act(0);
  Object.assign(writing, { typed: SPEECH.length, replies: 1, caret: false });
  print();
  show('2', 0.86);
}

function show(chapter, open) {
  desktop?.set(open);
  desktop?.draw(0, 0);
  users.forEach((user) =>
    user.setAttribute('aria-pressed', String(user.dataset.chapter === chapter)),
  );
}

users.forEach((user) =>
  user.addEventListener('click', () => {
    const { chapter } = user.dataset;
    if (calm) return show(chapter, chapter === '0' ? 0 : 1);
    const top = (CHAPTERS[chapter] + 0.07) * (story.offsetHeight - innerHeight);
    scrollTo({ top, behavior: 'smooth' });
  }),
);

pause.addEventListener('click', () => {
  paused = !paused;
  page.classList.toggle('paused', paused);
  pause.setAttribute('aria-label', `${paused ? 'Play' : 'Pause'} the moving picture`);
});

const choices = all('[data-switch] button');
const panels = all('[data-switch] img');

function choose(index) {
  choices.forEach((choice, i) => choice.setAttribute('aria-pressed', String(i === index)));
  panels.forEach((panel, i) => panel.classList.toggle('on', i === index));
}

function reveal(choice) {
  const [from, to] = [choice.getBoundingClientRect(), one('.panels').getBoundingClientRect()];
  const hidden = Math.min(to.bottom + 16 - innerHeight, from.top - 90);
  if (hidden > 0) scrollBy({ top: hidden, behavior: calm ? 'auto' : 'smooth' });
}

choices.forEach((choice, index) =>
  choice.addEventListener('click', () => {
    choose(index);
    if (slim.matches) reveal(choice);
  }),
);

let width = innerWidth;

function start() {
  width = innerWidth;
  calm = still.matches || !roomy.matches;
  page.classList.toggle('live', !calm);
  cancelAnimationFrame(frame);
  if (calm) {
    rest();
    page.classList.add('ready');
    return;
  }
  measure();
  scroll.jump(progress());
  frame = requestAnimationFrame((now) => {
    before = now;
    loop(now);
  });
}

const refit = () => (calm ? rest() : measure());

await Promise.race([
  document.fonts.load('450 20px Figtree').catch(() => {}),
  new Promise((done) => setTimeout(done, 1500)),
]);
start();
addEventListener('resize', refit);
new ResizeObserver(level).observe(hero);
document.fonts.addEventListener('loadingdone', refit);
still.addEventListener('change', start);
roomy.addEventListener('change', () => {
  if (!coarse.matches || innerWidth !== width) start();
});
