import assert from 'node:assert/strict';
import test from 'node:test';
import { sandbox } from './sandbox.mjs';

// Table ownership (ENG-567), member-id columns (ENG-129) and foreign keys across modules
// (ENG-129, ENG-593) each fail on the case the OXB-14 round 1 review found by hand.

const BASELINE = `CREATE TABLE "users" (\n  "id" UUID PRIMARY KEY\n);\nCREATE TABLE "identities" (\n  "id" UUID PRIMARY KEY,\n  "user_id" UUID NOT NULL\n);\n`;
const run = (dir, file, files) => {
  const sb = sandbox();
  try {
    for (const [p, text] of Object.entries(files)) sb.write(`apps/rust-api/${p}`, text);
    return sb.run(dir, file);
  } finally {
    sb.done();
  }
};

const crate = (path, name, src) => ({
  [`crates/${path}/Cargo.toml`]: `[package]\nname = "${name}"\nversion = "0.0.0"\nedition = "2021"\n`,
  [`crates/${path}/src/lib.rs`]: '',
  [`crates/${path}/src/infra/mod.rs`]: src,
});
const workspace = (members) =>
  `[workspace]\nresolver = "2"\nmembers = [${members.map((m) => `"crates/${m}"`).join(', ')}]\n`;

test('check:structure reports a module that queries another module table', () => {
  const r = run('check_structure', 'check-structure.mjs', {
    'Cargo.toml': workspace(['modules/users']),
    'migrations/20261201000000_baseline.sql': BASELINE,
    ...crate('modules/users', 'oxb_mod_users', 'const Q: &str = "SELECT user_id FROM identities";'),
  });
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /queries table identities, owned by auth/);
});

test('check:structure passes a module that queries its own table', () => {
  const r = run('check_structure', 'check-structure.mjs', {
    'Cargo.toml': workspace(['modules/users']),
    'migrations/20261201000000_baseline.sql': BASELINE,
    ...crate('modules/users', 'oxb_mod_users', 'const Q: &str = "SELECT id FROM users";'),
  });
  assert.equal(r.status, 0, r.out);
});

test('check:structure reports a table no module owns', () => {
  const r = run('check_structure', 'check-structure.mjs', {
    'Cargo.toml': workspace(['modules/users']),
    'migrations/20261201000000_baseline.sql': `${BASELINE}CREATE TABLE "mystery" (\n  "id" UUID\n);\n`,
    ...crate('modules/users', 'oxb_mod_users', ''),
  });
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /table mystery has no owner/);
});

// crates/app is wiring only (OXB-15.26): an adapter that runs SQL on a module table, or reaches a
// module's `infra`, fails; one that forwards to a module's `app` passes.
const appCrate = (src) => ({
  'crates/app/Cargo.toml': '[package]\nname = "oxb_app"\nversion = "0.0.0"\nedition = "2021"\n',
  'crates/app/src/lib.rs': 'pub mod adapters;\n',
  'crates/app/src/adapters.rs': src,
});

test('check:structure reports an oxb_app adapter that queries a module table', () => {
  const r = run('check_structure', 'check-structure.mjs', {
    'Cargo.toml': workspace(['app']),
    'migrations/20261201000000_baseline.sql': BASELINE,
    ...appCrate('const Q: &str = "SELECT created_at FROM users WHERE id = $1";\n'),
  });
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /crates\/app\/src\/adapters\.rs:1 queries table users, owned by users/);
});

test("check:structure reports an oxb_app adapter that reaches a module's infra", () => {
  const r = run('check_structure', 'check-structure.mjs', {
    'Cargo.toml': workspace(['app']),
    'migrations/20261201000000_baseline.sql': BASELINE,
    ...appCrate('use oxb_mod_ledger::infra::history::{self, BalanceFilter};\n'),
  });
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /adapters\.rs:1 {2}oxb_mod_ledger::infra/);
});

test('check:structure passes an oxb_app adapter that forwards to a module app layer', () => {
  const r = run('check_structure', 'check-structure.mjs', {
    'Cargo.toml': workspace(['app']),
    'migrations/20261201000000_baseline.sql': BASELINE,
    ...appCrate(
      '// reads `users` through the users module\nuse oxb_mod_futures::app::accounts;\nuse oxb_infra_db::Db;\n',
    ),
  });
  assert.equal(r.status, 0, r.out);
});

const userData = (cols) =>
  run('check_user_data', 'check-user-data.mjs', {
    'migrations/20261201000000_baseline.sql': `CREATE TABLE "spot_orders" (\n  "id" UUID,\n  ${cols}\n);\n`,
    'crates/modules/users/src/domain/registry.rs': 'pub const REGISTRY: &[u8] = &[];\n',
  });

test('check:user-data reports an unlisted table with member_id and maker_member_id', () => {
  for (const col of ['"member_id" UUID NOT NULL', '"maker_member_id" UUID NOT NULL']) {
    const r = userData(col);
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, /table spot_orders holds member ids/);
  }
});

test('check:user-data ignores a uuid column that is not a member', () => {
  assert.equal(userData('"market_id" UUID NOT NULL').status, 0);
});

const migrations = (second) =>
  run('check_migrations', 'check-migrations.mjs', {
    'migrations/20261201000000_baseline.sql': BASELINE.replace('"users"', '"spot_markets"'),
    ...(second ? { 'migrations/20261201000100_spot_orders.sql': second } : {}),
  });

test('check:migrations reports a REFERENCES to another module table', () => {
  const r = migrations(
    `CREATE TABLE "binary_orders" (\n  "id" UUID,\n  "market_id" UUID REFERENCES "spot_markets" ("id")\n);\n`,
  );
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /references spot_markets \(spot\).*binary_orders \(binary\)/);
});

test('check:migrations reports an ALTER TABLE foreign key, accepts it once dropped', () => {
  const add = `ALTER TABLE "binary_orders" ADD CONSTRAINT "bo_fk" FOREIGN KEY ("m") REFERENCES "spot_markets" ("id");\n`;
  const create = `CREATE TABLE "binary_orders" (\n  "id" UUID\n);\n`;
  assert.equal(migrations(create + add).status, 1);
  const r = run('check_migrations', 'check-migrations.mjs', {
    'migrations/20261201000000_baseline.sql': BASELINE.replace('"users"', '"spot_markets"'),
    'migrations/20261201000100_binary_orders.sql': create + add,
    'migrations/20261201000200_binary_drop_fk.sql': `ALTER TABLE "binary_orders" DROP CONSTRAINT "bo_fk";\n`,
  });
  assert.equal(r.status, 0, r.out);
});

test('check:migrations allows a key inside one module and the auth rows to users', () => {
  const r = migrations(
    `CREATE TABLE "spot_orders" (\n  "id" UUID,\n  "market_id" UUID REFERENCES "spot_markets" ("id")\n);\n`,
  );
  assert.equal(r.status, 0, r.out);
});
