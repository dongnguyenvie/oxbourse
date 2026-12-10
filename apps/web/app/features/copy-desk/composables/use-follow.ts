import { COPY_MAX_LEVERAGE, COPY_MAX_LOSS_BPS, COPY_MAX_TAKE_PROFIT_BPS } from '@repo/core';
import { ref } from 'vue';
import { followLeadTrader } from '~/core/api/__generated__/member/copytrading/copytrading';
import type { CopyMode } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { invalid, parsePercent, parseUsdt } from '../copy-desk-format';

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

  /** `null` on success (ENG-302); the failure also stays in `failure` for the form. */
  async function submit(form: FollowForm): Promise<ApiFailure | null> {
    failure.value = null;
    const amount = parseUsdt(form.amount);
    const fixedMargin = form.mode === 'fixed_amount' ? parseUsdt(form.fixedMargin) : null;
    const leverageText = form.leverage.trim();
    const leverage = leverageText === '' ? 0 : Number(leverageText);
    const takeProfitBps = parsePercent(form.takeProfit, COPY_MAX_TAKE_PROFIT_BPS);
    const stopLossBps = parsePercent(form.stopLoss, COPY_MAX_LOSS_BPS);
    const maxLossBps = parsePercent(form.maxLoss, COPY_MAX_LOSS_BPS);
    if (
      !amount ||
      (form.mode === 'fixed_amount' && !fixedMargin) ||
      !Number.isInteger(leverage) ||
      leverage < 0 ||
      leverage > COPY_MAX_LEVERAGE ||
      takeProfitBps === null ||
      stopLossBps === null ||
      maxLossBps === null ||
      !form.riskAccepted
    ) {
      failure.value = invalid();
      return failure.value;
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
      return null;
    } catch (e) {
      failure.value = errorFailure(e);
      return failure.value;
    } finally {
      submitting.value = false;
    }
  }

  return { submitting, failure, submit };
}
