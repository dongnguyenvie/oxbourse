// Compat API contract (XAP-32, XAP-30, XAP-33..35): a ccxt client of the widespread `/api/v3`
// layout, pointed at Oxbourse, runs exchangeInfo, the public reads, balances, place / query /
// cancel orders, trades between two members, the error mapping and the user data stream against
// `oxb_app`'s `compat_contract_server` example (the whole single deploy on Postgres).
//
// Needs `TEST_DATABASE_URL` (a Postgres the suite may migrate and write test rows to); skipped
// when unset. Positions belong to the futures plan (XAP-35): not covered here.
import { after, before, describe, test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHmac, randomBytes } from 'node:crypto';
import http from 'node:http';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import readline from 'node:readline';
import ccxt from 'ccxt';

import { oxbourse } from '../src/oxbourse-exchange.mjs';

const RUST_API = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../../apps/rust-api');
// ETHUSDT: one lot at one tick is one quote minor unit; see the BTCUSDT case below
const SYMBOL = 'ETH/USDT';
const skip = process.env.TEST_DATABASE_URL ? false : 'set TEST_DATABASE_URL to run the compat contract';

let server;
let env;
let maker;
let taker;

function startServer() {
  const port = String(17_000 + Math.floor(Math.random() * 2_000));
  const child = spawn(
    'cargo',
    ['run', '-q', '-p', 'oxb_app', '--example', 'compat_contract_server', '--', port],
    { cwd: RUST_API, stdio: ['pipe', 'pipe', 'inherit'], env: process.env },
  );
  return new Promise((resolve, reject) => {
    const lines = readline.createInterface({ input: child.stdout });
    const timer = setTimeout(() => reject(new Error('compat_contract_server did not start')), 900_000);
    lines.on('line', (line) => {
      if (line.startsWith('{')) {
        clearTimeout(timer);
        resolve({ child, env: JSON.parse(line) });
      }
    });
    child.on('exit', (code) => {
      clearTimeout(timer);
      reject(new Error(`compat_contract_server exited with ${code}`));
    });
  });
}

/** Polls `read` until `ok` holds (the compat reads follow the projected tables, XAP-34). */
async function eventually(read, ok, what, ms = 10_000) {
  const end = Date.now() + ms;
  let last;
  for (;;) {
    last = await read();
    if (ok(last)) return last;
    if (Date.now() > end) assert.fail(`${what}: last ${JSON.stringify(last)}`);
    await new Promise((r) => setTimeout(r, 100));
  }
}

/** A signed compat call by hand (XAP-7 compat params), for what ccxt does not call. */
async function signed(account, method, route, params = {}) {
  const query = new URLSearchParams({
    ...params,
    timestamp: String(Date.now()),
    recvWindow: '5000',
  }).toString();
  const signature = createHmac('sha256', account.secret).update(query).digest('hex');
  const res = await fetch(`${env.baseUrl}${route}?${query}&signature=${signature}`, {
    method,
    headers: { 'X-OXB-APIKEY': account.apiKey },
  });
  return { status: res.status, body: await res.json() };
}

/** A WebSocket upgrade request by hand, to read the HTTP answer of a refused handshake. */
function upgrade(route) {
  return new Promise((resolve, reject) => {
    const req = http.get(`${env.baseUrl}${route}`, {
      headers: {
        Connection: 'Upgrade',
        Upgrade: 'websocket',
        'Sec-WebSocket-Version': '13',
        'Sec-WebSocket-Key': randomBytes(16).toString('base64'),
      },
    });
    req.on('upgrade', (res, socket) => {
      socket.destroy();
      resolve({ status: res.statusCode, body: '' });
    });
    req.on('response', (res) => {
      let body = '';
      res.on('data', (c) => (body += c));
      res.on('end', () => resolve({ status: res.statusCode, body }));
    });
    req.on('error', reject);
  });
}

/** Equal up to float noise (ccxt parses the 8-decimal strings to numbers). */
function near(a, b, what) {
  assert.ok(Math.abs(a - b) < 1e-9, `${what}: ${a} ≠ ${b}`);
}

