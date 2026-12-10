//! Error codes: the strings of `packages/core` `ErrorCode` (ENG-52, ENG-596, ENG-585) plus the
//! transport codes of the HTTP layer. `check:enums` (RB-1.17) compares them with
//! `packages/core`.

// ---- Transport: produced by the HTTP layer itself, not by a module (not in packages/core yet).
/// `INTERNAL`.
pub const INTERNAL: &str = "INTERNAL";
/// `VALIDATION_FAILED`.
pub const VALIDATION_FAILED: &str = "VALIDATION_FAILED";
/// `BAD_REQUEST`.
pub const BAD_REQUEST: &str = "BAD_REQUEST";
/// `UNAUTHENTICATED`.
pub const UNAUTHENTICATED: &str = "UNAUTHENTICATED";
/// `FORBIDDEN`.
pub const FORBIDDEN: &str = "FORBIDDEN";
/// `METHOD_NOT_ALLOWED`.
pub const METHOD_NOT_ALLOWED: &str = "METHOD_NOT_ALLOWED";
/// `NOT_ACCEPTABLE`.
pub const NOT_ACCEPTABLE: &str = "NOT_ACCEPTABLE";
/// `PAYLOAD_TOO_LARGE`.
pub const PAYLOAD_TOO_LARGE: &str = "PAYLOAD_TOO_LARGE";
/// `UNSUPPORTED_MEDIA_TYPE`.
pub const UNSUPPORTED_MEDIA_TYPE: &str = "UNSUPPORTED_MEDIA_TYPE";

// ---- Generic: any module may refuse with these.
/// `NOT_FOUND`.
pub const NOT_FOUND: &str = "NOT_FOUND";
/// `RATE_LIMITED`.
pub const RATE_LIMITED: &str = "RATE_LIMITED";
/// `TOO_MANY_ATTEMPTS`.
pub const TOO_MANY_ATTEMPTS: &str = "TOO_MANY_ATTEMPTS";
/// `TEMPORARILY_UNAVAILABLE`.
pub const TEMPORARILY_UNAVAILABLE: &str = "TEMPORARILY_UNAVAILABLE";
/// `OPERATION_IN_PROGRESS`.
pub const OPERATION_IN_PROGRESS: &str = "OPERATION_IN_PROGRESS";
/// `PERMISSION_REQUIRED`.
pub const PERMISSION_REQUIRED: &str = "PERMISSION_REQUIRED";
/// `RESOURCE_VERSION_CONFLICT`.
pub const RESOURCE_VERSION_CONFLICT: &str = "RESOURCE_VERSION_CONFLICT";
/// `ONBOARDING_REQUIRED`.
pub const ONBOARDING_REQUIRED: &str = "ONBOARDING_REQUIRED";
/// `TEXT_CONTACT_INFO`.
pub const TEXT_CONTACT_INFO: &str = "TEXT_CONTACT_INFO";
/// `NOTE_REQUIRED`.
pub const NOTE_REQUIRED: &str = "NOTE_REQUIRED";
/// `INVALID_TARGET`.
pub const INVALID_TARGET: &str = "INVALID_TARGET";

