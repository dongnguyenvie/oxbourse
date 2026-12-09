import { ref } from 'vue';
import { followLeadTrader } from '~/core/api/__generated__/member/copytrading/copytrading';
import type { CopyMode } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import {
  invalid,
  MAX_FOLLOW_LEVERAGE,
  MAX_LOSS_BPS,
  MAX_STOP_LOSS_BPS,
  MAX_TAKE_PROFIT_BPS,
  parsePercent,
  parseUsdt,
} from '../copy-desk-format';

/** What the follow form holds, as typed (XUI-19). */
export interface FollowForm {
  portfolioId: string;
  mode: CopyMode;
  amount: string;
  fixedMargin: string;
  leverage: string;
  takeProfit: string;
  stopLoss: string;
  maxLoss: string;
  inviteCode: string;
  riskAccepted: boolean;
}

/**
 * XUI-19: `followLeadTrader` (CPY-10..CPY-17). Amounts parse to minor units without `Number`,
 * percents to basis points; a field out of range never reaches the API.
 */
export function useFollow() {
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function submit(form: FollowForm): Promise<boolean> {
    failure.value = null;
    const amount = parseUsdt(form.amount);
    const fixedMargin = form.mode === 'fixed_amount' ? parseUsdt(form.fixedMargin) : null;
    const leverageText = form.leverage.trim();
    const leverage = leverageText === '' ? 0 : Number(leverageText);
    const takeProfitBps = parsePercent(form.takeProfit, MAX_TAKE_PROFIT_BPS);
    const stopLossBps = parsePercent(form.stopLoss, MAX_STOP_LOSS_BPS);
    const maxLossBps = parsePercent(form.maxLoss, MAX_LOSS_BPS);
    if (
      !amount ||
      (form.mode === 'fixed_amount' && !fixedMargin) ||
      !Number.isInteger(leverage) ||
      leverage < 0 ||
      leverage > MAX_FOLLOW_LEVERAGE ||
      takeProfitBps === null ||
      stopLossBps === null ||
      maxLossBps === null ||
      !form.riskAccepted
    ) {
      failure.value = invalid();
      return false;
    }
    submitting.value = true;
    try {
      await followLeadTrader({
        portfolioId: form.portfolioId,
        amount,
        mode: form.mode,
        ...(fixedMargin ? { fixedMargin } : {}),
        leverage,
        takeProfitBps,
        stopLossBps,
        maxLossBps,
        ...(form.inviteCode.trim() ? { inviteCode: form.inviteCode.trim() } : {}),
      });
      return true;
    } catch (e) {
      failure.value = errorFailure(e);
      return false;
    } finally {
      submitting.value = false;
    }
  }

  return { submitting, failure, submit };
}
