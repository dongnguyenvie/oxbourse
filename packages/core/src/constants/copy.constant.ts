/** CPY-15: the highest leverage a copier may set; 0 follows the lead's. */
export const COPY_MAX_LEVERAGE = 125;

/** CPY-15: the highest take-profit of a copy wallet, in basis points. */
export const COPY_MAX_TAKE_PROFIT_BPS = 100_000;

/** CPY-15: the highest stop-loss and max loss stop of a copy wallet, in basis points. */
export const COPY_MAX_LOSS_BPS = 10_000;

/** CPY-5: the shortest lead trader nickname, in characters after trimming. */
export const LEAD_NICKNAME_MIN = 3;

/** CPY-5: the longest lead trader nickname. */
export const LEAD_NICKNAME_MAX = 32;

/** CPY-5: the longest lead trader bio. */
export const LEAD_BIO_MAX = 500;

/** CPY-6: the account age a lead trader application needs, in days. */
export const LEAD_MIN_ACCOUNT_AGE_DAYS = 30;

/** CPY-6: the closed futures trades a lead trader application needs. */
export const LEAD_MIN_CLOSED_TRADES = 10;

/** CPY-6: the USDT the futures wallet of an applicant holds at least. */
export const LEAD_MIN_BALANCE = 100;