// ---- Accounts: member sign-in and the account itself.
/// `INVALID_EMAIL`.
pub const INVALID_EMAIL: &str = "INVALID_EMAIL";
/// `OTP_EXPIRED`.
pub const OTP_EXPIRED: &str = "OTP_EXPIRED";
/// `OTP_INVALID`.
pub const OTP_INVALID: &str = "OTP_INVALID";
/// `OTP_LOCKED`.
pub const OTP_LOCKED: &str = "OTP_LOCKED";
/// `OTP_COOLDOWN`.
pub const OTP_COOLDOWN: &str = "OTP_COOLDOWN";
/// `STEP_UP_REQUIRED` (SEC-9): the operation needs an email OTP step-up within the last 5 minutes.
pub const STEP_UP_REQUIRED: &str = "STEP_UP_REQUIRED";
/// `INVALID_ID_TOKEN`.
pub const INVALID_ID_TOKEN: &str = "INVALID_ID_TOKEN";
/// `IDENTITY_IN_USE`.
pub const IDENTITY_IN_USE: &str = "IDENTITY_IN_USE";
/// `CONSENT_REQUIRED`.
pub const CONSENT_REQUIRED: &str = "CONSENT_REQUIRED";
/// `CONSENT_OUTDATED`.
pub const CONSENT_OUTDATED: &str = "CONSENT_OUTDATED";
/// `SESSION_REVOKED`.
pub const SESSION_REVOKED: &str = "SESSION_REVOKED";
/// `ACCOUNT_SUSPENDED`.
pub const ACCOUNT_SUSPENDED: &str = "ACCOUNT_SUSPENDED";
/// `ACCOUNT_BANNED`.
pub const ACCOUNT_BANNED: &str = "ACCOUNT_BANNED";
/// `ACCOUNT_PENDING_DELETION`.
pub const ACCOUNT_PENDING_DELETION: &str = "ACCOUNT_PENDING_DELETION";
/// `INVALID_FIRST_NAME`.
pub const INVALID_FIRST_NAME: &str = "INVALID_FIRST_NAME";
/// `ONBOARDING_INCOMPLETE`.
pub const ONBOARDING_INCOMPLETE: &str = "ONBOARDING_INCOMPLETE";
/// `LAST_IDENTITY`.
pub const LAST_IDENTITY: &str = "LAST_IDENTITY";
/// `RESTORE_UNAVAILABLE`.
pub const RESTORE_UNAVAILABLE: &str = "RESTORE_UNAVAILABLE";
/// `EXPORT_RATE_LIMITED`.
pub const EXPORT_RATE_LIMITED: &str = "EXPORT_RATE_LIMITED";
/// `EXPORT_NOT_READY`.
pub const EXPORT_NOT_READY: &str = "EXPORT_NOT_READY";
/// `EXPORT_EXPIRED`.
pub const EXPORT_EXPIRED: &str = "EXPORT_EXPIRED";
/// `AUTH_METHOD_DISABLED` (ACC-197): the sign-in method is switched off on this deployment.
pub const AUTH_METHOD_DISABLED: &str = "AUTH_METHOD_DISABLED";
/// `PASSWORD_ALREADY_SET` (ACC-201): `setPassword` on a member who has one; change it instead.
pub const PASSWORD_ALREADY_SET: &str = "PASSWORD_ALREADY_SET";
/// `PASSWORD_NOT_SET` (ACC-202, SEC-9): the member has no password to check.
pub const PASSWORD_NOT_SET: &str = "PASSWORD_NOT_SET";
/// `INVALID_CREDENTIALS`.
pub const INVALID_CREDENTIALS: &str = "INVALID_CREDENTIALS";
/// `ADMIN_LOCKED`.
pub const ADMIN_LOCKED: &str = "ADMIN_LOCKED";
/// `INVALID_TOTP`.
pub const INVALID_TOTP: &str = "INVALID_TOTP";
/// `CHALLENGE_EXPIRED`.
pub const CHALLENGE_EXPIRED: &str = "CHALLENGE_EXPIRED";
/// `TOTP_ALREADY_ENROLLED`.
pub const TOTP_ALREADY_ENROLLED: &str = "TOTP_ALREADY_ENROLLED";
/// `TOTP_SETUP_REQUIRED`.
pub const TOTP_SETUP_REQUIRED: &str = "TOTP_SETUP_REQUIRED";
/// `WEAK_PASSWORD`.
pub const WEAK_PASSWORD: &str = "WEAK_PASSWORD";
/// `EMAIL_IN_USE`.
pub const EMAIL_IN_USE: &str = "EMAIL_IN_USE";
/// `SELF_CHANGE`.
pub const SELF_CHANGE: &str = "SELF_CHANGE";
/// `LAST_ADMIN`.
pub const LAST_ADMIN: &str = "LAST_ADMIN";
/// `INVALID_ROLE`.
pub const INVALID_ROLE: &str = "INVALID_ROLE";
/// `PASSWORD_CHANGE_REQUIRED`.
pub const PASSWORD_CHANGE_REQUIRED: &str = "PASSWORD_CHANGE_REQUIRED";
/// `INVALID_RANGE`.
pub const INVALID_RANGE: &str = "INVALID_RANGE";
/// `UPGRADE_REQUIRED`.
pub const UPGRADE_REQUIRED: &str = "UPGRADE_REQUIRED";
/// `MAINTENANCE`.
pub const MAINTENANCE: &str = "MAINTENANCE";
/// `INVALID_VERSION`.
pub const INVALID_VERSION: &str = "INVALID_VERSION";
/// `VERSION_EXISTS`.
pub const VERSION_EXISTS: &str = "VERSION_EXISTS";
/// `FILE_INVALID`.
pub const FILE_INVALID: &str = "FILE_INVALID";
/// `FILE_MISMATCH`.
pub const FILE_MISMATCH: &str = "FILE_MISMATCH";
/// `FILE_UNAVAILABLE`.
pub const FILE_UNAVAILABLE: &str = "FILE_UNAVAILABLE";
/// `FILE_ATTACHED`.
pub const FILE_ATTACHED: &str = "FILE_ATTACHED";
/// `INVALID_PUSH_TOKEN`.
pub const INVALID_PUSH_TOKEN: &str = "INVALID_PUSH_TOKEN";
/// `CAMPAIGN_NOT_FOUND`.
pub const CAMPAIGN_NOT_FOUND: &str = "CAMPAIGN_NOT_FOUND";
/// `CAMPAIGN_NOT_EDITABLE`.
pub const CAMPAIGN_NOT_EDITABLE: &str = "CAMPAIGN_NOT_EDITABLE";
/// `INVALID_SCHEDULE`.
pub const INVALID_SCHEDULE: &str = "INVALID_SCHEDULE";
/// `INVALID_UNSUBSCRIBE_TOKEN`.
pub const INVALID_UNSUBSCRIBE_TOKEN: &str = "INVALID_UNSUBSCRIBE_TOKEN";
/// `NO_TEST_RECIPIENT`.
pub const NO_TEST_RECIPIENT: &str = "NO_TEST_RECIPIENT";
/// `EMAIL_REQUIRED`.
pub const EMAIL_REQUIRED: &str = "EMAIL_REQUIRED";
/// `ALREADY_CLOSED`.
pub const ALREADY_CLOSED: &str = "ALREADY_CLOSED";
/// `INVALID_CURSOR`.
pub const INVALID_CURSOR: &str = "INVALID_CURSOR";
/// `NO_RECIPIENT`.
pub const NO_RECIPIENT: &str = "NO_RECIPIENT";
/// `INVALID_ATTACHMENT`.
pub const INVALID_ATTACHMENT: &str = "INVALID_ATTACHMENT";

