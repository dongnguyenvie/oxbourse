import { ErrorCode } from '@repo/core';
import { ref } from 'vue';
import {
  cancelAllMyLeadPortfolioOrders,
  cancelMyLeadPortfolioOrder,
  closeMyLeadPortfolioPosition,
  getMyLeadApplication,
  getMyLeadPortfolio,
  getMyLeadPortfolioBalance,
  listMyCopyProfitShares,
  listMyLeadPortfolioOpenOrders,
  listMyLeadPortfolioPositions,
  listMyLeadPortfolioTransfers,
  placeMyLeadPortfolioOrder,
  transferMyLeadPortfolioFunds,
} from '~/core/api/__generated__/member/copytrading/copytrading';
import type {
  CopyProfitShareView,
  LeadApplication,
  LeadPortfolio,
  LeadPortfolioBalance,
  LeadPortfolioOrder,
  LeadPortfolioPosition,
  LeadPortfolioTransfer,
  PlaceMyLeadPortfolioOrderRequestSide,
  PlaceMyLeadPortfolioOrderRequestType,
  TransferMyLeadPortfolioFundsRequestDirection,
} from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { invalid, parseUsdt } from '../copy-desk-format';
import { allPages } from '../lead-rules';

const POSITIVE_DECIMAL = /^(?!0+(\.0+)?$)\d+(\.\d+)?$/;

export interface OrderForm {
  symbol: string;
  side: PlaceMyLeadPortfolioOrderRequestSide;
  type: Extract<PlaceMyLeadPortfolioOrderRequestType, 'MARKET' | 'LIMIT'>;
  quantity: string;
  price: string;
  reduceOnly: boolean;
}

/**
 * XUI-21: the lead desk. The application or the portfolio, the portfolio account (balance,
 * positions, open orders, transfers) and the shares earned. Every write keeps one
 * `Idempotency-Key` per form until it succeeds (CPY-70, CPY-72).
 */
export function useLeadDesk() {
  const application = ref<LeadApplication | null>(null);
  const portfolio = ref<LeadPortfolio | null>(null);
  const balance = ref<LeadPortfolioBalance | null>(null);
  const positions = ref<LeadPortfolioPosition[]>([]);
  const orders = ref<LeadPortfolioOrder[]>([]);
  const transfers = ref<LeadPortfolioTransfer[]>([]);
  const shares = ref<CopyProfitShareView[]>([]);
  const loaded = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const actionFailure = ref<ApiFailure | null>(null);
  const busy = ref(false);
  let transferKey = crypto.randomUUID();
  let orderKey = crypto.randomUUID();

  /** A 404 is "no such thing yet" (not a lead trader), anything else is a failure. */
  async function orNull<T>(call: Promise<T>): Promise<T | null> {
    try {
      return await call;
    } catch (e) {
      if (errorFailure(e).code === ErrorCode.NOT_FOUND) return null;
      throw e;
    }
  }

  async function refreshAccount() {
    const [b, p, o, t] = await Promise.all([
      getMyLeadPortfolioBalance(),
      listMyLeadPortfolioPositions(),
      listMyLeadPortfolioOpenOrders({ first: 50 }),
      listMyLeadPortfolioTransfers({ first: 20 }),
    ]);
    balance.value = b.balance;
    positions.value = p.positions;
    orders.value = o.data ?? [];
    transfers.value = t.data ?? [];
  }

  async function refresh() {
    try {
      portfolio.value = (await orNull(getMyLeadPortfolio()))?.portfolio ?? null;
      application.value = portfolio.value
        ? null
        : ((await orNull(getMyLeadApplication()))?.application ?? null);
      if (portfolio.value) {
        await refreshAccount();
        // Every page: the earned total sums all of them (XUI-21).
        shares.value = await allPages((after) =>
          listMyCopyProfitShares({ first: 100, role: 'lead', ...(after ? { after } : {}) }),
        );
      }
      loaded.value = true;
      failure.value = null;
    } catch (e) {
      failure.value = errorFailure(e);
    }
  }

  /**
   * Runs one write, keeps its failure for the form, refreshes the account on success; `null` on
   * success (ENG-302).
   */
  async function act(run: () => Promise<unknown>): Promise<ApiFailure | null> {
    actionFailure.value = null;
    busy.value = true;
    try {
      await run();
      await refreshAccount();
      return null;
    } catch (e) {
      actionFailure.value = errorFailure(e);
      return actionFailure.value;
    } finally {
      busy.value = false;
    }
  }

  async function transfer(direction: TransferMyLeadPortfolioFundsRequestDirection, amountText: string) {
    const amount = parseUsdt(amountText);
    if (!amount) {
      actionFailure.value = invalid();
      return actionFailure.value;
    }
    const refused = await act(() =>
      transferMyLeadPortfolioFunds({ direction, amount }, { headers: { 'Idempotency-Key': transferKey } }),
    );
    if (!refused) transferKey = crypto.randomUUID();
    return refused;
  }

  async function placeOrder(form: OrderForm) {
    const symbol = form.symbol.trim().toUpperCase();
    if (
      !symbol ||
      !POSITIVE_DECIMAL.test(form.quantity.trim()) ||
      (form.type === 'LIMIT' && !POSITIVE_DECIMAL.test(form.price.trim()))
    ) {
      actionFailure.value = invalid();
      return actionFailure.value;
    }
    const refused = await act(() =>
      placeMyLeadPortfolioOrder(
        {
          symbol,
          side: form.side,
          type: form.type,
          quantity: form.quantity.trim(),
          ...(form.type === 'LIMIT' ? { price: form.price.trim() } : {}),
          ...(form.reduceOnly ? { reduceOnly: true } : {}),
        },
        { headers: { 'Idempotency-Key': orderKey } },
      ),
    );
    if (!refused) orderKey = crypto.randomUUID();
    return refused;
  }

  const cancelOrder = (orderId: string) => act(() => cancelMyLeadPortfolioOrder(orderId));
  const cancelAll = () => act(() => cancelAllMyLeadPortfolioOrders());
  const closePosition = (symbol: string) =>
    act(() =>
      closeMyLeadPortfolioPosition(symbol, {}, { headers: { 'Idempotency-Key': crypto.randomUUID() } }),
    );

  return {
    application,
    portfolio,
    balance,
    positions,
    orders,
    transfers,
    shares,
    loaded,
    failure,
    actionFailure,
    busy,
    refresh,
    transfer,
    placeOrder,
    cancelOrder,
    cancelAll,
    closePosition,
  };
}

export type LeadDeskState = ReturnType<typeof useLeadDesk>;
