import { ErrorCode } from '@repo/core';
import { ROUTES } from '~/core/navigation/routes';
import { AnalyticsEvent, track } from '~/core/analytics/analytics';
import { errorFailure, fetchFailure, type ApiFailure } from '~/core/api/api-errors';
import { useSessionStore } from '~/core/session/session-store';
import type { SignInMethod } from '~/core/session/session-types';
import { nextMemberRoute, safeRedirect } from '../auth-redirect';
import { useCurrentConsent } from './use-current-consent';
import { usePendingRestore } from './use-pending-restore';
import { useSession } from '~/core/session/composables/use-session';
import { ref } from 'vue';
import { navigateTo, useRoute } from '#imports';

/** The `method` property of `SIGN_IN_STARTED`. */
const ANALYTICS_METHOD: Record<Exclude<SignInMethod, 'restore'>, 'email' | 'google' | 'password'> = {
  emailOtp: 'email',
  google: 'google',
  password: 'password',
  passwordSignUp: 'password',
};

/**
 * One sign-in, whatever the method: sends the current consent (WEB-24: the
 * small print on the sign-in screen is the acceptance; the API ignores it for
 * an existing account), then routes on to consent, onboarding or the
 * requested page. `run` resolves the failure, `null` once signed in (ENG-302).
 */
export function useMemberSignIn() {
  const { signIn } = useSession();
  const consent = useCurrentConsent();
  const route = useRoute();
  const pendingRestore = usePendingRestore();
  const pending = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function run(
    method: Exclude<SignInMethod, 'restore'>,
    input: Record<string, unknown>,
  ): Promise<ApiFailure | null> {
    pending.value = true;
    failure.value = null;
    track(AnalyticsEvent.SIGN_IN_STARTED, { method: ANALYTICS_METHOD[method] });
    try {
      const current = await consent.get().catch((error: unknown) => {
        throw errorFailure(error);
      });
      await signIn(method, { ...input, consent: current });
    } catch (error) {
      const failed = fetchFailure(error);
      failure.value = failed;
      // ACC-62 / WEB-30: a deleted account within its 30 days can be restored.
      if (failed.code === ErrorCode.ACCOUNT_PENDING_DELETION) {
        const { restoreToken, purgeAt } = failed.extras;
        pendingRestore.value = {
          restoreToken: typeof restoreToken === 'string' ? restoreToken : null,
          purgeAt: typeof purgeAt === 'string' ? purgeAt : null,
          redirect: safeRedirect(route.query.redirect),
        };
        await navigateTo(ROUTES.auth.restore);
      }
      return failed;
    } finally {
      pending.value = false;
    }
    const store = useSessionStore();
    await navigateTo(
      nextMemberRoute(
        { memberStatus: store.memberStatus ?? '', needsConsent: store.needsConsent },
        safeRedirect(route.query.redirect),
      ),
      { replace: true },
    );
    return null;
  }

  return { run, pending, failure };
}