// ---- Ledger (LED-3, LED-6).
/// `LEDGER_UNBALANCED`.
pub const LEDGER_UNBALANCED: &str = "LEDGER_UNBALANCED";
/// `INSUFFICIENT_FUNDS`.
pub const INSUFFICIENT_FUNDS: &str = "INSUFFICIENT_FUNDS";
/// `IDEMPOTENCY_CONFLICT` (LED-20).
pub const IDEMPOTENCY_CONFLICT: &str = "IDEMPOTENCY_CONFLICT";

// ---- Binary options (BIN-10, BIN-15).
/// `ROUND_NOT_OPEN`.
pub const ROUND_NOT_OPEN: &str = "ROUND_NOT_OPEN";
/// `STAKE_OUT_OF_LIMITS`.
pub const STAKE_OUT_OF_LIMITS: &str = "STAKE_OUT_OF_LIMITS";
/// `BINARY_EXPOSURE_LIMIT`.
pub const BINARY_EXPOSURE_LIMIT: &str = "BINARY_EXPOSURE_LIMIT";
/// `FOUR_EYES_REQUIRED` (XAD-31): the requester of an adjustment cannot approve it.
pub const FOUR_EYES_REQUIRED: &str = "FOUR_EYES_REQUIRED";
/// `ADJUSTMENT_DECIDED` (XAD-31): the adjustment is no longer pending.
pub const ADJUSTMENT_DECIDED: &str = "ADJUSTMENT_DECIDED";

