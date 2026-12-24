import { existsSync } from 'node:fs';
import { mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { dirname, join, posix } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Marked } from 'marked';
import { format, resolveConfig } from 'prettier';

const SITE = 'https://backstage.alexplatret.com';
const GITHUB = 'https://github.com/platret/backstage';
const DOWNLOAD = `${GITHUB}/releases/latest/download/Backstage.dmg`;
const MAIL = `mailto:?subject=Backstage%20for%20Mac&body=Open%20this%20on%20your%20Mac%20to%20download%20Backstage%3A%0A${encodeURIComponent(`${SITE}/`)}`;

const website = dirname(fileURLToPath(import.meta.url));
const repo = dirname(website);
const pages = join(website, 'public');
const checking = process.argv.includes('--check');
const front = join(pages, 'index.html');
const [others] =
  (await readFile(front, 'utf8')).match(/<section class="more"[\s\S]*?<\/section>/) ?? [];
if (!others) throw new Error('index.html has no "More by Alex" section');

const GROUPS = [
  {
    name: 'Start here',
    guides: [
      {
        slug: 'getting-started',
        title: 'Install Backstage and set up the helper account',
        about:
          'What you need, how to install Backstage, and how to set up the second account, called the helper.',
      },
      {
        slug: 'agents',
        title: 'Connect Claude Code, Codex and other agents to Backstage',
        about:
          'Connect Claude, Codex, Grok Build, opencode or Pi, and check that your agent can reach Backstage.',
      },
      {
        slug: 'using-backstage',
        title: 'Using Backstage: test an app, watch, take control, stop',
        about:
          'Test an app, watch the helper, take control, stop agents, and see what the helper shares with your account.',
      },
    ],
  },
  {
    name: 'Look after it',
    guides: [
      {
        slug: 'troubleshooting',
        title: 'Troubleshooting Backstage',
        about:
          'What to do when the helper, its input, the live view or an agent’s connection doesn’t work.',
      },
      {
        slug: 'maintenance',
        title: 'Update, repair or uninstall Backstage',
        about: 'Update Backstage, recover it after a failure, or uninstall it.',
      },
    ],
  },
  {
    name: 'Look it up',
    guides: [
      {
        slug: 'cli',
        title: 'The backstage command: command-line guide',
        about: 'Which command does what, and how to read its output and exit status.',
      },
      {
        slug: 'configuration',
        title: 'Backstage configuration: settings, paths and data',
        about: 'Which settings Backstage reads, how paths resolve, and where it stores data.',
      },
    ],
  },
];

const ELSEWHERE = [
  {
    name: 'Helper files and environment',
    href: `${GITHUB}/blob/main/docs/environment.md`,
    about:
      'How an agent copies a few files into the helper, brings results back and undoes the copies.',
  },
  {
    name: 'Terminal viewer',
    href: `${GITHUB}/blob/main/docs/terminal-viewer.md`,
    about: 'The helper inside a Rex or Kitty terminal pane.',
  },
  {
    name: 'Contributing',
    href: `${GITHUB}/blob/main/CONTRIBUTING.md`,
    about: 'Building from source, the repository layout and the required checks.',
  },
  {
    name: 'Report a problem',
    href: `${GITHUB}/issues/new/choose`,
    about: 'Include the Backstage version, the command or pane, and the exact error.',
  },
];

const guides = GROUPS.flatMap(({ guides }) => guides);
const guideAt = (file) => guides.find(({ slug }) => file === `docs/${slug}.md`);
const address = ({ slug }) => `/guides/${slug}/`;

const escape = (text) =>
  text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');

