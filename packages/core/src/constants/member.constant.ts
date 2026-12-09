import { Locale } from '../enums/member.enum';

export const DEFAULT_LOCALE = Locale.EN;

/** ACC-181: name length after trimming, and the characters it may contain. */
export const FIRST_NAME_MAX = 30;
/** Unicode letters (Vietnamese diacritics included), combining marks, spaces, `-` and `'`. */
export const FIRST_NAME_PATTERN = /^[\p{L}\p{M}][\p{L}\p{M} '-]*$/u;

/** ACC-131: optional reason a member gives when deleting the account. */
export const DELETE_ACCOUNT_REASON_MAX = 500;
