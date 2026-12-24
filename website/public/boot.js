{
  const page = document.documentElement;
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const roomy = matchMedia('(min-height: 540px)').matches;
  page.classList.add('scripted', 'playable');
  page.classList.toggle('live', roomy && !still);
  const handheld =
    /iPhone|iPad|iPod|Android/.test(navigator.userAgent) ||
    (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
  page.classList.toggle('away', handheld);

  const fall = () => {
    if (!page.classList.contains('ready')) page.classList.remove('scripted', 'live');
  };
  addEventListener(
    'error',
    ({ target }) => {
      if (target.matches?.('[data-play]')) page.classList.remove('playable');
      if (target === window || target.matches?.('[data-main]')) fall();
    },
    true,
  );
  addEventListener('unhandledrejection', fall);
  let left = 16;
  const waiting = setInterval(() => {
    if (document.hidden || --left > 0) return;
    clearInterval(waiting);
    fall();
  }, 500);
}
