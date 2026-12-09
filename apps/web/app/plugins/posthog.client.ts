import { identifyMember, initAnalytics, resetMember, trackPageView } from '~/core/analytics/analytics';
import { useSessionStore } from '~/core/session/session-store';
import { watch } from 'vue';
import { defineNuxtPlugin, useRouter, useRuntimeConfig } from '#imports';

/**
 * Client-only PostHog (ENG-9, ENG-10): autocapture off, page views on route
 * change, identify after sign-in and reset on sign-out. Runs after the api
 * plugin so the restored session is already in the store.
 */
export default defineNuxtPlugin({
  name: 'posthog',
  dependsOn: ['api'],
  setup(nuxtApp) {
    const config = useRuntimeConfig().public;
    const i18n = nuxtApp.$i18n as { locale: { value: string } };
    initAnalytics({
      key: config.posthogKey,
      host: config.posthogHost,
      release: config.sentryRelease,
      locale: () => i18n.locale.value,
    });

    const session = useSessionStore();
    let identified: string | null = null;
    watch(
      () => (session.status === 'signedIn' ? session.userId : null),
      (userId) => {
        if (userId) {
          identified = userId;
          identifyMember(userId);
        } else if (identified) {
          // Only a real sign-out: a signed-out cold start keeps the anonymous id.
          identified = null;
          resetMember();
        }
      },
      { immediate: true },
    );

    const router = useRouter();
    router.afterEach((to, from) => {
      if (to.fullPath !== from.fullPath || from.matched.length === 0) trackPageView(to.path);
    });
  },
});
