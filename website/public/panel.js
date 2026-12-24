import { hang, spring } from './curtain.js';
import { SPEECH, layout, paint } from './desktop.js';

const page = document.documentElement;
const still = matchMedia('(prefers-reduced-motion: reduce)');
const slim = matchMedia('(max-width: 860px)');
const small = matchMedia('(max-width: 600px)');
const beside = matchMedia('(min-width: 560px) and (max-width: 860px) and (max-height: 540px)');
const theatre = document.querySelector('[data-theatre]');
const part = (name, within = theatre) => within.querySelector(`[data-${name}]`);

const APP = 'Harbour Sauna';
const WIDE = { ...layout(false), paper: [52, 92, 480, 640], chat: [416, 150, 424, 520] };
const RATE = 18;
const COUNTS = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight'];
const ASKS = [
  {
    words: 'Can you check that booking works in my new app?',
    want: { name: 'Elias', guests: 4, slot: '18:30' },
    price: () => RATE * 2,
  },
  {
    words: 'I fixed the price. Can you try it again?',
    want: { name: 'Nora', guests: 3, slot: '20:00' },
    price: (guests) => RATE * guests,
  },
];

const glass = part('glass');
const cloth = part('cloth');
const room = part('room');
const opener = part('opener');
const panel = part('panel');
const main = part('lead');
const secondary = part('agent');
const said = part('said');
const halt = part('halt');
const list = part('recent');
const choices = [...document.querySelectorAll('[data-choice]')];

const copy = room.cloneNode(true);
['data-room', 'role', 'aria-label'].forEach((name) => copy.removeAttribute(name));
part('picture').append(copy);
const rooms = [room, copy];
const each = (name, change) => rooms.forEach((place) => change(part(name, place)));

const paper = document.createElement('canvas');
const curtain = hang(cloth, {
  picture: paper,
  drawn: () => (slim.matches ? [0.05, 0.035, 0.04] : [0.1, 0.08, 0.09]),
  pleats: () => 7,
  slack: 0,
  sharpness: 2,
  open: 0,
  feel: { stiffness: 70, damping: 14 },
});

const fresh = () => ({ name: '', guests: 2, slot: null, booked: false, unsure: false });
const now = { open: false, wide: false, stopped: false, held: false, resting: false };
const app = { x: 0, y: 0 };
const smooth = (value) => spring(value, { stiffness: 60, damping: 13 });
const theirs = { x: smooth(58), y: smooth(86) };
const mine = { x: smooth(62), y: smooth(74) };

let booking = fresh();
let round = 0;
let step = null;
let shot = false;
let replies = 1;
let answer = [];
let changed = false;
let promised = false;
let doing = 'Looking at the screen';
let recent = [{ words: `Opened ${APP}`, yours: false, at: performance.now() }];

const ask = () => ASKS[round % ASKS.length];
const price = () => ask().price(booking.guests);
const guests = () => `${COUNTS[booking.guests]} ${booking.guests === 1 ? 'guest' : 'guests'}`;

function fold(text) {
  const lines = [''];
  for (const word of text.split(' ')) {
    const longer = `${lines.at(-1)} ${word}`.trim();
    if (longer.length > 34) lines.push(word);
    else lines[lines.length - 1] = longer;
  }
  return lines;
}

function finding() {
  if (price() !== RATE * booking.guests)
    return `Booking works. One bug: the price stays at €${price()} for ${guests()}.`;
  return `Booking works, and the price is right: €${price()} for ${guests()}.`;
}

function say(words) {
  said.textContent = words;
}

function note(words, yours = false) {
  const last = recent[0];
  if (last?.words === words && last.yours === yours) last.at = performance.now();
  else recent = [{ words, yours, at: performance.now() }, ...recent].slice(0, 3);
  enter();
}

function enter() {
  list.replaceChildren(
    ...recent.map(({ words, yours, at }) => {
      const row = document.createElement('li');
      const [what, when] = [document.createElement('span'), document.createElement('time')];
      const ago = Math.floor((performance.now() - at) / 1000);
      what.textContent = words;
      when.textContent = ago < 1 ? 'now' : ago < 60 ? `${ago} s` : `${Math.floor(ago / 60)} min`;
      row.classList.toggle('yours', yours);
      row.append(what, when);
      return row;
    }),
  );
}

