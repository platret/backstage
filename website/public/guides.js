const jump = document.querySelector('[data-jump]');
const parts = document.querySelector('[data-parts]');

function fold(but) {
  jump.querySelectorAll('details[open]').forEach((open) => {
    if (open !== but) open.open = false;
  });
}

if (jump) {
  jump.addEventListener('click', ({ target }) => {
    if (target.closest('a')) fold();
  });
  jump.addEventListener('keydown', ({ key }) => {
    const open = jump.querySelector('details[open]');
    if (key !== 'Escape' || !open) return;
    fold();
    open.querySelector('summary').focus();
  });
  jump.addEventListener('focusout', ({ relatedTarget }) => {
    if (relatedTarget && !jump.contains(relatedTarget)) fold();
  });
  document.addEventListener('pointerdown', ({ target }) => {
    if (!jump.contains(target)) fold();
  });
}

const said = document.createElement('p');
said.className = 'hush';
said.setAttribute('role', 'status');

function copier(box) {
  const pre = box.querySelector('pre');
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'copy';
  button.textContent = 'Copy';
  let back = 0;

  const answer = (word, words, done) => {
    button.textContent = word;
    button.classList.toggle('done', done);
    said.textContent = words;
    clearTimeout(back);
    back = setTimeout(() => {
      button.textContent = 'Copy';
      button.classList.remove('done');
      said.textContent = '';
    }, 2000);
  };

  button.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(pre.textContent.trimEnd());
      answer('Copied', 'Copied', true);
    } catch {
      getSelection().selectAllChildren(pre);
      answer('Selected', 'Copying isn’t allowed here. The text is selected.', false);
    }
  });
  if (box.matches('.tall')) box.prepend(button);
  else box.append(button);
  return pre;
}

const blocks = [...document.querySelectorAll('[data-code]')].map(copier);
document.body.append(said);

function reach() {
  blocks.forEach((pre) => {
    if (pre.scrollWidth > pre.clientWidth) {
      pre.tabIndex = 0;
      pre.setAttribute('role', 'region');
      pre.setAttribute('aria-label', 'Code, scrolls sideways');
    } else {
      pre.removeAttribute('tabindex');
      pre.removeAttribute('role');
      pre.removeAttribute('aria-label');
    }
  });
}

reach();
addEventListener('resize', reach);

if (parts) {
  const links = [...document.querySelectorAll('[data-parts] a, .jump details:last-child a')];
  const heads = [...parts.querySelectorAll('a')].map((link) =>
    document.getElementById(decodeURIComponent(link.hash.slice(1))),
  );

  const mark = () => {
    const line = innerHeight * 0.3;
    const end = scrollY + innerHeight > document.documentElement.scrollHeight - 4;
    const past = heads.filter((head) => head.getBoundingClientRect().top < line);
    const now = end ? heads.at(-1) : past.at(-1);
    links.forEach((link) => {
      const on = now && link.hash === `#${now.id}`;
      if (on) link.setAttribute('aria-current', 'true');
      else link.removeAttribute('aria-current');
    });
  };

  let waiting = 0;
  const soon = () => {
    waiting ||= requestAnimationFrame(() => {
      waiting = 0;
      mark();
    });
  };

  mark();
  addEventListener('scroll', soon, { passive: true });
  addEventListener('resize', soon);
}
