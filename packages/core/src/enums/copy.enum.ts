/**
 * Copy trading vocabularies. The Rust API mirrors them in enums.rs.
 */

/** CPY-42: the period of the leaderboard and of a lead trader's stats. */
export enum LeaderboardPeriod {
  D7 = '7d',
  D30 = '30d',
  D90 = '90d',
  ALL = 'all',
}

/** CPY-42: what the leaderboard ranks by. */
export enum LeaderboardSort {
  ROI = 'roi',
  PNL = 'pnl',
  MDD = 'mdd',
  WIN_RATE = 'winRate',
  AUM = 'aum',
  COPIERS = 'copiers',
}

/** CPY-11: how mirrored orders are sized. */
export enum CopyMode {
  FIXED_AMOUNT = 'fixed_amount',
  FIXED_RATIO = 'fixed_ratio',
}
