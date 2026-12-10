import assert from 'node:assert/strict';
import test from 'node:test';
import { sandbox } from '../sandbox.mjs';

// One deliberate break per rule on a stub workspace (RB-1.21 Tests needed, RB-1.31).
// A crate is { path under crates/, name, deps: [name], dev: [name], src: { file: text } }.
function workspace(crates) {
  const sb = sandbox();
  const members = crates.map((c) => `"crates/${c.path}"`).join(', ');
  sb.write('apps/rust-api/Cargo.toml', `[workspace]\nresolver = "2"\nmembers = [${members}]\n`);
  for (const c of crates) {
    const dep = (names) =>
      (names ?? [])
        .map((n) => {
          const t = crates.find((x) => x.name === n);
          return t ? `${n} = { path = "${'../'.repeat(c.path.split('/').length)}${t.path}" }` : `${n} = "1"`;
        })
        .join('\n');
    sb.write(
      `apps/rust-api/crates/${c.path}/Cargo.toml`,
      `[package]\nname = "${c.name}"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\n${dep(c.deps)}\n\n[dev-dependencies]\n${dep(c.dev)}\n`,
    );
    for (const [f, text] of Object.entries(c.src ?? { 'lib.rs': '' })) {
      sb.write(`apps/rust-api/crates/${c.path}/src/${f}`, text);
    }
  }
  return sb;
}

const check = (crates) => {
  const sb = workspace(crates);
  try {
    return sb.run('check_structure', 'check-structure.mjs');
  } finally {
    sb.done();
  }
};

const kernel = { path: 'kernel/core', name: 'oxb_kernel_core' };
const infra = { path: 'infra/db', name: 'oxb_infra_db', deps: ['oxb_kernel_core'] };
const users = { path: 'modules/users', name: 'oxb_mod_users', deps: ['oxb_kernel_core', 'oxb_infra_db'] };
const usersPort = {
  path: 'modules/users_port',
  name: 'oxb_mod_users_port',
  deps: ['oxb_kernel_core', 'serde'],
};
const chats = { path: 'modules/chats', name: 'oxb_mod_chats', deps: ['oxb_kernel_core'] };
const app = { path: 'app', name: 'oxb_app', deps: ['oxb_mod_users', 'oxb_kernel_core'] };
const bin = { path: 'bins/server', name: 'oxb_bin_server', deps: ['oxb_app', 'oxb_kernel_core'] };
const good = [kernel, infra, users, usersPort, chats, app, bin];

const rejects = (r, text) => {
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, text);
};

test('a clean workspace passes', () => {
  const r = check(good);
  assert.equal(r.status, 0, r.out);
  assert.match(r.out, /check:structure: ok \(7 crates\)/);
});

test('module -> other module crate is reported', () => {
  rejects(
    check([...good.filter((c) => c !== chats), { ...chats, deps: ['oxb_kernel_core', 'oxb_mod_users'] }]),
    /oxb_mod_chats\s+depends on oxb_mod_users/,
  );
});

test('module -> other module port is allowed, own port too', () => {
  const r = check([
    ...good.filter((c) => c !== chats),
    { ...chats, deps: ['oxb_kernel_core', 'oxb_mod_users_port'] },
  ]);
  assert.equal(r.status, 0, r.out);
});

test('kernel -> infra, infra -> modules and kernel -> app edges are reported', () => {
  const badKernel = { ...kernel, deps: ['oxb_infra_db'] };
  const badInfra = { ...infra, deps: ['oxb_kernel_core', 'oxb_mod_users'] };
  const r = check([badKernel, badInfra, users, usersPort, chats, app, bin]);
  rejects(r, /oxb_kernel_core\s+depends on oxb_infra_db/);
  assert.match(r.out, /oxb_infra_db\s+depends on oxb_mod_users/);
  rejects(
    check([{ ...kernel, deps: ['oxb_app'] }, infra, users, usersPort, chats, app, bin]),
    /oxb_kernel_core\s+depends on oxb_app/,
  );
});

test('port -> module, infra or sqlx/axum is reported', () => {
  for (const [dep, text] of [
    ['oxb_mod_chats', /oxb_mod_users_port\s+depends on oxb_mod_chats/],
    ['oxb_infra_db', /oxb_mod_users_port\s+depends on oxb_infra_db/],
    ['sqlx', /depends on external crate sqlx/],
    ['axum', /depends on external crate axum/],
  ]) {
    rejects(
      check([kernel, infra, users, { ...usersPort, deps: ['oxb_kernel_core', dep] }, chats, app, bin]),
      text,
    );
  }
});

test('non-bin -> app and any crate -> bin are reported', () => {
  rejects(
    check([kernel, { ...infra, deps: ['oxb_kernel_core', 'oxb_app'] }, users, usersPort, chats, app, bin]),
    /oxb_infra_db\s+depends on oxb_app\s+rule: only bins/,
  );
  rejects(
    check([
      kernel,
      infra,
      users,
      usersPort,
      chats,
      { ...app, deps: ['oxb_mod_users', 'oxb_bin_server'] },
      bin,
    ]),
    /oxb_app\s+depends on oxb_bin_server\s+rule: nothing depends on bins/,
  );
});

