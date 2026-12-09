import { defineStore } from 'pinia';

const KEY = 'oxb.spotMarket.colorBlind';

function read(): boolean {
  try {
    return localStorage.getItem(KEY) === '1';
  } catch {
    // Storage can be blocked; the default palette applies.
    return false;
  }
}

/** Member display choices of the spot panels: the colour-blind up/down palette (mockup README). */
export const useSpotMarketStore = defineStore('spot-market', {
  state: () => ({ colorBlind: import.meta.client ? read() : false }),
  actions: {
    setColorBlind(value: boolean) {
      this.colorBlind = value;
      try {
        localStorage.setItem(KEY, value ? '1' : '0');
      } catch {
        // Storage can be blocked; the choice then lasts for the session only.
      }
    },
  },
});
