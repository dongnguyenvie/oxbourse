/**
 * ACC-155: the `SMS_PROVIDER=email` demo sandbox mails each SMS to `<E.164 digits>@<domain>`.
 * The API builds the address with these helpers and the clients build the demo-inbox link
 * (ACC-160) with them, so both always agree.
 */

/** Default sandbox mailbox domain: `.test` is reserved (RFC 2606) and never resolves. */
export const SMS_SANDBOX_DEFAULT_EMAIL_DOMAIN = 'phone.test';

/** The mailbox an SMS to `e164` lands in: `+84912345678` → `84912345678@phone.test`. */
export function smsSandboxAddress(e164: string, domain: string = SMS_SANDBOX_DEFAULT_EMAIL_DOMAIN): string {
  return `${e164.replace(/\D/g, '')}@${domain || SMS_SANDBOX_DEFAULT_EMAIL_DOMAIN}`;
}

/** The Mailpit search for that mailbox: `<inbox>/search?q=to:<address>`. */
export function smsSandboxSearchUrl(inboxUrl: string, address: string): string {
  return `${inboxUrl.replace(/\/+$/, '')}/search?q=${encodeURIComponent(`to:${address}`)}`;
}
