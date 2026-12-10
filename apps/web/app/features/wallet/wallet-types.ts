import { ListBalancesWalletType } from '~/core/api/__generated__/member/models';

/** XUI-6: the wallet types a member holds funds in, in display order. */
export const WALLET_TYPES = [
  ListBalancesWalletType.funding,
  ListBalancesWalletType.spot,
  ListBalancesWalletType.futures,
  ListBalancesWalletType.binary,
] as const;
export type WalletType = (typeof WALLET_TYPES)[number];

/** One asset the member can hold (WAL-2); `scale` is the ledger decimals (WAL-3). */
export interface WalletAsset {
  id: string;
  code: string;
  name: string;
  scale: number;
  /** Chain ids that take deposits (WAL-10). */
  depositChains: number[];
  /** Chain ids that take withdrawals (WAL-20). */
  withdrawChains: number[];
}

/** One balance line, amounts already formatted at the display decimals (XUI-7, XUI-30, EXC-12). */
export interface WalletBalanceRow {
  assetId: string;
  code: string;
  scale: number;
  walletType: WalletType;
  /** Spendable, in minor units (bigint-safe string). */
  availableMinor: string;
  /** In open orders, in minor units (bigint-safe string). */
  lockedMinor: string;
  available: string;
  locked: string;
  /** True when the available amount is zero. */
  empty: boolean;
}
