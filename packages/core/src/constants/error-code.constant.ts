/**
 * The one registry of API error codes (engineering spec "API errors"). A domain refusal carries
 * one of these as `extensions.originalError.code`, with `message === code`; clients branch on it
 * and translate it, never on the message. Each key equals its value. Generic codes are declared
 * once and reused by every module; a new domain-specific code is named `<MODULE>_<REASON>`.
 * Existing wire values are kept as they are, since clients already map them.
 */
export const ErrorCode = {
  // Transport: produced by the HTTP layer itself (ENG-51, ENG-52).
  INTERNAL: 'INTERNAL',
  INVALID_REQUEST: 'INVALID_REQUEST',
  VALIDATION_FAILED: 'VALIDATION_FAILED',
  BAD_REQUEST: 'BAD_REQUEST',
  UNAUTHENTICATED: 'UNAUTHENTICATED',
  FORBIDDEN: 'FORBIDDEN',
  METHOD_NOT_ALLOWED: 'METHOD_NOT_ALLOWED',
  NOT_ACCEPTABLE: 'NOT_ACCEPTABLE',
  PAYLOAD_TOO_LARGE: 'PAYLOAD_TOO_LARGE',
  UNSUPPORTED_MEDIA_TYPE: 'UNSUPPORTED_MEDIA_TYPE',

  // Generic: any module may refuse with these.
  NOT_FOUND: 'NOT_FOUND',
  RATE_LIMITED: 'RATE_LIMITED',
  TOO_MANY_ATTEMPTS: 'TOO_MANY_ATTEMPTS',
  TEMPORARILY_UNAVAILABLE: 'TEMPORARILY_UNAVAILABLE',
  OPERATION_IN_PROGRESS: 'OPERATION_IN_PROGRESS',
  PERMISSION_REQUIRED: 'PERMISSION_REQUIRED',
  RESOURCE_VERSION_CONFLICT: 'RESOURCE_VERSION_CONFLICT',
  ONBOARDING_REQUIRED: 'ONBOARDING_REQUIRED',
  TEXT_CONTACT_INFO: 'TEXT_CONTACT_INFO',
  NOTE_REQUIRED: 'NOTE_REQUIRED',
  INVALID_TARGET: 'INVALID_TARGET',

  // Accounts: member sign-in and the account itself.
  INVALID_EMAIL: 'INVALID_EMAIL',
  OTP_EXPIRED: 'OTP_EXPIRED',
  OTP_INVALID: 'OTP_INVALID',
  OTP_LOCKED: 'OTP_LOCKED',
  OTP_COOLDOWN: 'OTP_COOLDOWN',
  INVALID_ID_TOKEN: 'INVALID_ID_TOKEN',
  IDENTITY_IN_USE: 'IDENTITY_IN_USE',
  CONSENT_REQUIRED: 'CONSENT_REQUIRED',
  CONSENT_OUTDATED: 'CONSENT_OUTDATED',
  SESSION_REVOKED: 'SESSION_REVOKED',
  ACCOUNT_SUSPENDED: 'ACCOUNT_SUSPENDED',
  ACCOUNT_BANNED: 'ACCOUNT_BANNED',
  ACCOUNT_PENDING_DELETION: 'ACCOUNT_PENDING_DELETION',
  INVALID_FIRST_NAME: 'INVALID_FIRST_NAME',
  ONBOARDING_INCOMPLETE: 'ONBOARDING_INCOMPLETE',
  LAST_IDENTITY: 'LAST_IDENTITY',
  RESTORE_UNAVAILABLE: 'RESTORE_UNAVAILABLE',
  EXPORT_RATE_LIMITED: 'EXPORT_RATE_LIMITED',
  EXPORT_NOT_READY: 'EXPORT_NOT_READY',
  EXPORT_EXPIRED: 'EXPORT_EXPIRED',

  // Admin console accounts.
  INVALID_CREDENTIALS: 'INVALID_CREDENTIALS',
  ADMIN_LOCKED: 'ADMIN_LOCKED',
  INVALID_TOTP: 'INVALID_TOTP',
  CHALLENGE_EXPIRED: 'CHALLENGE_EXPIRED',
  TOTP_ALREADY_ENROLLED: 'TOTP_ALREADY_ENROLLED',
  TOTP_SETUP_REQUIRED: 'TOTP_SETUP_REQUIRED',
  WEAK_PASSWORD: 'WEAK_PASSWORD',
  EMAIL_IN_USE: 'EMAIL_IN_USE',
  SELF_CHANGE: 'SELF_CHANGE',
  LAST_ADMIN: 'LAST_ADMIN',
  INVALID_ROLE: 'INVALID_ROLE',
  PASSWORD_CHANGE_REQUIRED: 'PASSWORD_CHANGE_REQUIRED',
  INVALID_RANGE: 'INVALID_RANGE',

  // App config and legal documents.
  UPGRADE_REQUIRED: 'UPGRADE_REQUIRED',
  MAINTENANCE: 'MAINTENANCE',
  INVALID_VERSION: 'INVALID_VERSION',
  VERSION_EXISTS: 'VERSION_EXISTS',

  // Uploads.
  FILE_INVALID: 'FILE_INVALID',
  FILE_MISMATCH: 'FILE_MISMATCH',
  FILE_UNAVAILABLE: 'FILE_UNAVAILABLE',
  FILE_ATTACHED: 'FILE_ATTACHED',

  // Notifications and marketing.
  INVALID_PUSH_TOKEN: 'INVALID_PUSH_TOKEN',
  CAMPAIGN_NOT_FOUND: 'CAMPAIGN_NOT_FOUND',
  CAMPAIGN_NOT_EDITABLE: 'CAMPAIGN_NOT_EDITABLE',
  INVALID_SCHEDULE: 'INVALID_SCHEDULE',
  INVALID_UNSUBSCRIBE_TOKEN: 'INVALID_UNSUBSCRIBE_TOKEN',
  NO_TEST_RECIPIENT: 'NO_TEST_RECIPIENT',

  // Support requests.
  EMAIL_REQUIRED: 'EMAIL_REQUIRED',
  ALREADY_CLOSED: 'ALREADY_CLOSED',
  INVALID_CURSOR: 'INVALID_CURSOR',
  NO_RECIPIENT: 'NO_RECIPIENT',
  INVALID_ATTACHMENT: 'INVALID_ATTACHMENT',

  // Ledger (LED-3, LED-6).
  LEDGER_UNBALANCED: 'LEDGER_UNBALANCED',
  INSUFFICIENT_FUNDS: 'INSUFFICIENT_FUNDS',
  IDEMPOTENCY_CONFLICT: 'IDEMPOTENCY_CONFLICT',
  /** A ledger adjustment is approved by a staff member other than its requester (XAD-31). */
  FOUR_EYES_REQUIRED: 'FOUR_EYES_REQUIRED',
  /** The ledger adjustment was already approved or rejected (XAD-31). */
  ADJUSTMENT_DECIDED: 'ADJUSTMENT_DECIDED',

  // Spot (SPT-3, SPT-8, SPT-9, SPT-26).
  INVALID_TICK: 'INVALID_TICK',
  INVALID_LOT: 'INVALID_LOT',
  MIN_NOTIONAL: 'MIN_NOTIONAL',
  PRICE_BAND: 'PRICE_BAND',
  ORDER_NOT_OPEN: 'ORDER_NOT_OPEN',
  MARKET_HALTED: 'MARKET_HALTED',
  UNKNOWN_SYMBOL: 'UNKNOWN_SYMBOL',
  ENGINE_BUSY: 'ENGINE_BUSY',
  ENGINE_UNAVAILABLE: 'ENGINE_UNAVAILABLE',

  // API keys and signed requests (XAP-6, XAP-7).
  API_KEY_LIMIT: 'API_KEY_LIMIT',
  API_KEY_INVALID: 'API_KEY_INVALID',
  IP_NOT_ALLOWED: 'IP_NOT_ALLOWED',
  TIMESTAMP_OUT_OF_WINDOW: 'TIMESTAMP_OUT_OF_WINDOW',
  SIGNATURE_INVALID: 'SIGNATURE_INVALID',
  SIGNATURE_REPLAY: 'SIGNATURE_REPLAY',
  SCOPE_REQUIRED: 'SCOPE_REQUIRED',
} as const;

