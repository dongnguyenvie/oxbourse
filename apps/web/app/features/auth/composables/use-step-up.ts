import { ErrorCode } from '@repo/core';
import {
  requestStepUpOtp,
  verifyStepUpOtp,
  verifyStepUpPassword,
} from '~/core/api/__generated__/member/auth/auth';
import { RequestStepUpOtpRequestLocale } from '~/core/api/__generated__/member/models';
import { errorFailure, type ActionResult, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';
import { useI18n } from '#imports';

/** One step-up dialog for the whole app: open while a guarded call waits for the code. */
const open = ref(false);
let settle: ((passed: boolean) => void) | null = null;

/** Opens the dialog and waits until the member verifies a code (`true`) or closes it (`false`). */
function askForCode(): Promise<boolean> {
  settle?.(false);
  open.value = true;
  return new Promise((resolve) => {
    settle = resolve;
  });
}

/** Ends the wait: the code passed, or the member gave up. */
function finish(passed: boolean) {
  open.value = false;
  const done = settle;
  settle = null;
  done?.(passed);
}

/**
 * SEC-9: money-moving and security operations (API key creation, email change, identity
 * unlink) answer `STEP_UP_REQUIRED` until this session verifies an email code, or, with codes off
 * (ACC-197), re-enters its password (ACC-202). `withStepUp` runs the call, and on that answer asks
 * for the proof in `AuthStepUpDialog` and runs it once more.
 */
export function useStepUp() {
  const { locale } = useI18n();
  const pending = ref(false);

  async function withStepUp<T>(exec: () => Promise<T>): Promise<T> {
    try {
      return await exec();
    } catch (e) {
      if (errorFailure(e).code !== ErrorCode.STEP_UP_REQUIRED) throw e;
      if (!(await askForCode())) throw e;
      return exec();
    }
  }

  /** Mails a step-up code to the member's own address; hands back the challenge. */
  async function requestCode(): Promise<ActionResult<{ challengeId: string; resendAvailableAt: string }>> {
    pending.value = true;
    try {
      const { challenge } = await requestStepUpOtp({
        locale: locale.value === 'vi' ? RequestStepUpOtpRequestLocale.vi : RequestStepUpOtpRequestLocale.en,
      });
      return { data: challenge, failure: null };
    } catch (e) {
      return { data: null, failure: errorFailure(e) };
    } finally {
      pending.value = false;
    }
  }

  /** Verifies the code; on success the waiting call runs again. */
  async function verifyCode(challengeId: string, code: string): Promise<ApiFailure | null> {
    pending.value = true;
    try {
      await verifyStepUpOtp({ challengeId, code });
      finish(true);
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      pending.value = false;
    }
  }

  /** Re-enters the password (codes off); on success the waiting call runs again. */
  async function verifyPassword(password: string): Promise<ApiFailure | null> {
    pending.value = true;
    try {
      await verifyStepUpPassword({ password });
      finish(true);
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      pending.value = false;
    }
  }

  return { open, pending, withStepUp, requestCode, verifyCode, verifyPassword, cancel: () => finish(false) };
}