// ---- Wallet withdrawals and step-up (WAL-3, WAL-20..29, XAD-30, SEC-9).
/// `REASON_REQUIRED` (XAD-30): a rejection carries a reason.
pub const REASON_REQUIRED: &str = "REASON_REQUIRED";
/// `INVALID_ADDRESS` (WAL-20).
pub const INVALID_ADDRESS: &str = "INVALID_ADDRESS";
/// `INVALID_AMOUNT` (WAL-20).
pub const INVALID_AMOUNT: &str = "INVALID_AMOUNT";
/// `AMOUNT_PRECISION` (WAL-3).
pub const AMOUNT_PRECISION: &str = "AMOUNT_PRECISION";
/// `WITHDRAW_DISABLED` (WAL-4, WAL-26).
pub const WITHDRAW_DISABLED: &str = "WITHDRAW_DISABLED";
/// `AMOUNT_OUT_OF_RANGE` (WAL-20).
pub const AMOUNT_OUT_OF_RANGE: &str = "AMOUNT_OUT_OF_RANGE";
/// `WITHDRAW_LIMIT_EXCEEDED` (WAL-28).
pub const WITHDRAW_LIMIT_EXCEEDED: &str = "WITHDRAW_LIMIT_EXCEEDED";
/// `ADDRESS_NOT_WHITELISTED` (WAL-29).
pub const ADDRESS_NOT_WHITELISTED: &str = "ADDRESS_NOT_WHITELISTED";
/// `WITHDRAWAL_NOT_PENDING` (WAL-21).
pub const WITHDRAWAL_NOT_PENDING: &str = "WITHDRAWAL_NOT_PENDING";
/// `SECOND_APPROVER_REQUIRED` (XAD-30).
pub const SECOND_APPROVER_REQUIRED: &str = "SECOND_APPROVER_REQUIRED";
/// `ADDRESS_EXISTS` (WAL-29).
pub const ADDRESS_EXISTS: &str = "ADDRESS_EXISTS";
/// `WHITELIST_FULL` (WAL-29).
pub const WHITELIST_FULL: &str = "WHITELIST_FULL";

// ---- Wallet deposits (WAL-10).
/// `DEPOSIT_DISABLED` (WAL-4, WAL-10).
pub const DEPOSIT_DISABLED: &str = "DEPOSIT_DISABLED";
/// `DEPOSIT_UNAVAILABLE` (WAL-10).
pub const DEPOSIT_UNAVAILABLE: &str = "DEPOSIT_UNAVAILABLE";

