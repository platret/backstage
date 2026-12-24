const page = document.documentElement;
const one = (selector) => document.querySelector(selector);
const all = (selector) => [...document.querySelectorAll(selector)];

const bar = one('[data-bar]');
const story = one('[data-story]');
const hero = one('[data-hero]');
const finale = one('[data-finale]');
const note = one('[data-note]');

const HOME = 'https://backstage.alexplatret.com/';
const DOWNLOADING = 'Downloading. Open Backstage.dmg, then drag Backstage into Applications.';
const SHARED = 'Now open the link on your Mac and download Backstage there.';
const MAILED = 'Send the mail to yourself, then open the link on your Mac.';

function shown(place) {
  return [...place.querySelectorAll('.button')].find((button) => button.offsetParent);
}

function look() {
  if (!story) return bar.classList.toggle('solid', scrollY > 8);
  const across = story.getBoundingClientRect();
  const told = -across.top / (across.height - innerHeight);
  const live = page.classList.contains('live');
  const past = live ? told > 0.05 : shown(hero).getBoundingClientRect().bottom < bar.offsetHeight;
  bar.classList.toggle('solid', live ? across.bottom - 60 < bar.offsetHeight : scrollY > 8);
  bar.classList.toggle('acting', past && shown(finale).getBoundingClientRect().top > innerHeight);
}

let waiting = 0;
function soon() {
  waiting ||= requestAnimationFrame(() => {
    waiting = 0;
    look();
  });
}

let clearing = 0;
function tell(link, words) {
  const near = link
    .closest('[data-hero], [data-install], [data-finale]')
    ?.querySelector('[data-after]');
  (near ?? note).textContent = words;
  if (near) return;
  clearTimeout(clearing);
  clearing = setTimeout(() => {
    note.textContent = '';
  }, 9000);
}

all('[data-download]').forEach((link) =>
  link.addEventListener('click', () => tell(link, DOWNLOADING)),
);

all('[data-send]').forEach((link) =>
  link.addEventListener('click', async (event) => {
    if (!navigator.share) return tell(link, MAILED);
    event.preventDefault();
    try {
      await navigator.share({ title: 'Backstage for Mac', url: HOME });
      tell(link, SHARED);
    } catch (error) {
      if (error.name === 'AbortError') return;
      tell(link, MAILED);
      location.href = link.href;
    }
  }),
);

page.classList.add('barred');
look();
addEventListener('scroll', soon, { passive: true });
addEventListener('resize', soon);
