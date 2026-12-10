import { toDisplay } from '@repo/core';

/** Fraction digits as written, `0.010` is 3: core's `decimalsOf` is private and drops trailing zeros, which a display scale keeps. */
export function decimalsOf(size: string): number {
  const dot = size.indexOf('.');
  return dot < 0 ? 0 : size.length - dot - 1;
}

/** `count` x `size` as an exact decimal string with the size's fraction digits (EXC-12, core `toDisplay`). */
export function scaleCount(count: string | bigint, size: string): string {
  return toDisplay(BigInt(count) * BigInt(size.replace('.', '')), decimalsOf(size));
}
