import { ignoreError } from '@/core/observability';

/**
 * A call whose outcome nobody waits for (typing indicator, "seen" mark). A failure is dropped
 * on purpose (ENG-101), so `reason` says why that is harmless.
 */
export function fireAndForget(operation: PromiseLike<unknown>, reason: string) {
  const ignore = ignoreError(reason);
  void Promise.resolve(operation).then(undefined, ignore);
}
