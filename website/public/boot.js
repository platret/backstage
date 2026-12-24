{
  const page = document.documentElement;
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const roomy = matchMedia('(min-height: 540px)').matches;
  page.classList.add('scripted');
  page.classList.toggle('live', roomy && !still);

  const fall = () => {
    if (!page.classList.contains('ready')) page.classList.remove('scripted', 'live');
  };
  addEventListener(
    'error',
    ({ target }) => {
      if (target === window || target.matches?.('[data-main]')) fall();
    },
    true,
  );
  addEventListener('unhandledrejection', fall);
  setTimeout(fall, 8000);
}