function fill() {
  each('name', (field) => {
    if (field.value !== booking.name) field.value = booking.name;
  });
  each('guests', (count) => (count.textContent = booking.guests));
  each('price', (total) => (total.textContent = `€${price()}`));
  each('book', (button) => {
    button.textContent = booking.unsure
      ? 'Pick a time first'
      : booking.booked
        ? `Booked, Saturday ${booking.slot}`
        : 'Book';
    button.classList.toggle('done', booking.booked);
    button.classList.toggle('unsure', booking.unsure);
  });
  for (const place of rooms)
    place
      .querySelectorAll('[data-slot]')
      .forEach((slot) =>
        slot.setAttribute('aria-pressed', String(slot.dataset.slot === booking.slot)),
      );
}

const DEEDS = {
  more: () => (booking.guests = Math.min(8, booking.guests + 1)),
  fewer: () => (booking.guests = Math.max(1, booking.guests - 1)),
  book: () => {
    booking.unsure = !booking.slot;
    booking.booked = Boolean(booking.slot);
  },
};

function edit(change) {
  Object.assign(booking, { booked: false, unsure: false });
  change();
  fill();
}

function press(name, label, change) {
  return {
    go: name,
    say: `Clicking ${label} in ${APP}`,
    did: `Clicked ${label} in ${APP}`,
    at: 1,
    length: 1.5,
    run: () => edit(change),
  };
}

function type(name) {
  const from = booking.name.length;
  const wait = still.matches ? 0 : 0.17;
  return {
    go: 'name',
    say: `Typing into Name in ${APP}`,
    did: `Typed into Name in ${APP}`,
    at: 1.1 + wait * (name.length - from),
    length: 1.6 + wait * (name.length - from),
    each: (clock) => {
      const letters = wait ? Math.floor((clock - 1.1) / wait) : clock >= 1.1 ? name.length : 0;
      const written = name.slice(0, from + Math.max(0, letters));
      if (written !== booking.name) edit(() => (booking.name = written));
    },
  };
}

const look = () => ({ say: 'Looking at the screen', at: 0, length: 1.3 });

const shoot = () => ({
  say: 'Taking a screenshot',
  did: 'Took a screenshot',
  at: 0.8,
  length: 1.7,
  run: () => (shot = true),
  flash: !still.matches,
});

const report = () => ({
  say: 'Answering in your chat',
  at: 0,
  length: 7.5,
  run: () => {
    answer = fold(finding());
    replies = 2;
    if (promised) say(`Your agent answers: ${finding()}`);
    promised = false;
  },
  after: () => {
    round += 1;
    booking = fresh();
    shot = false;
    replies = 1;
    step = look();
    fill();
  },
});

function plan() {
  const { want } = ask();
  if (booking.booked) return shot ? report() : shoot();
  if (want.name.startsWith(booking.name) && booking.name !== want.name) return type(want.name);
  if (booking.guests < want.guests) return press('more', '+', DEEDS.more);
  if (booking.guests > want.guests) return press('fewer', '−', DEEDS.fewer);
  if (booking.slot !== want.slot)
    return press(`slot="${want.slot}"`, want.slot, () => (booking.slot = want.slot));
  return press('book', 'Book', DEEDS.book);
}

function middle(target) {
  const [box, frame] = [target.getBoundingClientRect(), room.getBoundingClientRect()];
  return [
    ((box.left + box.width * 0.55 - frame.left) / frame.width) * 100,
    ((box.top + box.height * 0.6 - frame.top) / frame.height) * 100,
  ];
}

function send(pointer, [x, y]) {
  if (still.matches) {
    pointer.x.jump(x);
    pointer.y.jump(y);
  }
  [pointer.x.goal, pointer.y.goal] = [x, y];
}

function settle() {
  for (const { x, y } of [theirs, mine]) x.speed = y.speed = 0;
}

function begin(next) {
  step = { clock: 0, ...next };
  doing = step.say;
  send(theirs, step.go ? middle(part(step.go, room)) : slim.matches ? [86, 88] : [60, 88]);
  tell();
}

