# Backstage website

A static page in `public/`, with no build step. Look at it locally:

```sh
python3 -m http.server 4173 -d website/public
```

`wrangler.jsonc` publishes it to backstage.alexplatret.com with `npx wrangler deploy`, run in this folder. The download buttons fetch `Backstage.dmg` from the newest GitHub release, so publish a release first.

`curtain.js` draws the cloth (a small WebGL shader moved by springs), `desktop.js` draws your own desktop onto it, and `main.js` ties both to the scroll position. With reduced motion, or without scripts, the page is still and complete.

The icon is a copy of `agents/backstage/assets/backstage.svg`. The panel pictures and the setup picture come from `node scripts/render-app.mjs OUT --only panel,onboarding`.
