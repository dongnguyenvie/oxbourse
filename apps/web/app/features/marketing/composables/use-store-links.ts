import { useRuntimeConfig } from '#imports';

export type StoreKey = 'appStore' | 'playStore';

/**
 * The App Store and Google Play listings (NUXT_PUBLIC_APP_STORE_URL /
 * NUXT_PUBLIC_PLAY_STORE_URL). `url` is `''` until a listing exists.
 * Components read store config only from here (ENG-261).
 */
export function useStoreLinks(): { key: StoreKey; url: string }[] {
  const config = useRuntimeConfig().public;
  return [
    { key: 'appStore', url: String(config.appStoreUrl || '') },
    { key: 'playStore', url: String(config.playStoreUrl || '') },
  ];
}
