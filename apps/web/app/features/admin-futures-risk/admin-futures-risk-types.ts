import type {
  AdminFuturesFundFlow,
  AdminFuturesInsuranceFundOutputBody,
  AdminFuturesPosition,
  FuturesFundingRate,
  ListFuturesFundingRatesOutputBody,
} from '~/core/api/__generated__/admin/models';
import type { FuturesMarket } from '~/core/api/__generated__/member/models';

/** Staff risk rows (XAD-32), as the admin-futures operations return them. */
export type RiskPosition = AdminFuturesPosition;
export type RiskFundFlow = AdminFuturesFundFlow;
export type RiskInsuranceFund = AdminFuturesInsuranceFundOutputBody;
export type RiskFundingRate = FuturesFundingRate;
export type RiskFundingHistory = ListFuturesFundingRatesOutputBody;
/** A perp market with its risk parameters (FUT-1, RSK-6). */
export type RiskMarket = FuturesMarket;

/** A margin ratio from this value up is shown as close to liquidation (1 liquidates, RSK-3). */
export const RISK_RATIO_WARN = 0.8;

/** Minor units as digits, with thousands grouping for reading; never parsed to a float. */
export function groupDigits(value: string | null | undefined): string {
  if (!value) return '—';
  const negative = value.startsWith('-');
  const digits = negative ? value.slice(1) : value;
  const grouped = digits.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  return negative ? `−${grouped}` : grouped;
}

/** The tone of a margin ratio (a decimal fraction text, 1 or more is liquidatable). */
export function ratioTone(ratio: string | null | undefined): 'danger' | 'warning' | 'muted' {
  if (!ratio) return 'muted';
  const n = Number(ratio);
  if (!Number.isFinite(n)) return 'muted';
  return n >= 1 ? 'danger' : n >= RISK_RATIO_WARN ? 'warning' : 'muted';
}