function mark() {
  const down = step?.go && step.clock >= step.at && step.clock < step.at + 0.14 && !step.each;
  for (const place of rooms) {
    place.querySelectorAll('.press').forEach((old) => old.classList.remove('press'));
    if (down) part(step.go, place).classList.add('press');
    part('name', place).classList.toggle('writing', Boolean(step?.each) && step.clock > 0.9);
    part('flash', place).style.opacity =
      step?.flash && step.clock > step.at ? Math.max(0, 0.7 - (step.clock - step.at) * 1.8) : 0;
  }
}

function work(seconds) {
  if (!step) begin(plan());
  step.clock += seconds;
  step.each?.(step.clock);
  if (!step.ran && step.clock >= step.at) {
    step.ran = true;
    step.run?.();
    if (step.did) note(step.did);
  }
  mark();
  if (step.clock < step.length) return;
  const { after } = step;
  step = null;
  after?.();
  if (step) begin(step);
}

function tell() {
  const word = now.held ? 'You have control' : now.stopped ? 'Stopped' : 'Working';
  const line = now.held
    ? slim.matches && !beside.matches
      ? 'The agent waits. Tap in the window above.'
      : 'The agent waits'
    : now.stopped
      ? 'Resume when you’re ready'
      : doing;
  part('word').textContent = word;
  part('line').textContent = line;
}

function show() {
  theatre.classList.toggle('shown', now.open);
  theatre.classList.toggle('halted', now.stopped && !now.held);
  theatre.classList.toggle('held', now.held);
  theatre.classList.toggle('resting', now.resting);
  opener.setAttribute('aria-expanded', String(now.open));
  panel.inert = !now.open;
  room.inert = !now.held;
  halt.setAttribute('aria-label', `${now.resting ? 'Play' : 'Pause'} the moving picture`);
  secondary.textContent = now.stopped ? 'Resume' : 'Stop';
  main.textContent = now.held ? 'Give Back' : now.wide ? 'Take Control' : 'Open Backstage';
  each('theirs', (pointer) => {
    pointer.querySelector('span').textContent = now.stopped
      ? 'Stopped'
      : now.held
        ? 'Waiting'
        : 'Your agent';
  });
  const current = now.held ? 'control' : now.stopped ? 'stop' : now.open ? 'watch' : '';
  for (const choice of choices) {
    const { choice: name } = choice.dataset;
    choice.parentElement.classList.toggle('on', name === current);
    if (name === 'stop') choice.textContent = now.stopped ? 'Resume' : 'Stop';
    if (name === 'control') choice.textContent = now.held ? 'Give back' : 'Take control';
  }
  tell();
  wake();
}

function change(next, words) {
  Object.assign(now, { resting: false }, next);
  show();
  say(words);
}

function open() {
  change(
    { open: true },
    `The panel is open. ${now.stopped ? 'Agents are stopped.' : 'Your agent is working.'}`,
  );
  if (slim.matches && document.activeElement === opener) panel.focus({ preventScroll: true });
}

function shut() {
  const inside = panel.contains(document.activeElement);
  change({ open: false, wide: false }, 'The panel is closed.');
  if (inside) opener.focus({ preventScroll: true });
}

function widen() {
  change(
    { open: true, wide: true },
    'Your desktop draws aside. You see the whole hidden desktop, live.',
  );
}

function stop() {
  settle();
  if (now.held) release();
  note('You stopped the agent', true);
  change({ open: true, stopped: true }, 'Stopped. The agent does nothing until you press Resume.');
}

function resume() {
  settle();
  promised = true;
  note('You let the agent go on', true);
  change({ stopped: false }, 'Working again. The agent goes on where it stopped.');
}

function take() {
  settle();
  changed = false;
  send(theirs, slim.matches ? [87, 8] : [55, 86]);
  const [x, y] = small.matches || beside.matches ? [43, 27] : slim.matches ? [72, 13] : [60, 74];
  mine.x.jump(x);
  mine.y.jump(y);
  change(
    { open: true, wide: true, held: true },
    'You have control. The agent waits. The booking window comes after this panel: you can move it, type and press its buttons.',
  );
}

