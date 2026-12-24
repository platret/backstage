# Backstage website

A static site in `public/`: the page itself, written by hand, and the guides and changelog, which `build.mjs` makes from the Markdown in this repository. The made pages are committed, so publishing needs no build. Look at it locally:

```sh
python3 -m http.server 4173 -d website/public
```

`npx wrangler dev`, run in this folder, serves it the way Cloudflare does, with `_headers` and the page for a wrong address (`404.html`).

`wrangler.jsonc` publishes it to backstage.alexplatret.com with `npx wrangler deploy`, run in this folder. The download buttons fetch `Backstage.dmg` from the newest GitHub release, so publish a release first.

## Guides and changelog

After a change to one of the published guides, `CHANGELOG.md` or the version in `Cargo.toml`, make the pages again in this folder and commit the result:

```sh
npm ci
npm run build
```

`build.mjs` writes `public/guides/`, `public/changelog/` and `public/sitemap.xml`, and puts the version from `Cargo.toml` into every `data-version` element of `public/index.html`. It also copies the “More by Alex” strip from `public/index.html` into the footer of every made page. Don't edit the made pages by hand. A second run changes nothing. `npm run check` writes nothing and fails when a page is out of date.

The list at the top of `build.mjs` says which files of `docs/` are published, in which order, with the title and description search engines show. Links to a published guide go to its page, and links to any other file go to GitHub. The build stops when a link or heading it needs is missing, or when `CHANGELOG.md` has no dated section for the version in `Cargo.toml`. Only the versions above "History from Atlas" are shown.

`guides.css` and `guides.js` belong to these pages, on top of `style.css`, `boot.js` and `bar.js`. `img/drape.webp` is one side of the curtain, drawn once with `curtain.js`.

## Scripts and files

`boot.js` runs before the first paint and decides whether the page moves (`live`) or stays still, and whether it is read on a phone or iPad (`away`). `curtain.js` draws the cloth (a small WebGL shader moved by springs), `desktop.js` draws your own desktop onto it, and `main.js` ties both to the scroll position. `panel.js` and `panel.css` are the Mac you can try under “Hidden, never out of your hands”: a made-up app, an agent that works from what it finds in it, and the menu bar panel with the app's own words (`Working`, `Stopped`, `You have control`). As in the app, Take Control comes after Open Backstage. When `panel.js` can't load, the three panel pictures stand there instead. `bar.js` runs the bar at the top, the downloads and sending the page to a Mac. With reduced motion, in a window under 540 px high, or without scripts, the page is still and complete. It also stays still when `main.js` takes more than eight seconds and the visitor is already reading further down.

`img/front-wide.webp` and `img/front-narrow.webp` are the first picture `desktop.js` paints, shown until the scripts have loaded. Make them again when that picture changes.

`film.js` plays the launch film in `film/`. Cloudflare's static files don't answer range requests, which Safari needs for video and every browser needs for jumping, so the film is fetched whole after the click and played from memory. That is why the security policy allows `blob:` for media. Without JavaScript the picture links to the file instead. `run.mp4` (1280x720) and `run-phone.mp4` (960x540) are encodes of the same film, with a key frame at the start of every chapter; the chapter times are in `data-at`. `install.js` runs the copy buttons. `setup.js` shows the setup window that belongs to the step being read, beside the steps; phones and tablets show only the last window, and without it the first one stands there. The two commands and the setup steps repeat `README.md` and `docs/getting-started.md`, so change them there first.

`_headers` names each file it lets browsers keep, because a rule with a `*` would also apply to a file that is missing. Add a line there for a new picture. The font is kept for a year, so a new version needs a new file name. The security policy allows files from this site only: no inline scripts or styles, and nothing loaded from another address.

The icon is a copy of `agents/backstage/assets/backstage.svg`. The panel pictures and the setup pictures come from `node scripts/render-app.mjs OUT --only panel,onboarding`. The setup pictures are `03-create`, `04-switch`, `09-helper-permissions`, `05-finishing-passed`, `06-agents` and `07-done` from its light `onboarding` group, without the top 110 pixels.
