/** File contents of the Rust targets (targets.mjs). rustfmt formats what is written, so layout is not exact here. */
import { snake, sentence } from '../lib/names.mjs';

const pathSnake = (p) => snake(p);

export const templates = {
  moduleCargo: (m) => `[package]
name = "oxb_mod_${m}"
version = "0.0.0"
edition = "2024"
publish = false

[lints]
workspace = true

[dependencies]
oxb_kernel_core = { path = "../../kernel/core" }
oxb_kernel_db = { path = "../../kernel/db" }
oxb_kernel_http = { path = "../../kernel/http" }
oxb_kernel_platform = { path = "../../kernel/platform" }
oxb_infra_events = { path = "../../infra/events", default-features = false }
oxb_infra_queue = { path = "../../infra/queue", default-features = false }
axum.workspace = true
serde.workspace = true
serde_json.workspace = true
utoipa.workspace = true
`,

  moduleLib: (m, P) => `//! \`oxb_mod_${m}\`: TODO what the module owns (spec reference).
//!
//! Layout every module follows (RB-1 Design):
//! - [\`domain\`]: entities and rules, no IO.
//! - [\`app\`]: one use case per file on [\`app::UseCases\`].
//! - [\`infra\`]: the sqlx repository.
//! - [\`http\`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! \`${P}Module::new\` only wires structs: no query, no dial (the offline build of
//! \`oxb_bin_cli openapi\` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module, ModuleRouter};

use crate::app::UseCases;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "${m}";

/// The ${m} module, built once at boot by \`oxb_app::modules::${m}\`.
pub struct ${P}Module {
    cases: Arc<UseCases>,
}

impl ${P}Module {
    /// Wires the use cases on the shared components.
    pub fn new(deps: &Deps) -> Self {
        Self {
            cases: Arc::new(UseCases::new(
                deps.db.clone(),
                deps.clock.clone(),
                deps.jobs.clone(),
                deps.events.clone(),
            )),
        }
    }
}

impl Module for ${P}Module {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: router exposes the operations of the module under tag ${m}"]
    fn router_operations() {}
}
`,

  jobsFn: `    fn jobs(
        &self,
        _jobs: &mut JobRegistry,
        _outbox: &dyn EventRouter,
    ) -> Result<(), QueueError> {
        // gen:jobs
        Ok(())
    }
`,

  domainMod: (m) => `//! Entities and rules of the ${m} module (no IO).
`,

  appMod: (
    m,
  ) => `//! The use cases of the ${m} module, one per file. [\`UseCases\`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx.

use std::sync::Arc;

use oxb_infra_events::Publisher;
use oxb_infra_queue::Queue;
use oxb_kernel_core::Clock;
use oxb_kernel_db::Db;

/// The use cases of the module on their shared components.
// The fields are read by the use cases the generators add.
#[allow(dead_code)]
pub struct UseCases {
    db: Db,
    clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    events: Arc<dyn Publisher>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        jobs: Arc<dyn Queue>,
        events: Arc<dyn Publisher>,
    ) -> Self {
        Self {
            db,
            clock,
            jobs,
            events,
        }
    }
}
`,

  infraMod: () => `//! The sqlx repository (runtime queries, \`FromRow\`, no \`query!\` macros, ENG-582).
`,

  httpMod:
    () => `//! The HTTP layer: one file per operation, named after its \`operationId\` in snake_case, each with
//! its handler and its query / path / body DTOs. \`router\` lists them; \`oxb_app\` nests the result
//! under \`/v1\`.

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        // gen:operations
        .with_state(cases)
}
`,

  registration: (m, P) => `//! Registration of \`oxb_mod_${m}\` (ENG-584).

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_${m}::${P}Module;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(${P}Module::new(deps))
}
`,

  // ------------------------------------------------------------- operation

  operationApp: ({ op, s, P, params, body }) => {
    const args = [...params.map((p) => `${pathSnake(p)}: &str`), ...(body ? [`input: ${P}Input`] : [])];
    const used = [...params.map(pathSnake), ...(body ? ['input'] : [])];
    return `use oxb_kernel_core::AppError;

use super::UseCases;

/// What \`${op}\` returns.
#[derive(Debug, Clone, PartialEq)]
pub struct ${P} {
    pub id: String,
}
${
  body
    ? `
/// What \`${op}\` takes.
#[derive(Debug, Clone, PartialEq)]
pub struct ${P}Input {
    pub name: String,
}
`
    : ''
}
impl UseCases {
    /// TODO: what \`${op}\` does (spec reference).
    pub async fn ${s}(&self, ${args.join(', ')}) -> Result<${P}, AppError> {
        let _ = (&self.db, &self.clock${used.map((u) => `, ${u}`).join('')});
        Err(AppError::not_found("${op} is not implemented yet"))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: ${op} rules (fill in with the use case)"]
    fn ${s}_rules() {}
}
`.replace('(&self, )', '(&self)');
  },

  operationHttp: ({ op, s, P, method, path, params, body, tag }) => {
    const hasPath = params.length > 0;
    const extractors = ['HttpResult', 'Json', ...(hasPath ? ['Path'] : [])].sort();
    const fields = params
      .map(
        (p) => `${pathSnake(p) === p ? '' : `    #[serde(rename = "${p}")]\n`}    ${pathSnake(p)}: String,`,
      )
      .join('\n');
    const args = [
      '    State(cases): State<Arc<UseCases>>,',
      ...(hasPath ? [`    Path(path): Path<${P}Path>,`] : []),
      ...(body ? [`    Json(body): Json<${P}Request>,`] : []),
    ];
    const callArgs = [
      ...params.map((p) => `&path.${pathSnake(p)}`),
      ...(body ? [`${P}Input { name: body.name }`] : []),
    ];
    const paramsAttr = hasPath ? `    params(${P}Path),\n` : '';
    // ENG-592: the common refusals of the input; add the operation's own codes (and its auth) by hand.
    const problems = [...(hasPath || body ? ['ValidationFailed'] : []), ...(hasPath ? ['NotFound'] : [])]
      .map((name) => `, oxb_kernel_http::openapi::${name}`)
      .join('');
    return `//! \`${op}\`: \`${method.toUpperCase()} /v1${path}\`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{${extractors.join(', ')}};
use serde::{${body ? 'Deserialize, ' : hasPath ? 'Deserialize, ' : ''}Serialize};
use utoipa::{${hasPath ? 'IntoParams, ' : ''}ToSchema};

use crate::app::{${[...(body ? [`${P}Input`] : []), 'UseCases'].join(', ')}};
${
  hasPath
    ? `
// The path of \`${op}\`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct ${P}Path {
${fields}
}
`
    : ''
}${
      body
        ? `
// The body of \`${op}\`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ${P}Request {
    name: String,
}
`
        : ''
    }
// The response of \`${op}\`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ${P}Response {
    id: String,
}

#[utoipa::path(
    ${method},
    path = "${path}",
    operation_id = "${op}",
    tag = "${tag}",
    summary = "${sentence(op)} (TODO: one line for the contract)",
${paramsAttr}${body ? `    request_body = ${P}Request,\n` : ''}    responses((status = 200, description = "OK", body = ${P}Response)${problems})
)]
pub(super) async fn ${s}(
${args.join('\n')}
) -> HttpResult<Json<${P}Response>> {
    let out = cases.${s}(${callArgs.join(', ')}).await?;
    Ok(Json(${P}Response { id: out.id }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: ${method.toUpperCase()} /v1${path} answers its contract and the problem codes"]
    fn ${s}_http() {}
}
`;
  },

  // ------------------------------------------------------------------- job

  jobsDomainHead: (
    m,
  ) => `//! Job names of the ${m} module (\`<module>.<job-kebab>\`, ENG-588) and their payloads (ENG-588).
`,

  jobDomain: ({ m, job, P, C, cron }) =>
    cron
      ? `/// \`${m}.${job}\`: scheduled (\`${cron}\`, UTC), no payload.
pub const ${C}: &str = "${m}.${job}";`
      : `/// \`${m}.${job}\`.
pub const ${C}: &str = "${m}.${job}";

/// The payload of \`${m}.${job}\`: ids, not entities (ENG-588).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ${P}Payload {
    pub id: String,
}`,

  jobApp: ({ job, s, P, C, cron }) =>
    cron
      ? `use oxb_infra_queue::JobResult;

use super::UseCases;

impl UseCases {
    /// The run of \`${job}\`. Idempotent: a tick can run twice (ENG-588).
    pub async fn run_${s}(&self) -> JobResult {
        let _ = (&self.db, &self.clock);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: run_${s} is idempotent"]
    fn run_${s}_idempotent() {}
}
`
      : `use oxb_infra_queue::{EnqueueOptions, JobResult, QueueExt};
use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::jobs::{${C}, ${P}Payload};

impl UseCases {
    /// Enqueues \`${job}\`; a second enqueue with the same id while the first waits is a no-op (ENG-588).
    pub async fn enqueue_${s}(&self, payload: &${P}Payload) -> Result<String, AppError> {
        self.jobs
            .enqueue_json(
                ${C},
                payload,
                EnqueueOptions::new().dedupe_id(format!("{${C}}:{}", payload.id)),
            )
            .await
            .map_err(AppError::internal)
    }

    /// The run of \`${job}\`. Idempotent: delivery is at least once (ENG-588).
    pub async fn run_${s}(&self, payload: ${P}Payload) -> JobResult {
        let _ = (&self.db, &self.clock, payload);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: enqueue_${s} dedupes on the payload id, run_${s} is idempotent"]
    fn ${s}_job() {}
}
`,

  jobRegistration: ({ m, job, s, P, C, cron }) =>
    cron
      ? `        {
            let cases = self.cases.clone();
            jobs.register_typed(
                ${C},
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_${s}().await }
                },
            )?;
            jobs.schedule(
                "${m}.${job}-schedule",
                "${cron}",
                ${C},
                &serde_json::json!({}),
            )?;
        }`
      : `        {
            let cases = self.cases.clone();
            jobs.register_typed(
                ${C},
                HandlerOptions::default(),
                move |payload: ${P}Payload, _job| {
                    let cases = cases.clone();
                    async move { cases.run_${s}(payload).await }
                },
            )?;
        }`,

  // ----------------------------------------------------------------- event

  portCargo: (m) => `[package]
name = "oxb_mod_${m}_port"
version = "0.0.0"
edition = "2024"
publish = false

[lints]
workspace = true

# What other modules may use of ${m}: topics and payloads (DTOs) only, no storage, no HTTP (ENG-583).
[dependencies]
serde.workspace = true
`,

  portLib: (
    m,
  ) => `//! \`oxb_mod_${m}_port\`: what other modules may use of the ${m} module: event topics and payloads
//! (ENG-583). A consumer never depends on \`oxb_mod_${m}\`.

use serde::{Deserialize, Serialize};`,

  portEvent: ({ topic, P, C }) => `/// Topic \`${topic}\`.
pub const ${C}: &str = "${topic}";

/// The payload of \`${topic}\`: ids, not entities (ENG-588). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ${P} {
    pub id: String,
}`,

  eventPublish: ({ m, name, s, P, C }) => `use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_${m}_port::{${C}, ${P}};

use super::UseCases;

impl UseCases {
    /// Publishes \`${name}\` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_${s}(&self, tx: &mut Tx<'_>, event: &${P}) -> Result<(), AppError> {
        self.events
            .publish_json(tx, ${C}, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: integration: publish_${s} writes one outbox row that rolls back with the transaction"]
    fn publish_${s}_outbox() {}
}
`,

  eventListen: ({ m, name, s, P }) => `use oxb_infra_queue::JobResult;
use oxb_mod_${m}_port::${P};

use super::UseCases;

impl UseCases {
    /// Reacts to \`${name}\`. Idempotent: delivery is at least once, in no promised order (ENG-589).
    pub async fn on_${s}(&self, event: ${P}) -> JobResult {
        let _ = (&self.db, &self.clock, event);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: on_${s} is idempotent"]
    fn on_${s}_idempotent() {}
}
`,

  eventRegistration: ({ s, P, C }) => `        {
            let cases = self.cases.clone();
            listen(
                jobs,
                outbox,
                NAME,
                ${C},
                move |event: ${P}, _delivery| {
                    let cases = cases.clone();
                    async move { cases.on_${s}(event).await }
                },
            )?;
        }`,

  // ------------------------------------------------------------- component

  componentCargo: ({ name, driver }) => `[package]
name = "oxb_infra_${name}"
version = "0.0.0"
edition = "2024"
publish = false

# Drivers behind features (ENG-587). \`contract\` is the shared driver suite.
[features]
default = ["${driver}"]
${driver} = []
contract = []

[dependencies]
async-trait.workspace = true
thiserror.workspace = true

[lints]
workspace = true
`,

  componentLib: ({
    name,
    driver,
    P,
  }) => `//! \`oxb_infra_${name}\`: TODO what the component does (RB-1 Design, ENG-587). Drivers sit behind cargo
//! features (\`${driver}\`, …); modules see the [\`${P}\`] trait only, through \`Deps\`.

use async_trait::async_trait;

#[cfg(feature = "contract")]
pub mod contract;
#[cfg(feature = "${driver}")]
pub mod ${driver};

/// ${sentence(name)} failure.
#[derive(Debug, thiserror::Error)]
pub enum ${P}Error {
    /// The backend failed (connection, protocol).
    #[error("${name}: backend: {0}")]
    Backend(String),
}

pub type Result<T> = std::result::Result<T, ${P}Error>;

/// TODO: what a ${name} does.
// async_trait on a \`Result\`-returning trait trips this lint (false positive).
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait ${P}: Send + Sync {
    /// TODO: replace with the component's operations.
    async fn ping(&self) -> Result<()>;
}
`,

  driverFile: ({ name, driver, P, D }) => `//! The \`${driver}\` driver of \`oxb_infra_${name}\`.

use async_trait::async_trait;

use crate::{${P}, Result};

/// TODO: what the ${driver} driver keeps.
#[derive(Debug, Default)]
pub struct ${D}${P};

#[async_trait]
impl ${P} for ${D}${P} {
    async fn ping(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: ${driver} passes the shared contract suite"]
    fn ${snake(driver)}_contract() {}
}
`,

  componentContract: ({
    name,
  }) => `//! Shared driver suite (feature \`contract\`): every driver of \`oxb_infra_${name}\` runs the same cases.
//! Skipped stubs until the test ticket (ENG-441).

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: ping succeeds on a fresh driver"]
    fn ping_succeeds() {}
}
`,

  migration: ({ m, what }) => `-- ${sentence(what)} (${m}). TODO: spec reference.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

-- TODO: the change, e.g. ALTER TABLE … ADD COLUMN …;
SELECT 1;
`,
};
