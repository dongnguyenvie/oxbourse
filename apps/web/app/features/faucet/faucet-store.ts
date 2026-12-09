import { defineStore } from 'pinia';
import { faucetStatus } from '~/core/api/__generated__/member/faucet/faucet';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import type { FaucetStatusOutputBody } from '~/core/api/__generated__/member/models';

/**
 * FCT-5: the public faucet flags, read once per page load and shared by the demo banner, the
 * wallet screen and the top-up dialog. A failed read leaves the faucet off: the web never shows
 * demo UI it could not confirm.
 */
export const useFaucetStore = defineStore('faucet', {
  state: () => ({
    status: null as FaucetStatusOutputBody | null,
    loaded: false,
    failure: null as ApiFailure | null,
  }),
  getters: {
    enabled: (s) => s.status?.enabled === true,
    paused: (s) => s.status?.paused === true,
    assets: (s) => s.status?.assets ?? [],
  },
  actions: {
    async refresh() {
      try {
        this.status = await faucetStatus();
        this.failure = null;
      } catch (e) {
        this.status = null;
        this.failure = errorFailure(e);
      } finally {
        this.loaded = true;
      }
    },
  },
});
