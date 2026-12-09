const FILTERED = '[Filtered]';

/** Keys whose values never leave the device (ENG-4); compared lower-cased. */
const SENSITIVE_KEYS = new Set([
  'authorization',
  'cookie',
  'set-cookie',
  'token',
  'accesstoken',
  'refreshtoken',
  'idtoken',
  'identitytoken',
  'code',
  'otp',
  'password',
  'receipt',
  'text',
  'body',
  'variables',
  'email',
  'name',
]);

/** Deep copy with sensitive keys replaced; request bodies are dropped whole. */
export function scrub<T>(value: T, depth = 0): T {
  if (depth > 8 || value === null || typeof value !== 'object') return value;
  if (Array.isArray(value)) return value.map((item) => scrub(item, depth + 1)) as T;
  const out: Record<string, unknown> = {};
  for (const [key, item] of Object.entries(value as Record<string, unknown>)) {
    out[key] = SENSITIVE_KEYS.has(key.toLowerCase()) ? FILTERED : scrub(item, depth + 1);
  }
  return out as T;
}