function release() {
  if (room.contains(document.activeElement)) main.focus({ preventScroll: true });
  if (changed) {
    step = null;
    shot = false;
    replies = 1;
    begin(look());
  } else if (step?.go) send(theirs, middle(part(step.go, room)));
  promised = true;
  now.held = false;
}

function give() {
  release();
  settle();
  change(
    { wide: false },
    now.stopped
      ? 'You gave control back. The agent is still stopped.'
      : 'You gave control back. The agent looks at the screen and goes on.',
  );
}

function reveal() {
  const { top } = theatre.getBoundingClientRect();
  const { bottom } = (slim.matches ? theatre : glass).getBoundingClientRect();
  const hidden = Math.min(bottom + (slim.matches ? 0 : 24) - innerHeight, top - 72);
  if (hidden > 0) scrollBy({ top: hidden, behavior: still.matches ? 'auto' : 'smooth' });
}

const CHOICES = {
  watch: () =>
    now.held
      ? give()
      : !now.open
        ? open()
        : now.wide
          ? change({ wide: false }, 'Your desktop is back in front.')
          : widen(),
  stop: () => (now.stopped ? resume() : stop()),
  control: () => (now.held ? give() : take()),
};

opener.addEventListener('click', () => {
  if (now.held) return give();
  now.open ? shut() : open();
  reveal();
});
part('shut').addEventListener('click', shut);
secondary.addEventListener('click', () => (now.stopped ? resume() : stop()));
main.addEventListener('click', () => (now.held ? give() : now.wide ? take() : widen()));
choices.forEach((choice) =>
  choice.addEventListener('click', () => {
    CHOICES[choice.dataset.choice]();
    reveal();
  }),
);
halt.addEventListener('click', () => {
  now.resting = !now.resting;
  show();
});

addEventListener('keydown', (event) => {
  if (event.key !== 'Escape') return;
  if (now.held && event.ctrlKey && event.shiftKey) {
    event.preventDefault();
    give();
  } else if (now.open && !now.held && theatre.contains(document.activeElement)) shut();
});

function yours(words) {
  changed = true;
  note(`You ${words}`, true);
}

room.addEventListener('click', ({ target }) => {
  const button = target.closest('button');
  if (!button || !now.held || button === part('grip', room)) return;
  const { slot } = button.dataset;
  if (slot) edit(() => (booking.slot = slot));
  else edit(DEEDS[Object.keys(DEEDS).find((name) => button.matches(`[data-${name}]`))]);
  yours(`clicked in ${APP}`);
});

part('name', room).addEventListener('input', ({ target }) => {
  edit(() => (booking.name = target.value));
  yours(`typed in ${APP}`);
});
part('name', room).addEventListener('keydown', ({ key, target }) => {
  if (key === 'Enter') target.blur();
});

function place() {
  const [left, right, top, bottom] = slim.matches ? [-14, 14, -3, 8] : [-20, 28, -11, 13];
  app.x = Math.min(right, Math.max(left, app.x));
  app.y = Math.min(bottom, Math.max(top, app.y));
  each('app', (view) => (view.style.transform = `translate(${app.x}cqw, ${app.y}cqh)`));
}

const spot = ({ clientX, clientY }) => {
  const frame = room.getBoundingClientRect();
  return [
    ((clientX - frame.left) / frame.width) * 100,
    ((clientY - frame.top) / frame.height) * 100,
  ];
};

function follow(event) {
  const [x, y] = spot(event);
  mine.x.jump(x);
  mine.y.jump(y);
}

const grip = part('grip', room);
let drag = null;

room.addEventListener('pointermove', (event) => {
  if (!now.held || (event.pointerType !== 'mouse' && !drag)) return;
  follow(event);
  if (!drag) return;
  const [x, y] = spot(event);
  Object.assign(app, { x: drag.x + x, y: drag.y + y });
  place();
});
room.addEventListener('pointerdown', (event) => {
  if (now.held) follow(event);
});
grip.addEventListener('pointerdown', (event) => {
  if (!now.held || event.button) return;
  grip.setPointerCapture(event.pointerId);
  const [x, y] = spot(event);
  drag = { x: app.x - x, y: app.y - y };
});
for (const end of ['pointerup', 'pointercancel', 'lostpointercapture'])
  grip.addEventListener(end, () => {
    if (drag) yours('moved the window');
    drag = null;
  });