describe('compat contract (XAP-32)', { skip }, () => {
  before(async () => {
    ({ child: server, env } = await startServer());
    maker = oxbourse(env.baseUrl, env.accounts[0]);
    taker = oxbourse(env.baseUrl, env.accounts[1]);
    await maker.loadMarkets();
    await taker.loadMarkets();
  });

  after(async () => {
    if (!server) return;
    // closing stdin lets the server drop its database and exit; kill it if it does not
    const exited = new Promise((resolve) => server.on('exit', resolve));
    server.stdin.end();
    const timer = setTimeout(() => server.kill(), 20_000);
    await exited;
    clearTimeout(timer);
  });

  test('exchangeInfo: markets carry the filters as precision and limits', () => {
    const m = maker.market(SYMBOL);
    assert.equal(m.id, 'ETHUSDT');
    assert.equal(m.spot, true);
    assert.equal(m.active, true);
    assert.equal(m.base, 'ETH');
    assert.equal(m.quote, 'USDT');
    assert.equal(m.precision.price, 0.01, 'PRICE_FILTER tickSize');
    assert.equal(m.precision.amount, 0.0001, 'LOT_SIZE stepSize');
    assert.equal(m.limits.cost.min, 5, 'MIN_NOTIONAL / NOTIONAL');
    assert.ok(maker.markets['BTC/USDT'], 'every market listed');
  });

  test('public reads: time, order book, trades, ticker, candles', async () => {
    const time = await maker.fetchTime();
    assert.ok(Math.abs(time - Date.now()) < 60_000, 'server time near ours');
    const book = await maker.fetchOrderBook(SYMBOL);
    assert.ok(Array.isArray(book.bids) && Array.isArray(book.asks));
    assert.equal(typeof book.nonce, 'number', 'lastUpdateId');
    assert.ok(Array.isArray(await maker.fetchTrades(SYMBOL)));
    assert.ok(Array.isArray(await maker.fetchOHLCV(SYMBOL, '1m')));
    const ticker = await maker.fetchTicker(SYMBOL);
    assert.equal(ticker.symbol, SYMBOL);
  });

  test('balances: the funded spot wallet', async () => {
    const b = await maker.fetchBalance();
    assert.equal(b.USDT.free, 1_000_000);
    assert.equal(b.USDT.used, 0);
    assert.equal(b.ETH.free, 100);
    assert.equal(b.BTC.free, 10);
  });

  test('the development markets take orders: BTCUSDT', async () => {
    // the seeded BTCUSDT (tick 0.01, step 0.00001, USDT scale 6) must make whole engine units
    // (SPT-10, XAD-21); an order on it must not answer -1000
    const o = await maker.createOrder('BTC/USDT', 'limit', 'buy', 0.001, 20_000);
    assert.ok(o.id);
    await maker.cancelOrder(o.id, 'BTC/USDT');
  });

  test('limit order: place, query, list open, cancel; the hold comes and goes', async () => {
    const o = await maker.createOrder(SYMBOL, 'limit', 'buy', 0.01, 2_000, {
      clientOrderId: 'contract-rest-1',
    });
    assert.ok(o.id, 'an order id');
    assert.equal(o.clientOrderId, 'contract-rest-1');
    assert.equal(o.type, 'limit');
    assert.equal(o.side, 'buy');
    assert.equal(o.price, 2_000);
    assert.equal(o.amount, 0.01);
    const open = await eventually(
      () => maker.fetchOrder(o.id, SYMBOL),
      (x) => x.status === 'open',
      'order open',
    );
    assert.equal(open.filled, 0);
    assert.equal(open.remaining, 0.01);
    const list = await maker.fetchOpenOrders(SYMBOL);
    assert.ok(
      list.some((x) => x.id === o.id),
      'in openOrders',
    );
    const held = await eventually(
      () => maker.fetchBalance(),
      (b) => b.USDT.used === 20,
      'hold of 20 USDT',
    );
    assert.equal(held.USDT.free, 1_000_000 - 20);
    // a second open order with the same client id is refused (XAP-34)
    await assert.rejects(
      maker.createOrder(SYMBOL, 'limit', 'buy', 0.01, 2_000, { clientOrderId: 'contract-rest-1' }),
      ccxt.ExchangeError,
    );
    const c = await maker.cancelOrder(o.id, SYMBOL);
    assert.equal(c.id, o.id);
    const gone = await eventually(
      () => maker.fetchOrder(o.id, SYMBOL),
      (x) => x.status === 'canceled',
      'canceled',
    );
    assert.equal(gone.filled, 0);
    await eventually(
      () => maker.fetchBalance(),
      (b) => b.USDT.used === 0 && b.USDT.free === 1_000_000,
      'hold released',
    );
    const all = await maker.fetchOrders(SYMBOL);
    assert.ok(
      all.some((x) => x.id === o.id && x.status === 'canceled'),
      'in allOrders',
    );
  });

  test('trade between two members: fills, my trades, fees, balances', async () => {
    const sell = await maker.createOrder(SYMBOL, 'limit', 'sell', 0.1, 3_000);
    await eventually(
      () => maker.fetchOrder(sell.id, SYMBOL),
      (x) => x.status === 'open',
      'sell rests',
    );
    const buy = await taker.createOrder(SYMBOL, 'limit', 'buy', 0.1, 3_000);
    const filled = await eventually(
      () => taker.fetchOrder(buy.id, SYMBOL),
      (x) => x.status === 'closed',
      'buy filled',
    );
    near(filled.filled, 0.1, 'filled');
    near(filled.cost, 300, 'cost');
    near(filled.average, 3_000, 'average');
    const made = await eventually(
      () => maker.fetchOrder(sell.id, SYMBOL),
      (x) => x.status === 'closed',
      'sell filled',
    );
    near(made.filled, 0.1, 'maker filled');

    const mine = await eventually(
      () => taker.fetchMyTrades(SYMBOL),
      (t) => t.some((x) => x.order === buy.id),
      'taker trade',
    );
    const t = mine.find((x) => x.order === buy.id);
    assert.equal(t.side, 'buy');
    assert.equal(t.price, 3_000);
    near(t.amount, 0.1, 'trade amount');
    assert.equal(t.takerOrMaker, 'taker');
    // 0.10 % of what each side receives, rounded up (SPT-6)
    assert.equal(t.fee.currency, 'ETH');
    near(t.fee.cost, 0.0001, 'taker fee');
    const theirs = await eventually(
      () => maker.fetchMyTrades(SYMBOL),
      (x) => x.some((y) => y.order === sell.id),
      'maker trade',
    );
    const m = theirs.find((x) => x.order === sell.id);
    assert.equal(m.takerOrMaker, 'maker');
    assert.equal(m.fee.currency, 'USDT');
    near(m.fee.cost, 0.3, 'maker fee');

    await eventually(
      () => taker.fetchBalance(),
      (b) => Math.abs(b.ETH.free - (100 + 0.1 - 0.0001)) < 1e-9 && b.USDT.free === 1_000_000 - 300,
      'taker balances after the fill',
    );
    await eventually(
      () => maker.fetchBalance(),
      (b) =>
        Math.abs(b.ETH.free - (100 - 0.1)) < 1e-9 && Math.abs(b.USDT.free - (1_000_000 + 300 - 0.3)) < 1e-9,
      'maker balances after the fill',
    );
    // the public trade and ticker see it
    const pub = await eventually(
      () => maker.fetchTrades(SYMBOL),
      (x) => x.length > 0,
      'public trade',
    );
    assert.equal(pub.at(-1).price, 3_000);
    const ticker = await eventually(
      () => maker.fetchTicker(SYMBOL),
      (x) => x.last === 3_000,
      'ticker last',
    );
    assert.equal(ticker.last, 3_000);
  });

  test('time in force: IOC expires, FOK is refused whole, post-only that would take is refused', async () => {
    const ask = await maker.createOrder(SYMBOL, 'limit', 'sell', 0.02, 3_100);
    await eventually(
      () => maker.fetchOrder(ask.id, SYMBOL),
      (x) => x.status === 'open',
      'ask rests',
    );
    const ioc = await taker.createOrder(SYMBOL, 'limit', 'buy', 0.05, 3_100, { timeInForce: 'IOC' });
    const iocDone = await eventually(
      () => taker.fetchOrder(ioc.id, SYMBOL),
      (x) => x.status !== 'open',
      'ioc done',
    );
    near(iocDone.filled, 0.02, 'ioc filled');
    assert.ok(['expired', 'canceled'].includes(iocDone.status), iocDone.status);

    const ask2 = await maker.createOrder(SYMBOL, 'limit', 'sell', 0.01, 3_200);
    await eventually(
      () => maker.fetchOrder(ask2.id, SYMBOL),
      (x) => x.status === 'open',
      'ask2 rests',
    );
    const fok = await taker
      .createOrder(SYMBOL, 'limit', 'buy', 0.02, 3_200, { timeInForce: 'FOK' })
      .catch((e) => e);
    if (fok instanceof Error) {
      assert.ok(fok instanceof ccxt.ExchangeError, String(fok));
    } else {
      const f = await eventually(
        () => taker.fetchOrder(fok.id, SYMBOL),
        (x) => x.status !== 'open',
        'fok done',
      );
      assert.equal(f.filled, 0, 'a FOK that cannot fill trades nothing');
      assert.ok(['rejected', 'expired', 'canceled'].includes(f.status), f.status);
    }
    const post = await taker
      .createOrder(SYMBOL, 'limit', 'buy', 0.01, 3_200, { postOnly: true })
      .catch((e) => e);
    if (post instanceof Error) {
      assert.ok(post instanceof ccxt.ExchangeError, String(post));
    } else {
      const p = await eventually(
        () => taker.fetchOrder(post.id, SYMBOL),
        (x) => x.status !== 'open',
        'post-only done',
      );
      assert.equal(p.filled, 0, 'post-only never takes');
    }
    await maker.cancelOrder(ask2.id, SYMBOL);
  });

  test('market orders: buy by quote amount, sell by quantity', async () => {
    const ask = await maker.createOrder(SYMBOL, 'limit', 'sell', 0.1, 3_010);
    await eventually(
      () => maker.fetchOrder(ask.id, SYMBOL),
      (x) => x.status === 'open',
      'ask rests',
    );
    const buy = await taker.createMarketBuyOrderWithCost(SYMBOL, 60.2);
    const b = await eventually(
      () => taker.fetchOrder(buy.id, SYMBOL),
      (x) => x.status === 'closed',
      'market buy done',
    );
    near(b.filled, 0.02, 'market buy filled');
    near(b.cost, 60.2, 'market buy cost');

    const bid = await maker.createOrder(SYMBOL, 'limit', 'buy', 0.03, 2_990);
    await eventually(
      () => maker.fetchOrder(bid.id, SYMBOL),
      (x) => x.status === 'open',
      'bid rests',
    );
    const sell = await taker.createOrder(SYMBOL, 'market', 'sell', 0.01);
    const s = await eventually(
      () => taker.fetchOrder(sell.id, SYMBOL),
      (x) => x.status === 'closed',
      'market sell done',
    );
    near(s.filled, 0.01, 'market sell filled');
    near(s.average, 2_990, 'market sell price');
    await maker.cancelOrder(ask.id, SYMBOL);
    await maker.cancelOrder(bid.id, SYMBOL);
  });

  test('errors map to the ccxt error classes (XAP-33)', async () => {
    await assert.rejects(maker.fetchOrder('999999999', SYMBOL), ccxt.OrderNotFound, '-2013');
    await assert.rejects(maker.cancelOrder('999999999', SYMBOL), ccxt.OrderNotFound, '-2011');
    // ccxt leaves the response body out of an exact-message error, so the class is asserted on the
    // ccxt call and the code on the same request sent by hand
    await assert.rejects(
      maker.createOrder(SYMBOL, 'limit', 'buy', 1_000, 3_000),
      ccxt.InsufficientFunds,
      '-2010',
    );
    const broke = await signed(env.accounts[0], 'POST', '/api/v3/order', {
      symbol: 'ETHUSDT',
      side: 'BUY',
      type: 'LIMIT',
      timeInForce: 'GTC',
      quantity: '1000',
      price: '3000',
    });
    assert.equal(broke.body.code, -2010, JSON.stringify(broke.body));
    await assert.rejects(maker.publicGetDepth({ symbol: 'NOPEUSDT' }), ccxt.BadSymbol, '-1121');
    await assert.rejects(
      maker.privatePostOrder({
        symbol: 'ETHUSDT',
        side: 'BUY',
        type: 'LIMIT',
        timeInForce: 'GTC',
        quantity: '0.01',
        price: '2000.005',
      }),
      ccxt.InvalidOrder,
      '-1013 tick',
    );
    const offTick = await signed(env.accounts[0], 'POST', '/api/v3/order', {
      symbol: 'ETHUSDT',
      side: 'BUY',
      type: 'LIMIT',
      timeInForce: 'GTC',
      quantity: '0.01',
      price: '2000.005',
    });
    assert.equal(offTick.body.code, -1013, JSON.stringify(offTick.body));
    const wrong = oxbourse(env.baseUrl, { apiKey: env.accounts[0].apiKey, secret: 'f'.repeat(64) });
    await wrong.loadMarkets();
    await assert.rejects(wrong.fetchBalance(), ccxt.AuthenticationError, '-1022');
    const unknown = oxbourse(env.baseUrl, { apiKey: 'oxb' + '0'.repeat(40), secret: 'x' });
    await unknown.loadMarkets();
    await assert.rejects(unknown.fetchBalance(), ccxt.AuthenticationError, '-2015 / -2014');
    const readOnly = oxbourse(env.baseUrl, {
      apiKey: env.accounts[0].readApiKey,
      secret: env.accounts[0].readSecret,
    });
    await readOnly.loadMarkets();
    const b = await readOnly.fetchBalance();
    assert.ok(b.USDT, 'READ reads');
    await assert.rejects(
      readOnly.createOrder(SYMBOL, 'limit', 'buy', 0.01, 2_000),
      ccxt.PermissionDenied,
      'TRADE scope',
    );
    const noScope = await signed(
      { apiKey: env.accounts[0].readApiKey, secret: env.accounts[0].readSecret },
      'POST',
      '/api/v3/order',
      { symbol: 'ETHUSDT', side: 'BUY', type: 'LIMIT', timeInForce: 'GTC', quantity: '0.01', price: '2000' },
    );
    assert.equal(noScope.body.code, -2015, JSON.stringify(noScope.body));
  });

  test('filter failures, a lack of funds and a missing scope reach a ccxt client with their class (XAP-33)', async () => {
    // ccxt classifies -1013 and -2010 by the layout's message texts (`Filter failure: …`,
    // `Account has insufficient balance …`), and reads an HTTP 403 as the layout's firewall
    // (DDoSProtection, back off) rather than a permission refusal
    const readOnly = oxbourse(env.baseUrl, {
      apiKey: env.accounts[0].readApiKey,
      secret: env.accounts[0].readSecret,
    });
    await readOnly.loadMarkets();
    await assert.rejects(readOnly.createOrder(SYMBOL, 'limit', 'buy', 0.01, 2_000), ccxt.PermissionDenied);
    await assert.rejects(
      maker.privatePostOrder({
        symbol: 'ETHUSDT',
        side: 'BUY',
        type: 'LIMIT',
        timeInForce: 'GTC',
        quantity: '0.01',
        price: '2000.005',
      }),
      ccxt.InvalidOrder,
    );
    await assert.rejects(maker.createOrder(SYMBOL, 'limit', 'buy', 1_000, 3_000), ccxt.InsufficientFunds);
  });

  test('user data stream: the ccxt listen key call', async () => {
    // the client creates the key with the API key header alone, as the layout does (XAP-32)
    const r = await maker.publicPostUserDataStream();
    assert.equal(typeof r.listenKey, 'string');
  });

  test('user data stream: executionReport and outboundAccountPosition', async () => {
    const created = await signed(env.accounts[0], 'POST', '/api/v3/userDataStream');
    assert.equal(created.status, 200, JSON.stringify(created.body));
    const { listenKey } = created.body;
    const again = await signed(env.accounts[0], 'POST', '/api/v3/userDataStream');
    assert.equal(again.body.listenKey, listenKey, 'one live key per member');
    const bad = await upgrade('/ws/nope');
    assert.equal(bad.status, 400, 'an unknown listen key is refused');
    assert.equal(JSON.parse(bad.body).code, -1125);

    const ws = new WebSocket(`${env.baseUrl.replace(/^http/, 'ws')}/ws/${listenKey}`);
    const events = [];
    ws.addEventListener('message', (m) => events.push(JSON.parse(String(m.data))));
    await new Promise((resolve, reject) => {
      ws.addEventListener('open', resolve);
      ws.addEventListener('error', reject);
    });
    const o = await maker.createOrder(SYMBOL, 'limit', 'buy', 0.01, 2_900);
    const report = await eventually(
      () => events.find((e) => e.e === 'executionReport' && String(e.i) === o.id && e.x === 'NEW'),
      Boolean,
      'executionReport NEW',
    );
    assert.equal(report.s, 'ETHUSDT');
    assert.equal(report.S, 'BUY');
    await maker.cancelOrder(o.id, SYMBOL);
    await eventually(
      () => events.find((e) => e.e === 'executionReport' && String(e.i) === o.id && e.x === 'CANCELED'),
      Boolean,
      'executionReport CANCELED',
    );
    await eventually(
      () => events.find((e) => e.e === 'outboundAccountPosition'),
      Boolean,
      'outboundAccountPosition',
      15_000,
    );
    const closed = new Promise((resolve) => ws.addEventListener('close', (e) => resolve(e.code)));
    const del = await signed(env.accounts[0], 'DELETE', '/api/v3/userDataStream', { listenKey });
    assert.equal(del.status, 200);
    const code = await Promise.race([closed, new Promise((r) => setTimeout(() => r('open'), 15_000))]);
    assert.equal(code, 1008, 'the socket closes once its key is deleted');
  });
});
