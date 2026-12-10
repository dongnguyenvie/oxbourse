/**
 * The demo world the tour records: chart history, an admin with a known TOTP secret, lead traders
 * and a background taker that keeps prices and volume moving. Local demo database only.
 */
import { randomUUID } from 'node:crypto';
import { api, apiMember, psql, sleep, totp } from './lib.mjs';

const USDT = '0192a000-0000-7000-8000-000000000002';
const units = (n) => String(Math.round(n * 1e6));

/** Days of 1 m candles ending at `last`, folded into every chart interval, and recent 15 s ones. */
export function backfillCandles(db) {
  let seed = 42;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const minute = 60_000;
  const end = Math.floor(Date.now() / minute) * minute - minute;
  const intervals = { '15s': 0.25, '1m': 1, '5m': 5, '15m': 15, '1h': 60, '4h': 240, '1d': 1440 };
  for (const [symbol, last] of [
    ['BTCUSDT', 64000],
    ['ETHUSDT', 3204],
  ]) {
    const closes = [last];
    for (let i = 1; i <= 3 * 1440; i++) {
      const wave = Math.sin(i / 97) * 0.00012 + Math.sin(i / 23) * 0.00018;
      closes.unshift(closes[0] * (1 + (random() - 0.502) * 0.0016 + wave));
    }
    const bars = closes.slice(1).map((close, i) => {
      const open = closes[i];
      return {
        t: end - (closes.length - 2 - i) * minute,
        open,
        close,
        high: Math.max(open, close) * (1 + random() * 0.0006),
        low: Math.min(open, close) * (1 - random() * 0.0006),
        volume: 0.2 + random() * random() * 4,
      };
    });
    // The binary chart's 15 s candles: the last two hours, each minute walked in four steps.
    const quarters = bars.slice(-120).flatMap((b) => {
      let open = b.open;
      return [1, 2, 3, 4].map((n) => {
        const jitter = n === 4 ? 0 : (random() - 0.5) * 0.0005;
        const close = (b.open + ((b.close - b.open) * n) / 4) * (1 + jitter);
        const quarter = {
          t: b.t + ((n - 1) * minute) / 4,
          open,
          close,
          high: Math.max(open, close) * (1 + random() * 0.0002),
          low: Math.min(open, close) * (1 - random() * 0.0002),
          volume: b.volume / 4,
        };
        open = close;
        return quarter;
      });
    });
    for (const [interval, size] of Object.entries(intervals)) {
      const folded = new Map();
      for (const b of size < 1 ? quarters : bars) {
        const t = Math.floor(b.t / (size * minute)) * size * minute;
        const f = folded.get(t);
        if (!f) folded.set(t, { ...b, t, first: b.t, last: b.t });
        else {
          f.high = Math.max(f.high, b.high);
          f.low = Math.min(f.low, b.low);
          f.close = b.close;
          f.volume += b.volume;
          f.last = b.t;
        }
      }
      for (const kind of ['index', 'market']) {
        const rows = [...folded.values()].map((f) => {
          const volume = kind === 'market' ? f.volume.toFixed(4) : 0;
          const trades = kind === 'market' ? Math.ceil(f.volume * 7) : 0;
          return `('${kind}','${symbol}','${interval}',to_timestamp(${f.t / 1000}),${f.open.toFixed(2)},${f.high.toFixed(2)},${f.low.toFixed(2)},${f.close.toFixed(2)},${volume},${trades},${f.first},${f.last})`;
        });
        psql(
          db,
          `INSERT INTO candles (kind, symbol, "interval", open_time, open, high, low, close, volume, trades, first_ts_ms, last_ts_ms)
           VALUES ${rows.join(',')} ON CONFLICT DO NOTHING`,
        );
      }
    }
  }
}

/** The admin signed in over the API; returns the TOTP secret the tour signs in with. */
export async function enrolAdmin(email, password) {
  const { challengeId } = await api('POST', '/v1/admin/auth/sign-in', { body: { email, password } });
  const { secret } = await api('POST', '/v1/admin/auth/totp/setup', { body: { challengeId } });
  const session = await api('POST', '/v1/admin/auth/totp/confirm', {
    body: { challengeId, code: totp(secret) },
  });
  return { secret, token: session.accessToken };
}

async function fund(member, usdt, wallets) {
  for (let left = usdt; left > 0; left -= 10_000)
    await api('POST', '/v1/faucet/topups', {
      token: member.token,
      body: { asset: 'USDT', amount: units(Math.min(left, 10_000)) },
    });
  for (const [to, amount] of Object.entries(wallets))
    await api('POST', '/v1/ledger/transfers', {
      token: member.token,
      body: { assetId: USDT, from: 'funding', to, amount: units(amount) },
    });
}

const LEADS = [
  { nickname: 'Aria Quant', bio: 'Trend following on BTC perps. Low leverage, tight stops.' },
  { nickname: 'North Harbor', bio: 'Swing trades on majors, one or two positions at a time.' },
  { nickname: 'Delta Fox', bio: 'Short-term momentum with strict daily loss limits.' },
];