test('kernel/testkit in [dependencies] is reported, as a dev-dependency it is allowed', () => {
  const testkit = { path: 'kernel/testkit', name: 'oxb_kernel_testkit', deps: ['oxb_kernel_core'] };
  rejects(
    check([
      kernel,
      testkit,
      { ...infra, deps: ['oxb_kernel_core', 'oxb_kernel_testkit'] },
      users,
      usersPort,
      chats,
      app,
      bin,
    ]),
    /depends on oxb_kernel_testkit in \[dependencies\]/,
  );
  const r = check([
    kernel,
    testkit,
    { ...infra, dev: ['oxb_kernel_testkit'] },
    users,
    usersPort,
    chats,
    app,
    bin,
  ]);
  assert.equal(r.status, 0, r.out);
  rejects(
    check([
      kernel,
      { ...testkit, deps: ['oxb_kernel_core', 'oxb_mod_users'] },
      infra,
      users,
      usersPort,
      chats,
      app,
      bin,
    ]),
    /oxb_kernel_testkit\s+depends on oxb_mod_users/,
  );
});

test('crate name or folder naming mismatch is reported', () => {
  rejects(
    check([kernel, { ...infra, name: 'oxb_infra_database' }, users, usersPort, chats, app, bin]),
    /crate name must be oxb_infra_db/,
  );
  rejects(
    check([kernel, { path: 'infra/Redis', name: 'oxb_infra_Redis' }, users, usersPort, chats, app, bin]),
    /crate folders are snake_case/,
  );
  rejects(
    check([kernel, { path: 'misc/thing', name: 'oxb_misc_thing' }, users, usersPort, chats, app, bin]),
    /a crate lives in crates/,
  );
  rejects(
    check([
      kernel,
      infra,
      users,
      usersPort,
      { path: 'modules/orphan_port', name: 'oxb_mod_orphan_port', deps: ['oxb_kernel_core'] },
      chats,
      app,
      bin,
    ]),
    /needs its module crates\/modules\/orphan/,
  );
});

test('module src layout, layer imports and two operations in one http file are reported', () => {
  const mod = (src) => [
    kernel,
    infra,
    { ...users, src: { 'lib.rs': '', ...src } },
    usersPort,
    chats,
    app,
    bin,
  ];
  rejects(check(mod({ 'stray.rs': '' })), /src\/stray\.rs\s+rule: module src\/ holds lib\.rs/);
  rejects(check(mod({ 'domain/user.rs': 'use sqlx::PgPool;\n' })), /domain imports no layer/);
  rejects(check(mod({ 'domain/user.rs': 'use crate::infra::repo;\n' })), /domain imports no layer/);
  rejects(check(mod({ 'app/create.rs': 'use axum::Json;\n' })), /app never imports axum/);
  rejects(
    check(mod({ 'infra/repo.rs': 'use crate::http::routes;\n' })),
    /infra and http never import each other/,
  );
  rejects(
    check(mod({ 'http/get.rs': 'use crate::infra::repo;\n' })),
    /infra and http never import each other/,
  );
  rejects(
    check(mod({ 'http/both.rs': '#[utoipa::path(get)]\nfn a() {}\n#[utoipa::path(post)]\nfn b() {}\n' })),
    /both\.rs has 2 operations/,
  );
  rejects(
    check(mod({ 'http/routes.rs': '#[utoipa::path(get)]\nfn a() {}\n' })),
    /routes\.rs, schemas\.rs and mod\.rs hold no operation/,
  );
  rejects(check(mod({ 'app/nested/x.rs': '' })), /app\/ is a flat folder/);
  // ENG-582 own store calls: app/ may call its infra free functions, which name no sqlx type.
  const store = check(
    mod({
      'app/create.rs': 'use crate::infra::store;\n',
      'infra/store.rs':
        'pub async fn insert(conn: Conn<\'_>, id: Uuid) -> Result<(), DbError> {\n    sqlx::query("x").execute(conn).await\n}\nasync fn lock(g: &mut sqlx::PgConnection) {}\n',
    }),
  );
  assert.equal(store.status, 0, store.out);
  rejects(
    check(
      mod({
        'infra/store.rs':
          'pub async fn insert(\n    g: &mut sqlx::PgConnection,\n) -> Result<(), DbError> {}\n',
      }),
    ),
    /infra\/store\.rs fn insert\s+rule: an infra function app\/ may call names no sqlx type/,
  );
  rejects(
    check(mod({ 'infra/store.rs': 'pub(crate) fn pool(db: &Db) -> &PgPool {}\n' })),
    /fn pool\s+rule: an infra function app\/ may call names no sqlx type/,
  );
  rejects(check(mod({ 'BadName.rs': '' })), /files and modules are snake_case/);
  // A commented import is not an import.
  const ok = check(mod({ 'domain/user.rs': '// use sqlx::PgPool;\n' }));
  assert.equal(ok.status, 0, ok.out);
});

test('a sort by a ::text output column and a ::text = ANY filter are reported (ENG-600)', () => {
  const mod = (repo) => [
    kernel,
    infra,
    { ...users, src: { 'lib.rs': '', 'infra/repo.rs': repo } },
    usersPort,
    chats,
    app,
    bin,
  ];
  rejects(
    check(mod('const Q: &str = "SELECT id::text AS id, name FROM users ORDER BY id DESC LIMIT $1";\n')),
    /sorts by `id`, a ::text output column/,
  );
  rejects(
    check(
      mod('const Q: &str = "SELECT DISTINCT ON (user_id) user_id::text FROM sessions ORDER BY user_id";\n'),
    ),
    /sorts by `user_id`, a ::text output column/,
  );
  rejects(
    check(mod('const Q: &str = "SELECT 1 FROM user_flags WHERE user_id::text = ANY($1)";\n')),
    /bind a typed array/,
  );
  const ok = check(
    mod(
      'const Q: &str = "SELECT id::text AS id FROM users WHERE id = ANY($1::uuid[]) \\\n' +
        '    ORDER BY users.created_at DESC, users.id DESC LIMIT $2";\n',
    ),
  );
  assert.equal(ok.status, 0, ok.out);
});
