# `pnpm demo:video`: the demo video

Records the product tour in a real browser and cuts it into the files of `docs/media/`:

- `tour.mjs` starts its own local stack (a new database, `oxb_bin_single` with the replay feed, the
  market-maker bot and the demo faucet, and the web dev server), fills it with demo data, records
  each scene with Playwright and takes the README screenshots. It drops its database at the end.
- `build.mjs` adds the title cards and the English captions, writes the EN and VI subtitles, and
  makes the MP4 (1440x900, H.264), the poster, the GIF preview and the phone clip. It fails when the
  video is 15 MB or more, or outside 90-150 s.
- `steps.json` holds the order of cards and scenes with their EN and VI text. Change a caption
  there and run `node scripts/demo-video/build.mjs`: it reuses the recorded frames.

Prerequisites:

1. `pnpm install && pnpm generate`.
2. Postgres on localhost: `docker compose -f docker-compose.dev.yml up -d`. For another local
   server set `DEMO_DATABASE_URL` to a user that may create databases.
3. `psql`, `ffmpeg` and `ffprobe` on the PATH.
4. Chromium for playwright-core: `pnpm exec playwright-core install chromium-headless-shell` (once).
5. Nothing listening on ports 7001 and 3001.

Some demo data is written straight into the local database because it takes weeks to earn: the chart
history, the lead traders' applications and their track records.
