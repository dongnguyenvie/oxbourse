/**
 * Contact-info checker for member-written text (phones, links, emails and social handles). Clients
 * use it to warn while typing; the API runs the same function and is
 * authoritative.
 */

/** Which rule matched; returned to the client with `TEXT_CONTACT_INFO`. */
export enum TextRule {
  PHONE = 'PHONE',
  LINK = 'LINK',
  EMAIL = 'EMAIL',
  SOCIAL_HANDLE = 'SOCIAL_HANDLE',
}

/** Bare-domain TLDs that count as a link. */
const LINK_TLDS = ['com', 'net', 'org', 'io', 'me', 'co', 'vn', 'app', 'link', 'ly', 'gg', 'xyz'];

/** Platform words that, followed by a handle, count as a social handle. */
const SOCIAL_WORDS = [
  'instagram',
  'insta',
  'ig',
  'snapchat',
  'snap',
  'sc',
  'tiktok',
  'telegram',
  'tele',
  'zalo',
  'facebook',
  'fb',
  'whatsapp',
  'wa',
  'line',
  'kakao',
  'wechat',
];

/**
 * Platform words unambiguous enough that `<word> <handle>` counts even without a
 * `:` / `@` / `-`, when the handle looks like one (contains a digit, `.` or `_`).
 * Excludes everyday words such as `line`, `snap`, `tele`, `sc`, `wa`.
 */
const STRICT_SOCIAL_WORDS = [
  'instagram',
  'insta',
  'ig',
  'snapchat',
  'tiktok',
  'telegram',
  'zalo',
  'facebook',
  'fb',
  'whatsapp',
  'kakao',
  'wechat',
];

const EMAIL = /[a-z0-9._%+-]+@[a-z0-9-]+(\.[a-z0-9-]+)*\.[a-z]{2,}/;
const LINK = /https?:\/\/|www\./;
const BARE_DOMAIN = new RegExp(String.raw`[a-z0-9-]+\.(${LINK_TLDS.join('|')})(?![a-z0-9])`);
/** Phone: a run of ≥ 8 digits once spaces, `.`, `-`, `(`, `)`, `+` and `/` are removed. */
const PHONE_SEPARATORS = /[\s.\-()+/]/g;
const PHONE = /\d{8,}/;
/** Handle: `@john_99`, `follow @john_99`. Emails are matched first, so `a@b.co` stays EMAIL. */
const AT_HANDLE = /@[a-z0-9._]{3,}/;
/**
 * A spaced `@` (`me @ john_99`) only counts when the word looks like a
 * handle (contains `.` or `_`, or a letter later followed by a digit), so prose
 * such as `dinner @ 7pm` or `coffee @ noon` stays clean.
 */
const SPACED_AT_HANDLE = /(^|\s)@ (?=[a-z0-9._]*([._]|[a-z][a-z0-9._]*\d))[a-z0-9._]{3,}/;
const SOCIAL_WORD_HANDLE = new RegExp(
  String.raw`(^|[^a-z0-9])(${SOCIAL_WORDS.join('|')}) ?[:@-] ?[a-z0-9._]+`,
);
const STRICT_SOCIAL_WORD_HANDLE = new RegExp(
  String.raw`(^|[^a-z0-9])(${STRICT_SOCIAL_WORDS.join('|')}) (?=[a-z0-9._]*[0-9._])[a-z0-9._]{3,}`,
);

/**
 * Lowercase, NFKC (full-width digits and letters become ASCII), strip
 * diacritics (đ → d), spell-outs like `(dot)` / `[at]` become `.` / `@`, and
 * spaces around `.` are removed so `gmail . com` reads as `gmail.com`. Spaces
 * around `@` are kept: `findContactInfo` glues them only for the email check, so
 * `follow @john_99` is not read as the non-email `follow@john_99`.
 */
function normalizeForTextRules(text: string): string {
  return text
    .normalize('NFKC')
    .toLowerCase()
    .normalize('NFD')
    .replace(/\p{M}+/gu, '')
    .replace(/đ/g, 'd')
    .replace(/[([{]\s*dot\s*[)\]}]|\s+dot\s+/g, '.')
    .replace(/[([{]\s*at\s*[)\]}]/g, '@')
    .replace(/\s*\.\s*/g, '.')
    .replace(/\s+/g, ' ')
    .trim();
}

/** The first contact-info rule `text` breaks, or `null` when it is clean. */
export function findContactInfo(text: string | null | undefined): TextRule | null {
  if (!text) return null;
  const s = normalizeForTextRules(text);
  if (!s) return null;

  // Emails before links: an email also contains a domain. `john @ gmail.com` is an email.
  if (EMAIL.test(s.replace(/\s*@\s*/g, '@'))) return TextRule.EMAIL;
  if (LINK.test(s) || BARE_DOMAIN.test(s)) return TextRule.LINK;
  if (PHONE.test(s.replace(PHONE_SEPARATORS, ''))) return TextRule.PHONE;
  if (
    AT_HANDLE.test(s) ||
    SPACED_AT_HANDLE.test(s) ||
    SOCIAL_WORD_HANDLE.test(s) ||
    STRICT_SOCIAL_WORD_HANDLE.test(s)
  ) {
    return TextRule.SOCIAL_HANDLE;
  }
  return null;
}
