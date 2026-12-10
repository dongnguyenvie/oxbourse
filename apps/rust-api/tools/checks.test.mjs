import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { sandbox } from './sandbox.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, '../../..');

// The shared limits check:enums compares (its LIMITS and COPY_LIMITS) read real files: the
// fixture carries the repo's copies, so the enum and code cases run against a tree that has them.
const LIMIT_FILES = (() => {
  const src = readFileSync(join(here, 'check_enums', 'check-enums.mjs'), 'utf8');
  const files = new Set([...src.matchAll(/'((?:packages|apps)\/[\w./-]+\.(?:ts|rs))'/g)].map((m) => m[1]));
  for (const [, f] of src.matchAll(/\[\s*'\w+',\s*'(domain\/[\w./-]+\.rs)'/g)) {
    files.add(`apps/rust-api/crates/modules/copytrading/src/${f}`);
  }
  return [...files];
})();

// check:enums and check:schema-names must pass on a good fixture and fail on a
// deliberately broken one (RB-1.31). check:structure has its own file.

const ENUM_TS = `export enum Role {\n  Admin = 'ADMIN',\n  User = 'USER',\n}\n`;
const ENUM_RS = (extra = '') =>
  `pub enum Role {\n    #[serde(rename = "ADMIN")]\n    Admin,\n    #[serde(rename = "USER")]\n    User,${extra}\n}\n`;
const CODES_TS = `export const ErrorCode = {\n  NotFound: 'NOT_FOUND',\n} as const\n`;
const CODES_RS = (id = 'NOT_FOUND', val = 'NOT_FOUND') => `pub const ${id}: &str = "${val}";\n`;

function enums({ ts = ENUM_TS, rs = ENUM_RS(), codesTs = CODES_TS, codesRs = CODES_RS() } = {}) {
  const sb = sandbox();
  for (const f of LIMIT_FILES) sb.write(f, readFileSync(join(repo, f), 'utf8'));
  sb.write('packages/core/src/enums/role.enum.ts', ts);
  sb.write('packages/core/src/constants/error-code.constant.ts', codesTs);
  sb.write('apps/rust-api/crates/kernel/core/src/enums.rs', rs);
  sb.write('apps/rust-api/crates/kernel/core/src/codes.rs', codesRs);
  try {
    return sb.run('check_enums', 'check-enums.mjs');
  } finally {
    sb.done();
  }
}

test('check:enums passes when Rust mirrors core', () => {
  const r = enums();
  assert.equal(r.status, 0, r.out);
  assert.match(r.out, /1 enum\(s\) and 1 error code\(s\) match/);
});

test('check:enums fails on a missing value, an extra Rust enum, a missing enum and bad codes', () => {
  let r = enums({ rs: ENUM_RS().replace('    #[serde(rename = "USER")]\n    User,\n', '') });
  assert.equal(r.status, 1);
  assert.match(r.out, /Role values differ/);
  r = enums({ rs: `${ENUM_RS()}pub enum Extra {\n    #[serde(rename = "X")]\n    X,\n}\n` });
  assert.match(r.out, /Extra is not an enum of packages\/core/);
  r = enums({ rs: '' });
  assert.match(r.out, /enum Role of packages\/core is not mirrored/);
  r = enums({ codesRs: CODES_RS('NOT_FOUND', 'MISSING') });
  assert.equal(r.status, 1);
  assert.match(r.out, /is not in ErrorCode/);
  assert.match(r.out, /named by its value/);
  r = enums({ codesTs: 'export const nothing = 1;\n' });
  assert.match(r.out, /ErrorCode not found/);
});

function schemas(files) {
  const sb = sandbox();
  for (const [f, t] of Object.entries(files)) sb.write(`apps/rust-api/crates/${f}`, t);
  try {
    return sb.run('check_schema_names', 'check-schema-names.mjs');
  } finally {
    sb.done();
  }
}
const schema = (name, attr = '') =>
  `#[derive(Debug, ToSchema)]\n${attr}pub struct ${name} {\n    pub id: u32,\n}\n`;

test('check:schema-names passes without a collision and counts schemas', () => {
  const r = schemas({ 'modules/a/src/a.rs': schema('A'), 'modules/b/src/b.rs': schema('B') });
  assert.equal(r.status, 0, r.out);
  assert.match(r.out, /2 OpenAPI schema name\(s\), no collision/);
});

test('check:schema-names fails on two types with one name, and on an alias collision', () => {
  let r = schemas({ 'modules/a/src/a.rs': schema('Page'), 'modules/b/src/b.rs': schema('Page') });
  assert.equal(r.status, 1);
  assert.match(r.out, /Page: .*a\.rs:\d+, .*b\.rs:\d+/);
  r = schemas({
    'modules/a/src/a.rs': schema('A'),
    'modules/b/src/b.rs': schema('Other', '#[schema(as = a::A)]\n'),
  });
  assert.equal(r.status, 1);
  assert.match(r.out, /- A:/);
  // An alias that separates two same-named types is not a collision.
  r = schemas({
    'modules/a/src/a.rs': schema('Page'),
    'modules/b/src/b.rs': schema('Page', '#[schema(as = BPage)]\n'),
  });
  assert.equal(r.status, 0, r.out);
});

// One operation file with its response struct, `attr` being the inside of `#[utoipa::path]`.
const operation = (attr, name = 'GetThingResponse') =>
  `${schema(name)}#[utoipa::path(\n    get,\n${attr}\n)]\nfn handler() {}\n`;
const OK = `    path = "/things/{id}",
    operation_id = "getThing",
    tag = "a",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK (see below)", body = GetThingResponse), oxb_kernel_http::openapi::Unauthorized)`;

test('check:schema-names passes a well-formed operation, and a public read with no input', () => {
  let r = schemas({ 'modules/a/src/a.rs': operation(OK) });
  assert.equal(r.status, 0, r.out);
  r = schemas({
    'modules/a/src/a.rs': operation(
      `    path = "/things",\n    operation_id = "listThings",\n    tag = "a",\n    responses((status = 200, description = "OK", body = GetThingResponse))`,
    ),
  });
  assert.equal(r.status, 0, r.out);
});

test('check:schema-names fails on an operation id, admin path, response name or missing 4xx', () => {
  const fails = (attr, want, name) => {
    const r = schemas({ 'modules/a/src/a.rs': operation(attr, name) });
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, want);
  };
  fails(OK.replace('"getThing"', '"get_thing"'), /operationId must be camelCase/);
  fails(OK.replace('"getThing"', '"adminGetThing"'), /sits under \/v1\/admin/);
  fails(OK.replace('"/things/{id}"', '"/admin/things/{id}"'), /sits under \/v1\/admin/);
  fails(
    OK.replace('body = GetThingResponse', 'body = ThingOutput'),
    /response body ThingOutput must be named FooBarResponse/,
    'ThingOutput',
  );
  fails(OK.replace(', oxb_kernel_http::openapi::Unauthorized', ''), /lists no 4xx problem response/);
  // A status named only inside a description is not a listed response.
  fails(
    OK.replace(', oxb_kernel_http::openapi::Unauthorized', '').replace('see below', 'status = 404'),
    /lists no 4xx problem response/,
  );
});
