import { AppealStatus } from '@repo/core';
import { useRouter } from 'expo-router';
import { routes } from '@/core/navigation/routes';
import type { AuthError } from '../errors';

/**
 * ACC-62: a deleted account within its 30 days opens the restore screen instead of an error.
 * MOD-89: a banned or suspended one opens the banned screen with the appeal form.
 * True when the error was handled by opening one of them.
 */
export function useOpenRestore() {
  const router = useRouter();
  return (error: AuthError) => {
    if (error.code === 'ACCOUNT_BANNED' || error.code === 'ACCOUNT_SUSPENDED') {
      router.push(
        routes.banned({
          code: error.code,
          until: error.until ?? '',
          reasonCategory: error.reasonCategory ?? '',
          appealStatus: error.appealStatus ?? AppealStatus.UNAVAILABLE,
          appealToken: error.appealToken ?? '',
        }),
      );
      return true;
    }
    if (error.code !== 'ACCOUNT_PENDING_DELETION') return false;
    router.push(routes.restore({ purgeAt: error.purgeAt ?? '', restoreToken: error.restoreToken ?? '' }));
    return true;
  };
}
