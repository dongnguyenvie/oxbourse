/** safety.md "Reasons": max length of the optional report note. */
export const REPORT_DETAILS_MAX = 500;

/** MOD-82: ban appeal message length, after trimming. */
export const APPEAL_MESSAGE = { min: 20, max: 2000 } as const;
