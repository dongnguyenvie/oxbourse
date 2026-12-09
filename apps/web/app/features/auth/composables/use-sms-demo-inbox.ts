import { smsSandboxAddress, smsSandboxSearchUrl } from '@repo/core';
import { useRuntimeConfig } from '#imports';

/**
 * ACC-160: on a demo deployment (NUXT_PUBLIC_DEMO_INBOX_URL set, API on `SMS_PROVIDER=email`, ACC-155)
 * the SMS code is mailed to `<E.164 digits>@<NUXT_PUBLIC_DEMO_SMS_EMAIL_DOMAIN>`; this gives that
 * mailbox and the inbox search for it. `null` without an inbox, so a real deployment shows nothing.
 * Components read this config only from here (ENG-261).
 */
export function useSmsDemoInbox(): ((e164: string) => { address: string; url: string }) | null {
  const config = useRuntimeConfig().public;
  const inboxUrl = String(config.demoInboxUrl || '');
  const domain = String(config.demoSmsEmailDomain || '');
  if (!inboxUrl) return null;
  return (e164) => {
    const address = smsSandboxAddress(e164, domain);
    return { address, url: smsSandboxSearchUrl(inboxUrl, address) };
  };
}