export type ErrorCode = (typeof ErrorCode)[keyof typeof ErrorCode];

/** The subset of `ErrorCode` one module may throw, as a `{ CODE: 'CODE' }` object. */
function errorCodes<C extends ErrorCode>(...codes: C[]): { readonly [K in C]: K } {
  const group = {} as Record<C, C>;
  for (const code of codes) group[code] = code;
  return Object.freeze(group) as { readonly [K in C]: K };
}

const E = ErrorCode;

export const AuthErrorCode = errorCodes(
  E.INVALID_EMAIL,
  E.OTP_EXPIRED,
  E.OTP_INVALID,
  E.OTP_LOCKED,
  E.OTP_COOLDOWN,
  E.RATE_LIMITED,
  E.INVALID_ID_TOKEN,
  E.IDENTITY_IN_USE,
  E.CONSENT_REQUIRED,
  E.CONSENT_OUTDATED,
  E.SESSION_REVOKED,
  E.ACCOUNT_SUSPENDED,
  E.ACCOUNT_BANNED,
  E.ACCOUNT_PENDING_DELETION,
);
export type AuthErrorCode = (typeof AuthErrorCode)[keyof typeof AuthErrorCode];

export const UserErrorCode = errorCodes(
  E.INVALID_FIRST_NAME,
  E.ONBOARDING_INCOMPLETE,
  E.IDENTITY_IN_USE,
  E.LAST_IDENTITY,
  E.ACCOUNT_BANNED,
  E.INVALID_EMAIL,
  E.OTP_EXPIRED,
  E.RESTORE_UNAVAILABLE,
  E.NOT_FOUND,
  E.EXPORT_RATE_LIMITED,
  E.EXPORT_NOT_READY,
  E.EXPORT_EXPIRED,
  E.ONBOARDING_REQUIRED,
  E.RATE_LIMITED,
);
export type UserErrorCode = (typeof UserErrorCode)[keyof typeof UserErrorCode];

