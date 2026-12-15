# `pnpm e2e:web`: web smoke

Signs a fresh member in by email OTP (the code is read from Mailpit, so the mail is really
rendered and delivered) and the seeded admin in with password + TOTP, then opens every page in
`apps/web/app/pages` in headless Chromium. A page fails on a page error, `Failed to resolve
component`, a 5xx, an API error (`application/problem+json` from `/v1/…`; placeholder ids on
`[param]` pages may answer `NOT_FOUND`) or a bounce back to sign-in. It writes to the database (sets the member ACTIVE, re-enrols the admin's
TOTP), so it refuses any `DATABASE_URL` that is not on localhost.

Prerequisites, all local:

1. Dev stack: `docker compose -f docker-compose.dev.yml up -d` (Postgres, Redis, Mailpit on 1025 / 8025).
2. Database: `pnpm --filter rust-api db:migrate && pnpm --filter rust-api seed` with `DATABASE_URL`,
   `ADMIN_EMAIL` and `ADMIN_PASSWORD` in the env (the Rust API reads its env and `apps/rust-api/.env`; `AUTH_OTP_SECRET`, `APP_ENCRYPTION_KEY`, `MARKETING_UNSUBSCRIBE_SECRET` and `BAN_LIST_SECRET` are needed), so the admin exists.
3. API on 7001 with `SMTP_PORT=1025`: `pnpm --filter rust-api dev`.
4. Web on 3000 against it: `NUXT_PUBLIC_API_ENDPOINT=127.0.0.1:7001 npx nuxt dev --host 127.0.0.1`
   in apps/web (`CORS_ALLOWED_ORIGINS` on the API must include `http://127.0.0.1:3000`).
5. `psql` (Postgres client tools) on the PATH: the smoke sets rows with it.
6. Chromium for playwright-core: `pnpm exec playwright-core install chromium-headless-shell`
   (once; it lands in the Playwright cache).

The script reads `DATABASE_URL`, `ADMIN_EMAIL` and `ADMIN_PASSWORD` from the process env, then
apps/rust-api/.env. Other knobs: `E2E_WEB_URL` (default `http://127.0.0.1:3000`), `E2E_MAILPIT_URL`
(default `http://127.0.0.1:8025`), `--headed` to watch it.

The REST flow (two members, directory, support) needs `E2E_API_URL` when the API is not
on `PORT` / 7001.

## Futures scenarios (`node scripts/e2e-web/futures.mjs`)

OXB-16.5: the order form's quote breakdown, 100 % sizing, a market order and a market close, then
the same screens against controlled answers (REJECTED, partial, expired and pending closes, a close
without an answer retried under the same `Idempotency-Key`, a failed preview, a slow answer for an
old draft, a leverage change followed by a refused order; the browser intercepts the order and
preview calls), on a desktop and a phone viewport in EN and VI (the locale is the `hf_locale` cookie). It needs the stack
above plus the demo features of `scripts/demo-api.sh`: `DEMO_FAUCET_ENABLED=true`, the replayed
feed (`MARKET_FEED=replay`), the market-maker bot (`--mm-bot`, funded by the seed run with
`MM_MEMBER_ID` set) so `BTCUSDTPERP` has a mark price and a book. It signs one member up with a
password, funds it through the faucet and runs every scenario with it; set `E2E_WEB_URL` when the
web is not on port 3000 and `E2E_SHOTS=<dir>` to keep a screenshot of each failure. Sign-ups are
rate limited per address (429 `RATE_LIMITED`, wait the `retryAfterSeconds`).
`E2E_ONLY=<text>` runs only the scenarios whose name contains the text and `E2E_REPEAT=<n>` repeats
them n times in one session, to chase a flaky one. Sign-in is rate limited per address too (the
limit is in memory: restart the API, on a fresh database, to reset it). The demo book is thin, so a
market close can expire without a fill; the scenario of a close without an answer accepts either
answer and checks that each is told truthfully.
