// OXB-16.5: the quote rules of the futures order form (FUT-27, FUT-28, XUI-34) and what a close
// answer means (FUT-12, XAP-5). Pure helpers, run under plain `node --test`; each case feeds the
// helper an answer and asserts the decision, not the source text.
import assert from 'node:assert/strict';
import { test } from 'node:test';

const request = () => import('../app/features/futures-trade/preview-request.ts');
const outcome = () => import('../app/features/futures-positions/close-outcome.ts');

const draft = (over = {}) => ({
  side: 'BUY',
  kind: 'LIMIT',
  tif: 'GTC',
  price: '49000',
  quantity: '1',
  reduceOnly: false,
  intent: 'OPEN',
  leverage: 10,
  stopPrice: '',
  workingType: 'MARK_PRICE',
  takeProfit: '',
  stopLoss: '',
  ...over,
});

test('a close answer is classified by what it filled (FUT-12)', async () => {
  const { closeOutcome } = await outcome();
  assert.deepEqual(closeOutcome({ status: 'REJECTED', rejectReason: 'REDUCE_ONLY_REJECTED' }), {
    kind: 'REJECTED',
    resolved: true,
  });
  assert.deepEqual(closeOutcome({ status: 'FILLED', executedQuantity: '1' }), {
    kind: 'FILLED',
    resolved: true,
  });
  // a thin book: part filled and the rest still working keeps its key; once ended it is final
  assert.deepEqual(closeOutcome({ status: 'PARTIALLY_FILLED', executedQuantity: '0.4' }), {
    kind: 'PARTIAL',
    resolved: false,
  });
  assert.deepEqual(closeOutcome({ status: 'EXPIRED', executedQuantity: '0.4' }), {
    kind: 'PARTIAL',
    resolved: true,
  });
  // nothing filled: the position is not closed, and it is not a success
  for (const status of ['EXPIRED', 'CANCELED'])
    assert.deepEqual(closeOutcome({ status, executedQuantity: '0' }), {
      kind: 'NOT_CLOSED',
      resolved: true,
    });
  // in flight: no fill known, the attempt is unresolved
  for (const status of ['PENDING', 'NEW'])
    assert.deepEqual(closeOutcome({ status }), { kind: 'WAITING', resolved: false });
});

test('the preview body carries the draft and nothing it does not need (FUT-27)', async () => {
  const { previewBody } = await request();
  const body = previewBody('BTCUSDTPERP', draft({ takeProfit: ' 55000 ' }), false, { mode: 'quantity' });
  assert.deepEqual(body, {
    symbol: 'BTCUSDTPERP',
    side: 'BUY',
    type: 'LIMIT',
    leverage: 10,
    quantity: '1',
    reduceOnly: false,
    timeInForce: 'GTC',
    price: '49000',
    takeProfitPrice: '55000',
  });
  // a share sends the percentage and no quantity, clamped to 0..100
  const pct = previewBody('BTCUSDTPERP', draft({ quantity: '' }), false, { mode: 'percent', percent: 140 });
  assert.equal(pct.quantityPercent, 100);
  assert.equal('quantity' in pct, false);
  // hedge mode names the side a close trades instead of reduceOnly
  const hedge = previewBody('BTCUSDTPERP', draft({ intent: 'CLOSE' }), true, { mode: 'quantity' });
  assert.equal(hedge.positionSide, 'SHORT');
  assert.equal('reduceOnly' in hedge, false);
});

test('a draft that cannot be quoted yet asks nothing', async () => {
  const { previewBody } = await request();
  const ask = (d, size = { mode: 'quantity' }) => previewBody('BTCUSDTPERP', d, false, size);
  assert.equal(ask(draft({ quantity: '' })), null);
  assert.equal(ask(draft({ price: '' })), null);
  assert.equal(ask(draft({ kind: 'STOP_MARKET', stopPrice: '' })), null);
  assert.equal(ask(draft({ leverage: 0 })), null);
  // a percentage needs no typed quantity
  assert.notEqual(ask(draft({ quantity: '' }), { mode: 'percent', percent: 50 }), null);
});

test('an order is sent only with a quote of exactly the current draft (FUT-28, XUI-34)', async () => {
  const { maySubmit, previewBody, previewKey } = await request();
  const quote = { eligible: true, admittedQuantity: '1' };
  const bodyA = previewBody('BTCUSDTPERP', draft(), false, { mode: 'quantity' });
  const bodyB = previewBody('BTCUSDTPERP', draft({ quantity: '2' }), false, { mode: 'quantity' });
  const keyA = previewKey(bodyA, 'acct-1');
  const keyB = previewKey(bodyB, 'acct-1');
  assert.notEqual(keyA, keyB);
  assert.notEqual(keyA, previewKey(bodyA, 'acct-2'), 'the account state is part of the quote');

  const ready = { status: 'ready', quoteKey: keyA, currentKey: keyA, quote };
  assert.equal(maySubmit(ready), true);
  // the draft moved on: the old answer cannot authorise the new draft
  assert.equal(maySubmit({ ...ready, currentKey: keyB }), false);
  // loading, failed and idle never submit; there is no local fallback
  for (const status of ['idle', 'loading', 'failed']) assert.equal(maySubmit({ ...ready, status }), false);
  assert.equal(maySubmit({ ...ready, quote: null }), false);
  // an ineligible quote and a zero size do not submit
  assert.equal(maySubmit({ ...ready, quote: { eligible: false, admittedQuantity: '1' } }), false);
  assert.equal(maySubmit({ ...ready, quote: { eligible: true, admittedQuantity: '0' } }), false);
  assert.equal(maySubmit({ ...ready, quote: { eligible: true, admittedQuantity: '0.000' } }), false);
});

test('a refusal code maps to its own text, an unknown one to the generic text', async () => {
  const { refusalKey, NO_AFFORDABLE_SIZE } = await request();
  assert.equal(refusalKey('INSUFFICIENT_MARGIN'), 'INSUFFICIENT_MARGIN');
  assert.equal(refusalKey(NO_AFFORDABLE_SIZE), NO_AFFORDABLE_SIZE);
  assert.equal(refusalKey('SOMETHING_NEW'), 'unknown');
  assert.equal(refusalKey(null), 'unknown');
});