grip.addEventListener('keydown', (event) => {
  const moves = { ArrowLeft: [-3, 0], ArrowRight: [3, 0], ArrowUp: [0, -4], ArrowDown: [0, 4] };
  const move = moves[event.key];
  if (!move) return;
  event.preventDefault();
  app.x += move[0];
  app.y += move[1];
  place();
  send(mine, middle(grip));
  yours('moved the window');
});
room.addEventListener('focusin', ({ target }) => {
  if (now.held && target.matches(':focus-visible')) send(mine, middle(target));
});

const talk = { typed: 46, time: 0, clock: 0 };
let printed = '';

function print() {
  const caret = still.matches || now.resting || talk.clock % 1.1 < 0.65;
  const typed = still.matches ? SPEECH.length : Math.floor(talk.typed);
  const busy = replies === 1 ? Math.floor(talk.time * 24) : 0;
  const key = [typed, caret, replies, round, busy, answer].join();
  if (key === printed || !paper.width) return;
  printed = key;
  const chat = { replies, time: talk.time, ask: fold(ask().words), answer };
  paint(paper, slim.matches, { typed, caret, ...chat }, slim.matches ? undefined : WIDE);
  if (curtain) curtain.print();
  else cloth.getContext('2d').drawImage(paper, 0, 0);
}

function measure() {
  const { width, height } = layout(slim.matches);
  const sharp = Math.min(devicePixelRatio, 2);
  paper.width = Math.round(cloth.clientWidth * sharp);
  paper.height = Math.round((paper.width * height) / width);
  if (curtain) curtain.fit();
  else [cloth.width, cloth.height] = [paper.width, paper.height];
  printed = '';
  tell();
  place();
  if (step?.go) send(theirs, middle(part(step.go, room)));
  wake();
}

function peek() {
  const turn = talk.clock % 7.5;
  return !now.open && !still.matches && turn > 3 && turn < 5.4 ? 0.2 : 0;
}

let seen = false;
let frame = 0;
let before = 0;
let second = 0;

function tick(time) {
  const seconds = Math.min(0.05, (time - before) / 1000);
  before = time;
  const moving = !now.resting;
  const working = moving && !now.stopped && !now.held && (now.open || !still.matches);
  if (moving) {
    talk.clock += seconds;
    if (!now.wide) talk.typed = Math.min(SPEECH.length, talk.typed + seconds * 13);
  }
  if (working) {
    if (!still.matches) talk.time += seconds;
    work(seconds);
  }
  if (working || now.held) {
    theirs.x.step(seconds);
    theirs.y.step(seconds);
  }
  if (now.held) {
    mine.x.step(seconds);
    mine.y.step(seconds);
  }
  for (const [name, { x, y }] of Object.entries({ theirs, mine }))
    each(name, (pointer) => {
      pointer.style.transform = `translate(${x.value}cqw, ${y.value}cqh)`;
    });
  if (Math.floor(time / 1000) !== second) {
    second = Math.floor(time / 1000);
    if (now.open) enter();
  }
  print();
  const drawn = now.wide ? 1 : moving ? peek() : 0;
  if (!curtain) cloth.style.visibility = now.wide ? 'hidden' : 'visible';
  else if (still.matches) {
    curtain.set(drawn);
    curtain.draw(0, 0);
  } else {
    curtain.top.goal = drawn || -0.03;
    curtain.draw(seconds, talk.clock);
  }
}

function loop(time) {
  try {
    tick(time);
    frame = seen ? requestAnimationFrame(loop) : 0;
  } catch (error) {
    frame = 0;
    page.classList.remove('playable');
    console.error(error);
  }
}

function wake() {
  if (frame || !seen) return;
  frame = requestAnimationFrame((time) => {
    before = time;
    loop(time);
  });
}

try {
  enter();
  fill();
  show();
  new ResizeObserver(measure).observe(glass);
  new IntersectionObserver(
    ([entry]) => {
      seen = entry.isIntersecting;
      wake();
    },
    { rootMargin: '80px' },
  ).observe(theatre);
  document.fonts.addEventListener('loadingdone', () => (printed = ''));
} catch (error) {
  page.classList.remove('playable');
  console.error(error);
}
