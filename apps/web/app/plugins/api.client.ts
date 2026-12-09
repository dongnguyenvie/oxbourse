import { VueQueryPlugin, QueryClient } from '@tanstack/vue-query';
import { watch } from 'vue';
import { ROUTES } from '~/core/navigation/routes';
import { useApiConfig } from '~/core/api/composables/use-api-config';
import { restartRealtime, startRealtime, stopRealtime } from '~/core/api/realtime';
import { restoreSession, setSessionExpiredHandler } from '~/core/session/session';
import { useSessionStore } from '~/core/session/session-store';
import { defineNuxtPlugin, useRouter } from '#imports';

/**
 * Client-only: installs Vue Query for the generated hooks, restores the member session from the
 * refresh cookie and keeps the realtime socket in step with it.
 *
 * Not parallel, and the restore is awaited, so route middleware never runs while the session is
 * still `loading`.
 */
export default defineNuxtPlugin({
  name: 'api',
  parallel: false,
  async setup(nuxtApp) {
    const queryClient = new QueryClient({
      defaultOptions: { queries: { retry: false, refetchOnWindowFocus: false } },
    });
    nuxtApp.vueApp.use(VueQueryPlugin, { queryClient });

    const { wsUrl } = useApiConfig();
    const router = useRouter();
    setSessionExpiredHandler(() => {
      const redirect = router.currentRoute.value.fullPath;
      void router.push({ path: ROUTES.auth.signIn, query: { redirect } });
    });

    const session = useSessionStore();
    watch(
      () => [session.status, session.accessToken] as const,
      ([status], [previousStatus]) => {
        if (status !== 'signedIn') {
          queryClient.clear();
          return stopRealtime();
        }
        if (previousStatus !== 'signedIn') return startRealtime(wsUrl);
        restartRealtime();
      },
    );

    await restoreSession();
  },
});
