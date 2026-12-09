import { useRuntimeConfig } from '#imports';

/**
 * Demo deployments (NUXT_PUBLIC_DEMO_INBOX_URL / NUXT_PUBLIC_DEMO_CONTACT_NAME / NUXT_PUBLIC_DEMO_CONTACT_EMAIL):
 * the catch-all inbox where sign-in codes land, and who to contact. `null` when none is set, so a real
 * deployment shows no notice. Components read this config only from here (ENG-261).
 */
export function useDemoNotice(): { inboxUrl: string; name: string; email: string } | null {
  const config = useRuntimeConfig().public;
  const inboxUrl = String(config.demoInboxUrl || '');
  const name = String(config.demoContactName || '');
  const email = String(config.demoContactEmail || '');
  return inboxUrl || name || email ? { inboxUrl, name, email } : null;
}
