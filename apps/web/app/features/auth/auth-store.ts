import { defineStore } from 'pinia';
import type { PendingAppeal } from './auth-types';
import type { PendingRestore } from './auth-types';

/**
 * What a refused sign-in leaves for the next page. In memory only: the tokens
 * are single-use and short-lived, so they never go into the URL or storage.
 */
export const useAuthStore = defineStore('auth', {
  state: () => ({
    pendingAppeal: null as PendingAppeal | null,
    pendingRestore: null as PendingRestore | null,
  }),
});
