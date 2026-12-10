import { defineStore } from 'pinia';
import type { BinaryBook } from './binary-types';

/** XUI-26, PAP-3: the active book of the binary screen, `paper` until the member picks real money. */
export const useBinaryStore = defineStore('binary', {
  state: () => ({
    book: 'paper' as BinaryBook,
  }),
});
