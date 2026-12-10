/** WAL-20, WAL-29: an address is `0x` and 40 hex digits; the API checks the checksum. */
const ADDRESS = /^0x[0-9a-fA-F]{40}$/;

export function isWalletAddress(text: string): boolean {
  return ADDRESS.test(text.trim());
}

/** WAL-29: a whitelisted address takes withdrawals only from `usableAt` on. */
export function isUsableAddress(usableAt: string, now: number): boolean {
  return new Date(usableAt).getTime() <= now;
}

/**
 * XUI-8: reloads can overlap (a `balances` frame during a slow read). `start()` returns a check
 * that stays true only while no later reload has started, so an older answer is dropped.
 */
export function createLatest() {
  let current = 0;
  return {
    start(): () => boolean {
      const mine = ++current;
      return () => mine === current;
    },
  };
}
