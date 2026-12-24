import { hang, velvet } from './curtain.js';

const canvas = document.querySelector('[data-closing]');
const slim = matchMedia('(max-width: 860px)');
const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

const cloth = hang(canvas, {
  picture: velvet(),
  drawn: () => (slim.matches ? [0.2, 0.08, 0.1] : [0.5, 0.14, 0.2]),
  pleats: () => (slim.matches ? 5 : 10),
  slack: 1,
  sharpness: 1,
  open: still ? 0 : 1,
  feel: { stiffness: 34, damping: 8.5 },
});

if (cloth) {
  document.documentElement.classList.add('scripted');
  const LENGTH = 7;
  let before = performance.now();
  let clock = 0;
  let sway = 0;

  const draw = (now) => {
    const seconds = Math.min(0.05, (now - before) / 1000);
    before = now;
    clock += seconds;
    sway += seconds * Math.min(1, Math.max(0, (LENGTH - clock) / 2));
    cloth.top.goal = clock > 0.3 ? 0 : 1;
    cloth.draw(seconds, sway);
    if (clock < LENGTH) requestAnimationFrame(draw);
  };

  const fit = () => {
    cloth.fit();
    cloth.draw(0, sway);
  };

  cloth.print();
  fit();
  addEventListener('resize', fit);
  if (!still) requestAnimationFrame(draw);
}
