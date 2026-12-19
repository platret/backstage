# Backstage website

A static page in `public/`, with no build step. Look at it locally:

```sh
python3 -m http.server 4173 -d website/public
```

`wrangler.jsonc` publishes it to backstage.alexplatret.com with `npx wrangler deploy`, run in this folder. The download buttons open the newest GitHub release, so publish a release first.

The icon is a copy of `agents/backstage/assets/backstage.svg`. The panel pictures come from `node scripts/render-app.mjs OUT --only panel`.