const curl = (text) =>
  text
    .replace(/(^|[\s([])"/g, '$1“')
    .replaceAll('"', '”')
    .replaceAll("'", '’');

const plain = (html) =>
  html
    .replace(/<[^>]+>/g, '')
    .replaceAll('&lt;', '<')
    .replaceAll('&gt;', '>')
    .replaceAll('&quot;', '"')
    .replaceAll('&#39;', "'")
    .replaceAll('&amp;', '&');

const anchor = (text) =>
  text
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .replace(/\s/g, '-');

const wanted = [];

function flagged(text) {
  return escape(text).replace(/(^| )(-[\w-]+)/g, '$1<span class="flag">$2</span>');
}

function follow(href, file) {
  if (/^[a-z]+:/i.test(href)) return href;
  const [path, hash = ''] = href.split('#');
  const tail = hash && `#${hash}`;
  const target = path ? posix.normalize(posix.join(posix.dirname(file), path)) : file;
  const guide = guideAt(target);
  if (guide) {
    wanted.push({ from: file, to: address(guide), hash });
    return path ? address(guide) + tail : tail;
  }
  if (!existsSync(join(repo, target)))
    throw new Error(`${file} links to ${href}, which is missing`);
  return `${GITHUB}/blob/main/${target}${tail}`;
}

function read(markdown, file) {
  const headings = [];
  const marked = new Marked({
    walkTokens(token) {
      if (token.type === 'text' && !token.tokens) token.text = curl(token.text);
    },
    renderer: {
      heading({ tokens, depth }) {
        const inner = this.parser.parseInline(tokens);
        const name = plain(inner);
        const id = anchor(name);
        if (depth === 1) {
          headings.push({ depth, name, id });
          return '';
        }
        if (headings.some((other) => other.id === id)) return `<h${depth}>${inner}</h${depth}>`;
        headings.push({ depth, name, id });
        return `<h${depth} id="${id}"><a href="#${id}">${inner}</a></h${depth}>`;
      },
      link({ href, tokens }) {
        return `<a href="${escape(follow(href, file))}">${this.parser.parseInline(tokens)}</a>`;
      },
      codespan({ text }) {
        const kind = text.length < 25 ? ' class="whole"' : '';
        const inner = flagged(text);
        return `<code${kind}>${inner}</code>`;
      },
      code({ text }) {
        const lines = text.split('\n').length;
        const kind = lines > 6 ? 'code tall' : lines === 1 ? 'code single' : 'code';
        const inner =
          lines === 1 ? flagged(text).replace(/(?<!<)\/(?=\w)/g, '/<wbr />') : escape(text);
        return `<div class="${kind}" data-code><pre><code>${inner}</code></pre></div>`;
      },
      table({ header, rows }) {
        const names = header.map(({ tokens }) => this.parser.parseInline(tokens));
        const keyed = rows.every(([first]) => first.tokens[0]?.type === 'codespan');
        const two = keyed ? 'pairs' : 'both';
        const kind = names.length > 3 ? 'cards' : names.length > 2 ? 'wide' : two;
        const top = names.map((name) => `<th role="columnheader" scope="col">${name}</th>`);
        const body = rows.map((row) => {
          const cells = row.map(
            ({ tokens }, at) =>
              `<td role="cell" data-name="${escape(plain(names[at]))}"><div>${this.parser.parseInline(tokens)}</div></td>`,
          );
          return `<tr role="row">${cells.join('')}</tr>`;
        });
        return `<table class="${kind}" role="table"><thead role="rowgroup"><tr role="row">${top.join('')}</tr></thead><tbody role="rowgroup">${body.join('')}</tbody></table>`;
      },
    },
  });
  return { html: marked.parse(markdown), headings };
}

function shell({ path, title, about, body, here }) {
  const url = `${SITE}${path}`;
  const link = (href, name, kind = '') =>
    `<a${kind}${here === href ? ` aria-current="${path === href ? 'page' : 'true'}"` : ''} href="${href}">${name}</a>`;
  return `<!doctype html>
<html lang="en" class="docs">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>${escape(title)}</title>
    <meta name="description" content="${escape(about)}" />
    <link rel="canonical" href="${url}" />
    <link rel="icon" href="/favicon.ico" sizes="32x32" />
    <link rel="icon" type="image/svg+xml" href="/img/icon.svg" />
    <link rel="apple-touch-icon" href="/img/touch-icon.png" />
    <meta name="theme-color" content="#24060d" />
    <meta property="og:type" content="article" />
    <meta property="og:site_name" content="Backstage" />
    <meta property="og:locale" content="en_US" />
    <meta property="og:url" content="${url}" />
    <meta property="og:title" content="${escape(title)}" />
    <meta property="og:description" content="${escape(about)}" />
    <meta property="og:image" content="${SITE}/img/share.jpg" />
    <meta property="og:image:type" content="image/jpeg" />
    <meta property="og:image:width" content="1200" />
    <meta property="og:image:height" content="630" />
    <meta property="og:image:alt" content="A stage with red curtains, the words “A hidden second user on your Mac, for AI.” and a laptop whose desktop is drawn aside like a curtain." />
    <meta name="twitter:card" content="summary_large_image" />
    <meta name="twitter:title" content="${escape(title)}" />
    <meta name="twitter:description" content="${escape(about)}" />
    <meta name="twitter:image" content="${SITE}/img/share.jpg" />
    <link rel="preload" href="/fonts/figtree.1.woff2" as="font" type="font/woff2" crossorigin />
    <link rel="stylesheet" href="/style.css" />
    <link rel="stylesheet" href="/guides.css" />
    <script src="/boot.js"></script>
    <script src="/bar.js" type="module"></script>
    <script src="/guides.js" type="module"></script>
  </head>
  <body>
    <a class="skip" href="#main">Skip to content</a>
    <header class="nav acting" data-bar>
      <a class="brand" href="/"><img src="/img/icon.svg" alt="" width="32" height="32" /><span>Backstage</span></a>
      <nav aria-label="Main">
        ${link('/guides/', 'Guides')}
        ${link('/changelog/', 'Changelog')}
        ${link(GITHUB, 'GitHub', ' class="wide"')}
      </nav>
      <div class="get">
        <a class="button fetch" data-download href="${DOWNLOAD}">Download</a>
        <a class="button send" data-send href="${escape(MAIL)}">Send to Mac</a>
      </div>
      <p class="note" data-note aria-live="polite"></p>
    </header>
    <main id="main">${body}</main>
    <div class="foot">
      <footer>
        ${others}
        <p>Backstage is made by <a href="https://alexplatret.com">Alex</a>. It is based on <a href="https://github.com/InsaneArts/atlas">Atlas</a> by InsaneArts.</p>
        <p>
          <a href="/guides/">Guides</a>
          <a href="/changelog/">Changelog</a>
          <a href="${GITHUB}">GitHub</a>
          <a href="${GITHUB}/blob/main/LICENSE">License</a>
        </p>
      </footer>
    </div>
  </body>
</html>`;
}

function list(here) {
  const item = (href, name) =>
    `<li><a${href === here ? ' aria-current="page"' : ''} href="${href}">${name}</a></li>`;
  const groups = GROUPS.map(
    ({ name, guides }) =>
      `<li><span>${name}</span><ul>${guides.map((guide) => item(address(guide), guide.name)).join('')}</ul></li>`,
  );
  return `<ul>${groups.join('')}<li><span>What’s new</span><ul>${item('/changelog/', 'Changelog')}</ul></li></ul>`;
}

function reading({ here, heading, sections, inside, article, next = '' }) {
  const parts = `<ul>${sections.map(({ id, name }) => `<li><a href="#${id}">${escape(name)}</a></li>`).join('')}</ul>`;
  return `
<div class="stage"><h1>${escape(heading).replace(/\S+-\S+/g, '<span class="whole">$&</span>')}</h1></div>
<div class="sheet reading">
  <div class="jump" data-jump>
    <details class="all" name="jump"><summary>Guides</summary><nav aria-label="Guides">${list(here)}</nav></details>
    <details name="jump"><summary>${inside}</summary><nav aria-label="${inside}">${parts}</nav></details>
  </div>
  <nav class="side" aria-label="Guides">${list(here)}</nav>
  <article class="prose">${article}${next}</article>
  <nav class="parts" aria-label="${inside}" data-parts><p>${inside}</p>${parts}</nav>
</div>`;
}

function source(file) {
  return `<p class="source"><a href="${GITHUB}/blob/main/${file}">This page on GitHub</a></p>`;
}

function step(guide, way, kind) {
  if (!guide) return '';
  return `<a class="${kind}" href="${address(guide)}"><span>${way}</span>${guide.name}</a>`;
}

async function changes(version) {
  const file = 'CHANGELOG.md';
  const markdown = await readFile(join(repo, file), 'utf8');
  const [own, older] = markdown.split(/^## History from Atlas$/m);
  if (!older) throw new Error(`${file} has no "History from Atlas" heading`);
  const [top, ...blocks] = own.split(/^## /m);
  const releases = blocks
    .filter((block) => !block.startsWith('[Unreleased]'))
    .map((block) => {
      const [, name, date] = block.match(/^\[(\d+\.\d+\.\d+)\] - (\d{4}-\d{2}-\d{2})\n/) ?? [];
      if (!name)
        throw new Error(
          `${file} has a heading without a version and date: ${block.split('\n')[0]}`,
        );
      return { name, date, text: block.slice(block.indexOf('\n') + 1) };
    });
  if (releases[0]?.name !== version) {
    throw new Error(`Cargo.toml says ${version}, but ${file} starts with ${releases[0]?.name}`);
  }
  const long = new Intl.DateTimeFormat('en-GB', { dateStyle: 'long', timeZone: 'UTC' });
  const article = releases.map(({ name, date, text }) => {
    const { html } = read(text, file);
    const body = html.replace(/<h3 id="[^"]*"><a href="[^"]*">(.*?)<\/a><\/h3>/g, '<h3>$1</h3>');
    return `<section class="release">
      <h2 id="v${name}"><a href="#v${name}">${name}</a></h2>
      <p class="when"><time datetime="${date}">${long.format(new Date(date))}</time><a href="${GITHUB}/releases/tag/v${name}">${name} on GitHub</a></p>
      ${body}
    </section>`;
  });
  const intro = curl(top.match(/^What changes in Backstage[^.]*\./m)[0]);
  const history = `<p class="older">Before the fork, InsaneArts released this app as Atlas. <a href="${GITHUB}/blob/main/${file}#history-from-atlas">Read Atlas’s older history on GitHub</a>.</p>`;
  const path = '/changelog/';
  return {
    path,
    html: shell({
      path,
      here: path,
      title: `Backstage changelog: what’s new in ${version}`,
      about: `What changes in Backstage, newest first. The current version is ${version}, from ${long.format(new Date(releases[0].date))}.`,
      body: reading({
        here: path,
        heading: 'Changelog',
        inside: 'Versions',
        sections: releases.map(({ name }) => ({ id: `v${name}`, name })),
        article: `<p class="intro">${intro}</p>${article.join('')}${history}`,
      }),
    }),
  };
}

function overview() {
  const row = ({ href, name, about }) =>
    `<li><a href="${href}"><h3>${name}</h3><p>${escape(about)}</p></a></li>`;
  const group = (name, rows) =>
    `<section class="shelf"><h2>${name}</h2><ul>${rows.map(row).join('')}</ul></section>`;
  const shelves = GROUPS.map(({ name, guides }) =>
    group(
      name,
      guides.map((guide) => ({ ...guide, href: address(guide) })),
    ),
  );
  const path = '/guides/';
  return {
    path,
    html: shell({
      path,
      here: path,
      title: 'Backstage guides: set up, connect, use and fix',
      about:
        'Guides for Backstage on the Mac: install it, connect your agent, use the helper, solve problems, update and uninstall.',
      body: `
<div class="stage"><h1>Guides</h1><p class="lead">Choose a guide for the task you want to do.</p></div>
<div class="sheet shelves">${shelves.join('')}${group('More on GitHub', ELSEWHERE)}</div>`,
    }),
  };
}

function guidePage(guide, at) {
  const { html, headings } = guide;
  const next = `${source(`docs/${guide.slug}.md`)}<nav class="turn" aria-label="Previous and next guide">${step(guides[at - 1], 'Previous', 'back')}${step(guides[at + 1], 'Next', 'on')}</nav>`;
  return {
    path: address(guide),
    html: shell({
      path: address(guide),
      here: '/guides/',
      title: guide.title,
      about: guide.about,
      body: reading({
        here: address(guide),
        heading: guide.name,
        inside: 'On this page',
        sections: headings.filter(({ depth }) => depth === 2),
        article: html,
        next,
      }),
    }),
  };
}

const stale = [];

async function keep(file, text) {
  const before = existsSync(file) ? await readFile(file, 'utf8') : null;
  if (before === text) return;
  stale.push(file.slice(repo.length + 1));
  if (checking) return;
  await mkdir(dirname(file), { recursive: true });
  await writeFile(file, text);
}

for (const guide of guides) {
  const file = `docs/${guide.slug}.md`;
  Object.assign(guide, read(await readFile(join(repo, file), 'utf8'), file));
  guide.name = guide.headings.find(({ depth }) => depth === 1).name;
}

for (const { from, to, hash } of wanted) {
  const { headings } = guides.find((guide) => address(guide) === to);
  if (hash && !headings.some(({ id }) => id === hash)) {
    throw new Error(`${from} links to #${hash}, which ${to} does not have`);
  }
}

const cargo = await readFile(join(repo, 'Cargo.toml'), 'utf8');
const version = cargo.match(/^version = "(.+)"$/m)[1];
const made = [overview(), ...guides.map(guidePage), await changes(version)];

const options = await resolveConfig(front);
for (const { path, html } of made) {
  await keep(join(pages, path, 'index.html'), await format(html, { ...options, parser: 'html' }));
}

for (const entry of await readdir(join(pages, 'guides'), { withFileTypes: true }).catch(() => [])) {
  if (!entry.isDirectory() || guides.some(({ slug }) => slug === entry.name)) continue;
  stale.push(`website/public/guides/${entry.name}`);
  if (!checking) await rm(join(pages, 'guides', entry.name), { recursive: true });
}

const places = ['/', ...made.map(({ path }) => path)];
await keep(
  join(pages, 'sitemap.xml'),
  `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${places.map((path) => `  <url>\n    <loc>${SITE}${path}</loc>\n  </url>`).join('\n')}
</urlset>
`,
);

const stamped = (await readFile(front, 'utf8')).replace(
  /(<(\w+)[^>]*\sdata-version[^>]*>)[^<]*(<\/\2>)/g,
  `$1${version}$3`,
);
await keep(front, stamped);

if (checking && stale.length) {
  console.error(`Out of date, run npm run build in website/:\n${stale.join('\n')}`);
  process.exit(1);
}
console.log(stale.length ? `Wrote ${stale.join(', ')}` : 'Everything is up to date');
