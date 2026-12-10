# Oxbourse logo (OXB-15.46)

Three original marks in gold `#F0B90B` and near-black `#0B0E11`, compared in `options.html`
(Artifact: https://claude.ai/artifact/KMAdgkLpHANLEsTWN4FgRh, private to the owner). Each folder
holds `mark.svg` (one colour), `icon-dark.svg` and `icon-light.svg`.

| Option | Folder | Idea |
|---|---|---|
| A, applied | `a-rising-ox/` | an ox head with an up arrow cut out of its face |
| B | `b-candle-horns/` | two candlesticks as horns above a chevron muzzle |
| C | `c-breakout/` | an open O with a price line breaking out of it |

## Switch to another option

1. `node mockups/oxbourse/logo-oxb-15-46/build.mjs --apply b` (needs an installed Chrome, or
   `BROWSER_CHANNEL=msedge`). It rewrites `brand-mark.vue`, the favicons, the app icons and
   `og-image.png`.
2. Redraw the 16 x 15 bitmap in `packages/email/src/components/brand-masthead.tsx`.
3. Update the description of the mark in WSH-50 (web-shell spec).

Change the geometry in `build.mjs`, not in the generated SVG files.

## Screenshots

Option A in the app: `header-*`, `sign-in-*` and `admin-sign-in-*` at 1280 px and 390 px, dark and
light. No API was running, so the Home market panel shows its error state. `browser-tab-*` draws a
tab around the favicon and page title the app serves (a headless browser has no tab strip).
