const player = document.querySelector('[data-player]');
const video = player.querySelector('video');
const poster = player.querySelector('[data-poster]');
const label = poster.querySelector('[data-label]');
const trouble = document.querySelector('[data-trouble]');
const chapters = [...document.querySelectorAll('[data-at]')];
const starts = chapters.map((chapter) => Number(chapter.dataset.at));
const sources = [...video.querySelectorAll('source')];
const still = matchMedia('(prefers-reduced-motion: reduce)');
const END = 24.8;

let loading = null;
let wanted = 0;
let frame = 0;

function smallest() {
  return sources.find(({ media }) => !media || matchMedia(media).matches).src;
}

async function fetched(address) {
  const answer = await fetch(address);
  if (!answer.ok) throw new Error(`The film answered ${answer.status}`);
  const size = Number(answer.headers.get('content-length'));
  const parts = [];
  let received = 0;
  for (const reader = answer.body.getReader(); ; ) {
    const { done, value } = await reader.read();
    if (done) break;
    parts.push(value);
    received += value.length;
    if (size) player.style.setProperty('--loaded', Math.min(1, received / size));
  }
  return URL.createObjectURL(new Blob(parts, { type: 'video/mp4' }));
}

function ready() {
  return new Promise((done, fail) => {
    video.addEventListener('loadedmetadata', done, { once: true });
    video.addEventListener('error', () => fail(video.error), { once: true });
  });
}

async function load() {
  player.setAttribute('aria-busy', 'true');
  trouble.textContent = '';
  label.textContent = 'Loading';
  const address = smallest();
  sources.forEach((source) => source.remove());
  video.load();
  try {
    const loaded = ready();
    loaded.catch(() => {});
    video.src = await fetched(address);
    video.preload = 'auto';
    await loaded;
    const held = document.activeElement === poster;
    player.classList.remove('armed');
    video.controls = true;
    if (held) video.focus({ preventScroll: true });
  } catch (error) {
    loading = null;
    label.textContent = 'Try again';
    player.style.setProperty('--loaded', 0);
    trouble.textContent = 'The film did not load. Check your connection and try again.';
    throw error;
  } finally {
    player.removeAttribute('aria-busy');
  }
}

async function play(from) {
  wanted = from;
  loading ??= load();
  try {
    await loading;
    if (wanted !== null) video.currentTime = wanted;
    wanted = null;
    await video.play();
  } catch (error) {
    if (!['AbortError', 'NotAllowedError'].includes(error?.name)) console.warn(error);
  }
}

function show() {
  const now = video.currentTime;
  const current = now >= END ? -1 : starts.findLastIndex((start) => now >= start - 0.05);
  chapters.forEach((chapter, i) => {
    const until = starts[i + 1] ?? END;
    const done = Math.min(1, Math.max(0, (now - starts[i]) / (until - starts[i])));
    chapter.closest('li').style.setProperty('--done', still.matches ? Math.ceil(done) : done);
    if (i === current) chapter.setAttribute('aria-current', 'true');
    else chapter.removeAttribute('aria-current');
  });
}

function follow() {
  show();
  frame = video.paused ? 0 : requestAnimationFrame(follow);
}

function reveal(smooth) {
  const { top, bottom } = player.getBoundingClientRect();
  if (top >= 72 && bottom <= innerHeight) return;
  scrollBy({
    top: top - 96,
    behavior: smooth && !still.matches ? 'smooth' : 'instant',
  });
}

video.controls = false;
player.classList.add('armed');

poster.addEventListener('click', () => play(0));

chapters.forEach((chapter, i) =>
  chapter.addEventListener('click', () => {
    play(starts[i]);
    reveal(true);
  }),
);

document.querySelector('[data-watch]').addEventListener('click', () => {
  play(0);
  setTimeout(() => {
    reveal(false);
    if (player.classList.contains('armed')) poster.focus({ preventScroll: true });
    else video.focus({ preventScroll: true });
  });
});

video.addEventListener('play', () => {
  cancelAnimationFrame(frame);
  follow();
});
video.addEventListener('seeked', show);
