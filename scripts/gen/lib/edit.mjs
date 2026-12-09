/**
 * Idempotent text edits for registries, barrels and config (ENG-511). Each helper returns
 * the text unchanged when the entry is already there, so running a generator twice adds nothing.
 * They work on the repo's own Prettier-formatted code; `Plan.commit()` reformats what they touch.
 */
import { GenError } from './names.mjs';

/** Index of the bracket closing the one at `open`, skipping strings, template literals and comments. */
export function matching(text, open) {
  const pairs = { '{': '}', '[': ']', '(': ')' };
  const stack = [];
  for (let i = open; i < text.length; i++) {
    const c = text[i];
    if (c === '/' && text[i + 1] === '/')
      i = text.indexOf('\n', i) === -1 ? text.length : text.indexOf('\n', i);
    else if (c === '/' && text[i + 1] === '*') i = text.indexOf('*/', i + 2) + 1;
    else if (c === "'" || c === '"' || c === '`') {
      for (i++; i < text.length && text[i] !== c; i++) if (text[i] === '\\') i++;
    } else if (pairs[c]) stack.push(pairs[c]);
    else if (c === '}' || c === ']' || c === ')') {
      if (stack.pop() !== c) throw new GenError(`unbalanced "${c}" at offset ${i}`);
      if (!stack.length) return i;
    }
  }
  throw new GenError('unclosed bracket');
}

/**
 * Inserts `line` before the closing bracket of the block that starts at the first match of
 * `openRe` (which must end on the opening `{` / `[`). `present(blockText)` skips the insert.
 */
export function insertInBlock(text, openRe, line, present) {
  const m = text.match(openRe);
  if (!m) throw new GenError(`block ${openRe} not found`);
  const open = m.index + m[0].length - 1;
  const close = matching(text, open);
  const block = text.slice(open, close + 1);
  if (present?.(block)) return text;
  const lineStart = text.lastIndexOf('\n', close) + 1;
  const closingIndent = text.slice(lineStart, close).match(/^\s*$/) ? text.slice(lineStart, close) : null;
  if (closingIndent === null) {
    // `{ a, b }` on one line.
    const inner = text
      .slice(open + 1, close)
      .trim()
      .replace(/,$/, '');
    return `${text.slice(0, open + 1)} ${inner ? `${inner}, ` : ''}${line.trim().replace(/,$/, '')} ${text.slice(close)}`;
  }
  const before = text.slice(0, lineStart).replace(/([^,{[\s])(\s*)$/, '$1,$2');
  return `${before}${closingIndent}  ${line.trim()}\n${text.slice(lineStart)}`;
}

/** Appends `line` (plus a newline) unless the file already holds it verbatim. */
export function appendLine(text, line) {
  if (text.split('\n').some((l) => l.trim() === line.trim())) return text;
  return `${text.replace(/\s*$/, '')}${text.trim() ? '\n' : ''}${line}\n`;
}

/** Sets `a.b.c` in a parsed JSON object; returns 'exists', an error string, or null when set. */
export function setNested(obj, key, value) {
  const parts = key.split('.');
  let node = obj;
  for (const p of parts.slice(0, -1)) {
    if (node[p] === undefined) node[p] = {};
    if (typeof node[p] !== 'object') return `"${p}" in ${key} is already a string`;
    node = node[p];
  }
  const last = parts.at(-1);
  if (node[last] !== undefined) return 'exists';
  node[last] = value;
  return null;
}

/** Adds keys to a canonical 2-space JSON locale file; warns instead of reformatting a hand-edited one. */
export function addJsonKeys(plan, rel, entries) {
  if (!plan.exists(rel))
    return plan.warn(`${rel} not found: add ${Object.keys(entries).join(', ')} yourself`);
  plan.edit(rel, (text) => {
    const json = JSON.parse(text);
    if (JSON.stringify(json, null, 2) + '\n' !== text) {
      plan.warn(`${rel} is not canonical 2-space JSON, left alone: add ${JSON.stringify(entries)}`);
      return text;
    }
    for (const [key, value] of Object.entries(entries)) {
      const problem = setNested(json, key, value);
      if (problem === 'exists') plan.warn(`${rel} already has "${key}", kept`);
      else if (problem) plan.warn(`${rel}: ${problem}; add "${key}" yourself`);
    }
    return JSON.stringify(json, null, 2) + '\n';
  });
}

/** VI placeholder next to an EN default, so the parity gates pass and a translator can find it. */
export const viPlaceholder = (en) => `${en} (cần dịch)`;