// ---- Demo faucet (FCT-1..22).
/// `FAUCET_DISABLED` (FCT-1).
pub const FAUCET_DISABLED: &str = "FAUCET_DISABLED";
/// `FAUCET_PAUSED` (FCT-4).
pub const FAUCET_PAUSED: &str = "FAUCET_PAUSED";
/// `FAUCET_ASSET_UNAVAILABLE` (FCT-3, FCT-10).
pub const FAUCET_ASSET_UNAVAILABLE: &str = "FAUCET_ASSET_UNAVAILABLE";
/// `FAUCET_LIMIT_EXCEEDED` (FCT-10, FCT-20).
pub const FAUCET_LIMIT_EXCEEDED: &str = "FAUCET_LIMIT_EXCEEDED";
/// `WITHDRAWALS_DISABLED_DEMO` (FCT-12).
pub const WITHDRAWALS_DISABLED_DEMO: &str = "WITHDRAWALS_DISABLED_DEMO";
// ---- Spot (SPT-3, SPT-8, SPT-9, SPT-26).
/// `INVALID_TICK`: a limit price off the tick size.
pub const INVALID_TICK: &str = "INVALID_TICK";
/// `INVALID_LOT`: a size off the step size.
pub const INVALID_LOT: &str = "INVALID_LOT";
/// `MIN_NOTIONAL`: below the minimum notional.
pub const MIN_NOTIONAL: &str = "MIN_NOTIONAL";
/// `PRICE_BAND`: outside the price band.
pub const PRICE_BAND: &str = "PRICE_BAND";
/// `ORDER_NOT_OPEN`: a cancel of an order that is not open.
pub const ORDER_NOT_OPEN: &str = "ORDER_NOT_OPEN";
/// `MARKET_HALTED`: a new order on a halted market.
pub const MARKET_HALTED: &str = "MARKET_HALTED";
/// `MARKET_EXISTS`: a market with that symbol is already there (XAD-21).
pub const MARKET_EXISTS: &str = "MARKET_EXISTS";
/// `UNKNOWN_SYMBOL`: no such market.
pub const UNKNOWN_SYMBOL: &str = "UNKNOWN_SYMBOL";
/// `ENGINE_BUSY`: the shard lags ENGINE_MAX_INFLIGHT commands.
pub const ENGINE_BUSY: &str = "ENGINE_BUSY";
/// `ENGINE_UNAVAILABLE`: the event log refused the command.
pub const ENGINE_UNAVAILABLE: &str = "ENGINE_UNAVAILABLE";

// ---- Futures (FUT-5, FUT-9, RSK-10, RSK-11, RSK-22, RSK-51).
/// `INSUFFICIENT_MARGIN`: free collateral or removable margin does not cover the request.
pub const INSUFFICIENT_MARGIN: &str = "INSUFFICIENT_MARGIN";
/// `LEVERAGE_TOO_HIGH`: above the max leverage of the notional's bracket.
pub const LEVERAGE_TOO_HIGH: &str = "LEVERAGE_TOO_HIGH";
/// `REDUCE_ONLY_REJECTED`: a reduce-only order that would not reduce the position.
pub const REDUCE_ONLY_REJECTED: &str = "REDUCE_ONLY_REJECTED";
/// `NO_POSITION`: a margin change on a flat position.
pub const NO_POSITION: &str = "NO_POSITION";
/// `MARKET_REDUCE_ONLY`: an order that opens on a market paused to reduce-only (RSK-22).
pub const MARKET_REDUCE_ONLY: &str = "MARKET_REDUCE_ONLY";
/// `NO_MARK_PRICE`: no mark or last price to value the position yet.
pub const NO_MARK_PRICE: &str = "NO_MARK_PRICE";
/// `WOULD_IMMEDIATELY_TRIGGER`: a conditional order whose condition already holds (FUT-9).
pub const WOULD_IMMEDIATELY_TRIGGER: &str = "WOULD_IMMEDIATELY_TRIGGER";
/// `MARGIN_TYPE_LOCKED`: a margin type change with an open position or open order on the symbol
/// (RSK-51).
pub const MARGIN_TYPE_LOCKED: &str = "MARGIN_TYPE_LOCKED";
/// `MARGIN_TYPE_CROSS`: an isolated-only margin change on a cross position (RSK-10, RSK-51).
pub const MARGIN_TYPE_CROSS: &str = "MARGIN_TYPE_CROSS";

