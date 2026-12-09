/**
 * `core:enum`: a value set a client needs (ENG-104, ENG-127, ENG-128). It lives in
 * `packages/core/src/enums/<area>.enum.ts` and is mirrored with the same strings in
 * `apps/rust-api/crates/kernel/core/src/enums.rs` (`pnpm --filter rust-api check:enums`, ENG-574).
 */
import { readdirSync } from 'node:fs';
import { appendLine } from '../lib/edit.mjs';
import { GenError, KEBAB, PASCAL, assertName, kebab, pascal, sentence, upperSnake } from '../lib/names.mjs';

const ENUMS = 'packages/core/src/enums';
const RUST_ENUMS = 'apps/rust-api/crates/kernel/core/src/enums.rs';

/** The Rust mirror of one enum (crates/kernel/core `enums.rs`): variants, `ALL` and `as_str`, rustfmt-shaped. */
function rustEnum(name, values, area, description) {
  const variant = (v) => pascal(v.toLowerCase());
  const variants = values.map((v) => `    #[serde(rename = "${v}")]\n    ${variant(v)},`).join('\n');
  const all = values.map((v) => `${name}::${variant(v)}`).join(', ');
  const oneLine = `    pub const ALL: &'static [${name}] = &[${all}];`;
  const allDecl =
    oneLine.length <= 100 ? oneLine : `    pub const ALL: &'static [${name}] =\n        &[${all}];`;
  const arms = values.map((v) => `            ${name}::${variant(v)} => "${v}",`).join('\n');
  return `/// \`${name}\` (\`packages/core\` \`${area}.enum.ts\`).
/// ${description}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ${name} {
${variants}
}

impl ${name} {
    /// Every value, in declaration order.
${allDecl}

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
${arms}
        }
    }
}
`;
}

/** Appends the Rust mirror to `enums.rs` (the file exists; `check:enums` compares the value sets). */
function addRustMirror(plan, name, values, area, description) {
  const body = rustEnum(name, values, area, description);
  plan.edit(RUST_ENUMS, (text) =>
    new RegExp(`^pub enum ${name} \\{$`, 'm').test(text) ? text : `${text.replace(/\s*$/, '')}\n\n${body}`,
  );
}

export function coreEnum(plan, [name], flags) {
  assertName('enum name', name, PASCAL, 'BadgeKind');
  const area = flags.area ?? kebab(name).split('-')[0];
  assertName('--area', area, KEBAB, 'support');
  const values = (flags.values ?? 'TODO')
    .split(',')
    .map((v) => upperSnake(v.trim()))
    .filter(Boolean);
  if (!values.length) throw new GenError('--values is a comma-separated list (ACTIVE,ARCHIVED)');
  const description = flags.description ?? sentence(name);
  const rel = `${ENUMS}/${area}.enum.ts`;

  const body = `/** ${description} (TODO: spec reference). */\nexport enum ${name} {\n${values.map((v) => `  ${v} = '${v}',`).join('\n')}\n}\n`;
  const declared = [...readdirSync(plan.abs(ENUMS))].some((f) =>
    new RegExp(`export enum ${name}\\b`).test(plan.read(`${ENUMS}/${f}`)),
  );
  if (declared) {
    // Nothing else to wire: the API registration and the codegen mapping follow the declaration.
    plan.warn(`${name} is already declared in ${ENUMS}; nothing to write`);
  } else {
    if (plan.exists(rel)) plan.edit(rel, (text) => `${text.replace(/\s*$/, '')}\n\n${body}`);
    else {
      plan.create(
        rel,
        `/**\n * ${sentence(area)} vocabularies. Stored as strings in the database; the Rust API mirrors them in enums.rs.\n */\n\n${body}`,
      );
      plan.edit(`${ENUMS}/index.ts`, (text) => appendLine(text, `export * from './${area}.enum';`));
    }
    addRustMirror(plan, name, values, area, description);
  }

  plan.next('pnpm --filter @repo/core build   (web and mobile read core from dist)');
  plan.next(
    `type the field with the Rust ${name} (kernel core enums.rs), so the OpenAPI document lists its values (ENG-127)`,
  );
}
