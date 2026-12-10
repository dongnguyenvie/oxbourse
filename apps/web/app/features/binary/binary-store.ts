import { defineStore } from 'pinia';
import type { BinaryBook } from './binary-types';

/** XUI-26, PAP-3: the active book of the binary screen; `use-binary-account` picks it on opening (XUI-13). */
export const useBinaryStore = defineStore('binary', {
  state: () => ({
    book: 'paper' as BinaryBook,
  }),
});
