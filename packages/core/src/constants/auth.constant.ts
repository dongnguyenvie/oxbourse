/** Sign-in numbers shared by api and web (accounts.md). */

/** ACC-3/4/6/7: email one-time code rules. */
export const OTP = {
  codeLength: 6,
  ttlMinutes: 10,
  maxAttempts: 5,
  resendCooldownSeconds: 60,
  /** Codes sent per email address per rolling 24 h. */
  perEmailPerDay: 10,
  /** Codes requested per IP per rolling hour. */
  perIpPerHour: 30,
} as const;

/** RFC 5321 cap on an email address, checked by the API on every email input. */
export const EMAIL_MAX_LENGTH = 254;

/** ACC-81: minimum length of a staff password. */
export const ADMIN_PASSWORD_MIN_LENGTH = 12;

/** ACC-198: bounds of a member password, in characters (the API counts Unicode scalar values). */
export const MEMBER_PASSWORD_MIN_LENGTH = 8;
export const MEMBER_PASSWORD_MAX_LENGTH = 128;
