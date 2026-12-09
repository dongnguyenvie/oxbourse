import type { BinaryOrder, BinaryRound } from '~/core/api/__generated__/member/models';

export type BinaryRoundRow = BinaryRound;
export type BinaryOrderRow = BinaryOrder;

/** The book of the active mode (LED-1, PAP-3): real money or paper. */
export type BinaryBook = 'real' | 'paper';
export const BINARY_BOOKS: readonly BinaryBook[] = ['real', 'paper'];

/** Round lengths in minutes the screen offers (BIN-1). */
export const ROUND_LENGTHS = [1, 5] as const;
export type RoundLength = (typeof ROUND_LENGTHS)[number];

/** The quote asset of every binary symbol is USDT, 6 decimals (BIN-1, EXC-11). */
export const QUOTE_SCALE = 6;

/** Stake presets in whole USDT (XUI-3). */
export const STAKE_PRESETS = ['5', '10', '25', '50', '100'] as const;

const INDEX_SYMBOL = /^([A-Z0-9]{2,12})USDT$/;

/** `BTCUSDT` → `BTC`; null when the route param is not a USDT index symbol. */
export function baseOfIndex(indexSymbol: string): string | null {
  return INDEX_SYMBOL.exec(indexSymbol)?.[1] ?? null;
}

/** The binary symbol code of an index and a round length: `BTCUSDT`, 1 → `BTC-USDT-1M` (BIN-1). */
export function binarySymbolCode(indexSymbol: string, length: RoundLength): string | null {
  const base = baseOfIndex(indexSymbol);
  return base ? `${base}-USDT-${length}M` : null;
}

/** The public stream of a symbol's rounds: `BTC-USDT-1M` → `binary.round.BTCUSDT1M` (BIN-25). */
export function roundStreamName(code: string): string {
  return `binary.round.${code.replaceAll('-', '')}`;
}
