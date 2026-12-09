/**
 * Reads one operation of the API contract, `apps/rust-api/openapi.yaml` (`pnpm --filter rust-api openapi`),
 * for the client generators (`web:composable`, `mobile:hook` with `--operation`). The document is
 * huma's YAML (one key per line, two-space indents), so a line scan is enough: no YAML dependency.
 */
import { GenError } from './names.mjs';

export const OPENAPI = 'apps/rust-api/openapi.yaml';
const METHODS = new Set(['get', 'post', 'put', 'patch', 'delete']);

const indentOf = (line) => line.length - line.trimStart().length;
const unquote = (value) => value.trim().replace(/^"(.*)"$/, '$1');

/** Every operation: `{ id, method, path, tag, pathParams, queryParams, body, websocket }`. */
export function readOperations(text) {
  const lines = text.split('\n');
  const start = lines.findIndex((line) => line === 'paths:');
  if (start < 0) return [];
  const ops = [];
  let path = null;
  let op = null;
  /** Inside `parameters:` (the current item) and `tags:`. */
  let param = null;
  let section = null;
  for (let i = start + 1; i < lines.length; i++) {
    const line = lines[i];
    if (!line.trim()) continue;
    let indent = indentOf(line);
    if (indent === 0) break;
    const text = line.trim();
    // The Rust contract (serde YAML) writes list items at the indent of their key; fold them to the
    // indented style: items at 8, the fields of a parameter at 10.
    if (indent === 6 && text.startsWith('- ')) indent = 8;
    else if (indent === 8 && section === 'parameters' && param && !text.startsWith('- ')) indent = 10;
    if (indent === 2) {
      path = unquote(text.replace(/:$/, ''));
      op = null;
      continue;
    }
    if (indent === 4) {
      const method = text.replace(/:$/, '');
      op = METHODS.has(method)
        ? { id: '', method, path, tag: '', pathParams: [], queryParams: [], body: false }
        : null;
      if (op) ops.push(op);
      section = null;
      continue;
    }
    if (!op) continue;
    if (indent === 6) {
      section = text.replace(/:.*$/, '');
      if (section === 'operationId') op.id = unquote(text.slice('operationId:'.length));
      if (section === 'requestBody') op.body = true;
      param = null;
      continue;
    }
    if (section === 'tags' && indent === 8 && text.startsWith('- ') && !op.tag)
      op.tag = unquote(text.slice(2));
    if (section === 'parameters' && indent === 8 && text.startsWith('- ')) {
      param = {};
      const [key, ...rest] = text.slice(2).split(':');
      param[key] = unquote(rest.join(':'));
    } else if (section === 'parameters' && indent === 10 && param && /^\w+:/.test(text)) {
      const [key, ...rest] = text.split(':');
      param[key] = unquote(rest.join(':'));
    }
    if (param?.name && param.in && !param.done) {
      param.done = true;
      (param.in === 'path' ? op.pathParams : param.in === 'query' ? op.queryParams : []).push(param.name);
    }
  }
  return ops;
}

/**
 * The operation `operationId` of the contract, with `kind` (`query` for GET, `mutation` otherwise)
 * and `paged` (a GET with `first` and `after`). Fails with a hint when the contract or the operation
 * is missing.
 */
export function readOperation(plan, operationId) {
  if (!operationId || !/^[a-z][A-Za-z0-9]*$/.test(operationId))
    throw new GenError(`--operation is a camelCase operationId (createSample), got "${operationId ?? ''}"`);
  if (!plan.exists(OPENAPI))
    throw new GenError(`${OPENAPI} not found: run pnpm --filter rust-api openapi (or pnpm generate)`);
  const op = readOperations(plan.read(OPENAPI)).find((o) => o.id === operationId);
  if (!op)
    throw new GenError(
      `no operation ${operationId} in ${OPENAPI}: add it (pnpm gen api:operation <module> ${operationId}), then pnpm --filter rust-api openapi`,
    );
  return {
    ...op,
    kind: op.method === 'get' ? 'query' : 'mutation',
    paged: op.method === 'get' && op.queryParams.includes('first') && op.queryParams.includes('after'),
    admin: op.tag.startsWith('admin-'),
  };
}