export const AdminErrorCode = errorCodes(
  E.INVALID_CREDENTIALS,
  E.ADMIN_LOCKED,
  E.INVALID_TOTP,
  E.CHALLENGE_EXPIRED,
  E.TOTP_ALREADY_ENROLLED,
  E.TOTP_SETUP_REQUIRED,
  E.WEAK_PASSWORD,
  E.SESSION_REVOKED,
  E.EMAIL_IN_USE,
  E.NOT_FOUND,
  E.SELF_CHANGE,
  E.LAST_ADMIN,
  E.INVALID_ROLE,
  E.PASSWORD_CHANGE_REQUIRED,
  E.INVALID_RANGE,
  E.PERMISSION_REQUIRED,
  E.RESOURCE_VERSION_CONFLICT,
);
export type AdminErrorCode = (typeof AdminErrorCode)[keyof typeof AdminErrorCode];

export const AppConfigErrorCode = errorCodes(
  E.UPGRADE_REQUIRED,
  E.MAINTENANCE,
  E.INVALID_VERSION,
  E.VERSION_EXISTS,
);
export type AppConfigErrorCode = (typeof AppConfigErrorCode)[keyof typeof AppConfigErrorCode];

export const FileErrorCode = errorCodes(
  E.FILE_INVALID,
  E.FILE_MISMATCH,
  E.FILE_UNAVAILABLE,
  E.FILE_ATTACHED,
  E.NOT_FOUND,
);
export type FileErrorCode = (typeof FileErrorCode)[keyof typeof FileErrorCode];

export const NotificationErrorCode = errorCodes(E.INVALID_PUSH_TOKEN);
export type NotificationErrorCode = (typeof NotificationErrorCode)[keyof typeof NotificationErrorCode];

export const MarketingErrorCode = errorCodes(
  E.CAMPAIGN_NOT_FOUND,
  E.CAMPAIGN_NOT_EDITABLE,
  E.INVALID_SCHEDULE,
  E.INVALID_UNSUBSCRIBE_TOKEN,
  E.NO_TEST_RECIPIENT,
);
export type MarketingErrorCode = (typeof MarketingErrorCode)[keyof typeof MarketingErrorCode];

export const SupportErrorCode = errorCodes(
  E.EMAIL_REQUIRED,
  E.NOT_FOUND,
  E.ALREADY_CLOSED,
  E.INVALID_CURSOR,
  E.NOTE_REQUIRED,
  E.NO_RECIPIENT,
  E.INVALID_ATTACHMENT,
  E.RATE_LIMITED,
);
export type SupportErrorCode = (typeof SupportErrorCode)[keyof typeof SupportErrorCode];

/** The codes of the staff ledger operations (XAD-31). */
export const AdminLedgerErrorCode = errorCodes(
  E.NOT_FOUND,
  E.INVALID_CURSOR,
  E.PERMISSION_REQUIRED,
  E.INSUFFICIENT_FUNDS,
  E.FOUR_EYES_REQUIRED,
  E.ADJUSTMENT_DECIDED,
);
export type AdminLedgerErrorCode = (typeof AdminLedgerErrorCode)[keyof typeof AdminLedgerErrorCode];

export const ApiKeyErrorCode = errorCodes(
  E.API_KEY_LIMIT,
  E.API_KEY_INVALID,
  E.IP_NOT_ALLOWED,
  E.TIMESTAMP_OUT_OF_WINDOW,
  E.SIGNATURE_INVALID,
  E.SIGNATURE_REPLAY,
  E.SCOPE_REQUIRED,
  E.RATE_LIMITED,
  E.NOT_FOUND,
);
export type ApiKeyErrorCode = (typeof ApiKeyErrorCode)[keyof typeof ApiKeyErrorCode];
