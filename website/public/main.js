const one = (selector) => document.querySelector(selector);
const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
const mix = (from, to, share) => from + (to - from) * share;
const ease = (share) => 1 - (1 - share) ** 3;

function drape() {
  return innerWidth < 860
    ? { top: 9, tie: 2.5, hem: 3.5, pleats: 4 }
    : { top: 23, tie: 6, hem: 8, pleats: 10 };
}

function fold(share, open) {
  const at = drape();
  const x = (edge) => mix(mix(50, edge, open), -2, share);
  const [top, tie, hem] = [x(at.top), x(at.tie), x(at.hem)];
  const height = 60 - 5 * share;
  return {
    hang: [top, 0, top, height * 0.5, mix(tie, top, 0.62), height * 0.84, tie, height],
    tuck: [
      tie - 1.1 * open * (1 - share),
      height + 1,
      tie - 0.5 * open * (1 - share),
      height + 3.5,
    ],
    fall: [mix(tie, hem, 0.6), height + 14, hem, height + 26, hem, 100],
  };
}

function pleat(from, to, open) {
  const [near, far] = [fold(from, open), fold(to, open)];
  const p = (values, ...at) =>
    at.map((i) => `${values[i * 2].toFixed(2)} ${values[i * 2 + 1].toFixed(2)}`).join(' ');
  return (
    `M${p(near.hang, 0)}C${p(near.hang, 1, 2, 3)}Q${p(near.tuck, 0, 1)}C${p(near.fall, 0, 1, 2)}` +
    `L${p(far.fall, 2)}C${p(far.fall, 1, 0)} ${p(far.tuck, 1)}Q${p(far.tuck, 0)} ${p(far.hang, 3)}C${p(far.hang, 2, 1, 0)}Z`
  );
}

function draw(open) {
  one('[data-cloth]').setAttribute('d', pleat(0, 1, open));
  const { pleats } = drape();
  const folds = Array.from({ length: pleats / 2 }, (_, i) =>
    pleat((2 * i + 1) / pleats, (2 * i + 2) / pleats, open),
  );
  one('[data-folds]').setAttribute('d', folds.join(''));
}

function raise() {
  const began = performance.now();
  const step = (now) => {
    const share = Math.min(1, Math.max(0, (now - began - 250) / 1500));
    draw(ease(share));
    if (share < 1) requestAnimationFrame(step);
  };
  draw(0);
  requestAnimationFrame(step);
}

const LINE = 'Yes! Just finishing something, see you at 7.';
const LOOP = 11;
const SCENE = {
  you: [0.6, 4.6],
  sent: 5,
  name: [1.6, 2.9],
  amount: [4.2, 5],
  save: 6.2,
  saved: 6.6,
};
const PATH = [
  [0, 'rest'],
  [0.5, 'rest'],
  [1.4, '[data-box="name"]'],
  [3.1, '[data-box="name"]'],
  [4, '[data-box="amount"]'],
  [5.2, '[data-box="amount"]'],
  [6, '[data-save]'],
  [7.4, '[data-save]'],
  [8.6, 'rest'],
  [LOOP, 'rest'],
];

function spot(target, desk) {
  if (target === 'rest') return [desk.clientWidth * 0.8, desk.clientHeight * 0.84];
  const [box, frame] = [one(target).getBoundingClientRect(), desk.getBoundingClientRect()];
  const along = target === '[data-save]' ? 0.6 : 0.45;
  return [
    box.left - frame.left - desk.clientLeft + box.width * along,
    box.top - frame.top - desk.clientTop + box.height * 0.55,
  ];
}

const typed = (text, [from, to], at) =>
  text.slice(0, Math.round(text.length * Math.min(1, Math.max(0, (at - from) / (to - from)))));

function play(at) {
  const sent = at >= SCENE.sent;
  one('[data-you]').textContent = sent ? '' : typed(LINE, SCENE.you, at);
  one('[data-sent]').classList.toggle('off', !sent);
  one('[data-name]').textContent = typed('Maple Street Bakery', SCENE.name, at);
  one('[data-amount]').textContent = typed('240.00', SCENE.amount, at);
  one('[data-box="name"]').classList.toggle('on', at > 1.4 && at < 4);
  one('[data-box="amount"]').classList.toggle('on', at >= 4 && at < 6);
  one('[data-save]').classList.toggle('on', at > SCENE.save && at < SCENE.save + 0.2);
  one('[data-saved]').classList.toggle('off', at < SCENE.saved);

  const next = PATH.findIndex(([time]) => time > at);
  const [from, to] = [PATH[next - 1], PATH[next]];
  const share = (at - from[0]) / (to[0] - from[0]);
  const along = share * share * (3 - 2 * share);
  const pointer = one('[data-pointer]');
  const [start, end] = [spot(from[1], pointer.parentElement), spot(to[1], pointer.parentElement)];
  const [x, y] = [mix(start[0], end[0], along), mix(start[1], end[1], along)];
  pointer.style.transform = `translate(${x}px, ${y}px)`;
}

let at = 0;
let last = null;
let playing = !still;

function tick(now) {
  if (!playing) return;
  at = (at + Math.min(0.1, (now - (last ?? now)) / 1000)) % LOOP;
  last = now;
  play(at);
  requestAnimationFrame(tick);
}

function start() {
  last = null;
  requestAnimationFrame(tick);
}

const pause = one('[data-pause]');
pause.textContent = playing ? 'Pause' : 'Play';
pause.addEventListener('click', () => {
  playing = !playing;
  pause.textContent = playing ? 'Pause' : 'Play';
  if (playing) start();
});

addEventListener('resize', () => {
  draw(1);
  play(at);
});

if (still) {
  at = 7;
  draw(1);
  play(at);
} else {
  raise();
  start();
}
