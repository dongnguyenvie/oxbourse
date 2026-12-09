/** `major.minor.patch`, the only shape `adminUpdateAppConfig` accepts (APP-24). */
export const SEMVER_PATTERN = /^\d+\.\d+\.\d+$/;

/** Negative when `a < b`, 0 when equal, positive when `a > b`. Both must match SEMVER_PATTERN. */
export function compareVersions(a: string, b: string): number {
  const left = a.split('.').map(Number);
  const right = b.split('.').map(Number);
  for (let i = 0; i < 3; i++) {
    const diff = (left[i] ?? 0) - (right[i] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

/** A new minimum that blocks builds the old one let through (ADM-30): set from nothing, or higher. */
export function raisesMinimum(before: string | null | undefined, after: string | null): boolean {
  if (!after) return false;
  if (!before) return true;
  return compareVersions(after, before) > 0;
}