/** Three approved lead portfolios; the first is the one the tour follows. */
export async function createLeads(db, adminToken, password) {
  const leads = [];
  for (const [i, profile] of LEADS.entries()) {
    const member = await apiMember(db, `lead${i + 1}@example.com`, password, profile.nickname.split(' ')[0]);
    await fund(member, 30_000, { futures: 25_000 });
    // Filed in SQL: applying needs a 30-day-old account with 10 closed trades (CPY-6).
    const application = randomUUID();
    psql(
      db,
      `INSERT INTO copy_lead_applications (id, member_id, nickname, bio)
       VALUES ('${application}', '${member.id}', '${profile.nickname}', '${profile.bio}')`,
    );
    await api('POST', `/v1/admin/copytrading/lead-applications/${application}/approve`, {
      token: adminToken,
      body: {},
    });
    const { portfolio } = await api('GET', '/v1/copy/lead-portfolios/me', { token: member.token });
    await api('POST', '/v1/copy/lead-portfolios/me/transfers', {
      token: member.token,
      body: { direction: 'in', amount: units(5_000) },
    });
    leads.push({ ...member, ...profile, portfolioId: portfolio.id ?? portfolio.portfolioId });
  }
  return leads;
}

/**
 * Track records for the leaderboard, which lists a portfolio only after 7 trading days (CPY-40).
 * `copytrading.compute-stats` rewrites them every 5 minutes, so the tour calls this right before
 * it opens the page.
 */
export function demoStats(db, leads) {
  const stats = [
    { roi: 3420, pnl: 6840, mdd: 810, win: 6700, trades: 148, aum: 84_200, copiers: 37, days: 63 },
    { roi: 1985, pnl: 3970, mdd: 540, win: 6100, trades: 92, aum: 41_500, copiers: 21, days: 48 },
    { roi: 1210, pnl: 2420, mdd: 1130, win: 5500, trades: 310, aum: 18_900, copiers: 12, days: 35 },
  ];
  for (const [i, lead] of leads.entries()) {
    const s = stats[i];
    psql(
      db,
      `UPDATE copy_lead_portfolios SET created_at = now() - interval '${s.days + 9} days'
       WHERE id = '${lead.portfolioId}'`,
    );
    for (const period of ['7d', '30d', '90d', 'all'])
      psql(
        db,
        `INSERT INTO copy_lead_stats (portfolio_id, period, roi_bps, pnl, mdd_bps, win_rate_bps, closed_trades, aum, copiers, trading_days, computed_at)
         VALUES ('${lead.portfolioId}', '${period}', ${s.roi}, ${units(s.pnl)}, ${s.mdd}, ${s.win}, ${s.trades}, ${units(s.aum)}, ${s.copiers}, ${s.days}, now())
         ON CONFLICT (portfolio_id, period) DO UPDATE SET roi_bps = excluded.roi_bps, pnl = excluded.pnl,
           mdd_bps = excluded.mdd_bps, win_rate_bps = excluded.win_rate_bps, closed_trades = excluded.closed_trades,
           aum = excluded.aum, copiers = excluded.copiers, trading_days = excluded.trading_days, computed_at = excluded.computed_at`,
      );
    const equity = Array.from({ length: s.days }, (_, d) => {
      const progress = d / (s.days - 1);
      const value = 20_000 + s.pnl * progress + Math.sin(d / 3 + i) * 450 * Math.sin(progress * Math.PI);
      return `('${lead.portfolioId}', current_date - ${s.days - 1 - d}, ${units(value)}, now())`;
    });
    psql(
      db,
      `INSERT INTO copy_lead_equity_daily (portfolio_id, day, equity, updated_at) VALUES ${equity.join(',')}
       ON CONFLICT (portfolio_id, day) DO UPDATE SET equity = excluded.equity`,
    );
  }
}

/** Small spot and perp market orders on both sides, so the tape, last price and candles move. */
export async function startTaker(db, password) {
  const email = `taker-${randomUUID().slice(0, 8)}@example.com`;
  const member = await apiMember(db, email, password, 'Taker');
  await fund(member, 50_000, { spot: 40_000, futures: 10_000 });
  let running = true;
  const order = (symbol, side, quantity) =>
    api('POST', '/v1/spot/orders', {
      token: member.token,
      body: { symbol, side, type: 'MARKET', ...quantity },
    }).catch((e) => console.log(`taker: ${e.message}`));
  await order('BTCUSDT', 'BUY', { quoteQuantity: '6000' });
  await order('ETHUSDT', 'BUY', { quoteQuantity: '6000' });
  const loop = (async () => {
    for (let i = 0; running; i++) {
      const symbol = i % 3 === 2 ? 'ETHUSDT' : 'BTCUSDT';
      const size = (symbol === 'BTCUSDT' ? 0.001 : 0.02) * (1 + ((i * 7) % 5));
      await order(symbol, (i * 5) % 7 < 4 ? 'BUY' : 'SELL', { quantity: size.toFixed(4) });
      // The perp tape: one buy, then one sell, so the position stays flat.
      if (i % 2 === 0)
        await api('POST', '/v1/futures/orders', {
          token: member.token,
          body: { symbol: 'BTCUSDTPERP', side: i % 4 ? 'SELL' : 'BUY', type: 'MARKET', quantity: '0.002' },
        }).catch((e) => console.log(`taker: ${e.message}`));
      await sleep(900);
    }
  })();
  return async () => {
    running = false;
    await loop;
  };
}
