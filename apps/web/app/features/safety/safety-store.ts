import { defineStore } from 'pinia';
import type { SafetyDialog } from './safety-types';

/** State behind `useSafety` (WEB-67..70, SAF-3). */
export const useSafetyStore = defineStore('safety', {
  state: () => ({
    dialog: null as SafetyDialog | null,
    /** Members blocked in this tab. */
    blocked: [] as string[],
  }),
});
