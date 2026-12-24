const walk = document.querySelector('[data-walk]');
const cell = walk.querySelector('[data-views]');
const picture = cell.firstElementChild;
const steps = [...walk.querySelectorAll('ol > li')];
const views = [...picture.children];
const wide = matchMedia('(min-width: 861px)');

let current = -1;

function mark(index) {
  if (index === current) return;
  current = index;
  for (const row of [steps, views])
    row.forEach((each, i) => each.classList.toggle('on', i === index));
}

function follow() {
  if (!wide.matches) return;
  const { top, height } = cell.getBoundingClientRect();
  const rest = parseFloat(getComputedStyle(picture).top);
  const from = Math.max(rest, innerHeight - picture.offsetHeight - 24);
  const until = rest + picture.offsetHeight - height;
  const share = Math.min(1, Math.max(0, (from - top) / (from - until)));
  const middles = steps.map((step) => step.offsetTop + step.offsetHeight / 2);
  const line = middles[0] + (middles.at(-1) - middles[0]) * share;
  mark(steps.findLastIndex((step) => step.offsetTop <= line));
}

let waiting = 0;
function soon() {
  waiting ||= requestAnimationFrame(() => {
    waiting = 0;
    follow();
  });
}

walk.classList.add('led');
mark(0);
follow();
addEventListener('scroll', soon, { passive: true });
addEventListener('resize', soon);