// ---- API keys and signed requests (XAP-6, XAP-7).
/// `API_KEY_LIMIT`: the member already has the most live keys.
pub const API_KEY_LIMIT: &str = "API_KEY_LIMIT";
/// `API_KEY_INVALID`: an unknown or revoked API key.
pub const API_KEY_INVALID: &str = "API_KEY_INVALID";
/// `IP_NOT_ALLOWED`: the caller's IP is not on the key's allow-list.
pub const IP_NOT_ALLOWED: &str = "IP_NOT_ALLOWED";
/// `TIMESTAMP_OUT_OF_WINDOW`: the signed timestamp is outside `recvWindow`.
pub const TIMESTAMP_OUT_OF_WINDOW: &str = "TIMESTAMP_OUT_OF_WINDOW";
/// `SIGNATURE_INVALID`: the HMAC does not match.
pub const SIGNATURE_INVALID: &str = "SIGNATURE_INVALID";
/// `SIGNATURE_REPLAY`: a signature already used.
pub const SIGNATURE_REPLAY: &str = "SIGNATURE_REPLAY";
/// `SCOPE_REQUIRED`: the key lacks the scope of the operation.
pub const SCOPE_REQUIRED: &str = "SCOPE_REQUIRED";

// ---- Copy trading (CPY-1, CPY-3).
/// `LEAD_NOT_ELIGIBLE`: the member does not meet the lead trader requirements (CPY-1).
pub const LEAD_NOT_ELIGIBLE: &str = "LEAD_NOT_ELIGIBLE";
/// `LEAD_APPLICATION_PENDING`: the member already has an application waiting for staff.
pub const LEAD_APPLICATION_PENDING: &str = "LEAD_APPLICATION_PENDING";
/// `LEAD_ALREADY`: the member already is a lead trader.
pub const LEAD_ALREADY: &str = "LEAD_ALREADY";
/// `LEAD_NICKNAME_TAKEN`: another lead trader or applicant uses this nickname.
pub const LEAD_NICKNAME_TAKEN: &str = "LEAD_NICKNAME_TAKEN";

// ---- Copy wallets (CPY-10..CPY-14).
/// `COPY_OWN_PORTFOLIO`: a lead trader cannot copy their own portfolio.
pub const COPY_OWN_PORTFOLIO: &str = "COPY_OWN_PORTFOLIO";
/// `COPY_PORTFOLIO_SUSPENDED`: the lead trader is suspended, nobody can follow.
pub const COPY_PORTFOLIO_SUSPENDED: &str = "COPY_PORTFOLIO_SUSPENDED";
/// `COPY_INVITE_REQUIRED`: the portfolio is private and the invite code is missing or wrong.
pub const COPY_INVITE_REQUIRED: &str = "COPY_INVITE_REQUIRED";
/// `COPY_ALREADY_FOLLOWING`: the member already has a copy wallet on the portfolio.
pub const COPY_ALREADY_FOLLOWING: &str = "COPY_ALREADY_FOLLOWING";
/// `COPY_FOLLOW_LIMIT`: the member already follows the most portfolios.
pub const COPY_FOLLOW_LIMIT: &str = "COPY_FOLLOW_LIMIT";
/// `COPY_PORTFOLIO_FULL`: the portfolio has all the copiers its `maxCopiers` allows.
pub const COPY_PORTFOLIO_FULL: &str = "COPY_PORTFOLIO_FULL";
/// `COPY_AMOUNT_TOO_LOW`: the amount is below the portfolio's minimum copy amount.
pub const COPY_AMOUNT_TOO_LOW: &str = "COPY_AMOUNT_TOO_LOW";
/// `COPY_NOT_ACTIVE`: the copy wallet no longer copies, so its controls do not change.
pub const COPY_NOT_ACTIVE: &str = "COPY_NOT_ACTIVE";

// ---- Lead portfolio desk (CPY-70..CPY-75).
/// `COPY_WITHDRAW_LIMIT`: the transfer out of a lead portfolio takes more than its free collateral
/// less unrealized losses, or leaves less than the copiers' floor (CPY-71).
pub const COPY_WITHDRAW_LIMIT: &str = "COPY_WITHDRAW_LIMIT";
/// `LEAD_APPLICATION_DECIDED`: staff already approved or rejected the application (CPY-50).
pub const LEAD_APPLICATION_DECIDED: &str = "LEAD_APPLICATION_DECIDED";
