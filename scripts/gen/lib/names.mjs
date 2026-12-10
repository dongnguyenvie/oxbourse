/** Name casing and validation shared by every generator (ENG-510). */

export const KEBAB = /^[a-z][a-z0-9]*(-[a-z0-9]+)*$/;
export const CAMEL = /^[a-z][a-zA-Z0-9]*$/;
export const PASCAL = /^[A-Z][a-zA-Z0-9]*$/;

/** `foo-bar`, `fooBar`, `FooBar`, `FOO_BAR` → `['foo', 'bar']`. */
export function words(name) {
  return name
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/([A-Z])([A-Z][a-z])/g, '$1 $2')
    .split(/[\s_\-/]+/)
    .filter(Boolean)
    .map((w) => w.toLowerCase());
}

export const kebab = (name) => words(name).join('-');
export const snake = (name) => words(name).join('_');
export const upperSnake = (name) => snake(name).toUpperCase();
export const capitalize = (s) => s.charAt(0).toUpperCase() + s.slice(1);
export const pascal = (name) => words(name).map(capitalize).join('');
export const camel = (name) => {
  const p = pascal(name);
  return p.charAt(0).toLowerCase() + p.slice(1);
};
/** "badge-awards" → "Badge awards": a readable English default for titles and comments. */
export const sentence = (name) => capitalize(words(name).join(' '));

/**
 * The member name of an enum value, which keeps the value itself as its wire string (ENG-512):
 * UPPER_SNAKE (`winRate` → `WIN_RATE`, `support.read` → `SUPPORT_READ`); a count with a unit letter
 * puts the unit first (`7d` → `D7`); any other leading digit gets a `V` (`2fa` → `V2FA`).
 */
export function enumMember(value) {
  const counted = value.match(/^(\d+)([a-zA-Z])$/);
  if (counted) return `${counted[2].toUpperCase()}${counted[1]}`;
  const name = upperSnake(value.replace(/[^A-Za-z0-9]+/g, '_'));
  return /^\d/.test(name) ? `V${name}` : name;
}

/** English singular of the last word, good enough for module → model names (`matches` → `match`). */
export function singular(name) {
  const parts = words(name);
  const last = parts.pop() ?? '';
  let one = last;
  if (/ies$/.test(last)) one = last.replace(/ies$/, 'y');
  else if (/(ches|shes|sses|xes|zes)$/.test(last)) one = last.replace(/es$/, '');
  else if (/[^s]s$/.test(last)) one = last.replace(/s$/, '');
  return [...parts, one].join('-');
}

/** English plural of the last word (`ban-entry` → `ban-entries`), for table names (ENG-122). */
export function plural(name) {
  const parts = words(name);
  const last = parts.pop() ?? '';
  let many = `${last}s`;
  if (/[^aeiou]y$/.test(last)) many = last.replace(/y$/, 'ies');
  else if (/(s|x|z|ch|sh)$/.test(last)) many = `${last}es`;
  return [...parts, many].join('-');
}

export function assertName(kind, value, re, example) {
  if (!value || !re.test(value)) {
    const shape = re === KEBAB ? 'kebab-case' : re === CAMEL ? 'camelCase' : 'PascalCase';
    throw new GenError(`${kind} must be ${shape} (e.g. ${example}), got "${value ?? ''}"`);
  }
  return value;
}

/** A usage error: printed without a stack trace. */
export class GenError extends Error {}
