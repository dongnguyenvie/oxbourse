import { MEMBER_PASSWORD_MAX_LENGTH, MEMBER_PASSWORD_MIN_LENGTH } from '@repo/core';

/**
 * ACC-198: whether a new password fits the bounds the API checks (8 to 128 characters,
 * counted as code points like the API). The API stays the judge; this only spares a round trip.
 */
export function passwordFits(password: string): boolean {
  const length = [...password].length;
  return length >= MEMBER_PASSWORD_MIN_LENGTH && length <= MEMBER_PASSWORD_MAX_LENGTH;
}

/** Same bounds as the API (ACC-1); the API stays the judge of RFC 5322. */
export const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

/** The address as the API stores it: trimmed and lower-cased (ACC-1). */
export function normalizeEmail(raw: string): string {
  return raw.trim().toLowerCase();
}
