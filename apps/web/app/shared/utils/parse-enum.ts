/**
 * ENG-242: a route query or select value as a member of `allowed` (a codegen enum
 * or a list of its members), or null when it is missing or unknown, so a hand-edited
 * `?status=` never reaches the API unchecked.
 */
export function parseEnum<T extends string>(
  value: unknown,
  allowed: Readonly<Record<string, T>> | readonly T[],
): T | null {
  const members: readonly string[] = Array.isArray(allowed) ? allowed : Object.values(allowed);
  return typeof value === 'string' && members.includes(value) ? (value as T) : null;
}
