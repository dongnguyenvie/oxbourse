import type { ApiFailure } from '../api-errors';
import { useI18n } from '#imports';
import { useFormat } from '~/shared/composables/use-format';

/**
 * ENG-96 / ENG-97: the translated text for a failure. Tries `<ns>.errors.<CODE>`,
 * then the shared `errors.<CODE>`, then `errors.unknown`. Every extra is passed
 * through as a param; `retryAfterSeconds` reads as `seconds`, and `until` /
 * `purgeAt` are formatted as dates in the current locale.
 */
export function useErrorMessage(ns?: string) {
  const { t, te } = useI18n();
  const fmt = useFormat();

  function keyFor(code: string): string {
    if (ns && te(`${ns}.errors.${code}`)) return `${ns}.errors.${code}`;
    return te(`errors.${code}`) ? `errors.${code}` : 'errors.unknown';
  }

  function formatDate(value: unknown): string {
    if (typeof value !== 'string') return '';
    return fmt.dateTime(value);
  }

  /** Takes the whole failure, never its code alone (ENG-301); `null` in, `null` out. */
  function message(failure: ApiFailure, params?: Record<string, unknown>): string;
  function message(failure: ApiFailure | null | undefined, params?: Record<string, unknown>): string | null;
  function message(
    failure: ApiFailure | null | undefined,
    params: Record<string, unknown> = {},
  ): string | null {
    if (!failure) return null;
    const { extras } = failure;
    const primitives = Object.fromEntries(
      Object.entries(extras).filter(([, value]) => typeof value !== 'object' || value === null),
    );
    return t(keyFor(failure.code), {
      ...primitives,
      attemptsLeft: extras.attemptsLeft ?? 0,
      seconds: extras.retryAfterSeconds ?? 60,
      until: formatDate(extras.until),
      purgeAt: formatDate(extras.purgeAt),
      ...params,
    });
  }

  return message;
}
