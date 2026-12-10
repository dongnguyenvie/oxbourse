import type { BinaryBook } from './binary-types';

/**
 * XUI-13: the book the binary screen opens on. The member's remembered choice wins; without one,
 * the real book when it holds money to stake (`binary` or `funding` wallet), else paper.
 */
export function openingBook(stored: string | null, realStakeableMinor: bigint): BinaryBook {
  if (stored === 'real' || stored === 'paper') return stored;
  return realStakeableMinor > 0n ? 'real' : 'paper';
}
