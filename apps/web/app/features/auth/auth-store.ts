import { defineStore } from 'pinia';
import type { PendingRestore } from './auth-types';

/**
 * What a refused sign-in leaves for the next page. In memory only: the tokens
 * are single-use and short-lived, so they never go into the URL or storage.
 */
export const useAuthStore = defineStore('auth', {
  state: () => ({
    pendingRestore: null as PendingRestore | null,
  }),
});
