//! `oxb_bin_api`: the HTTP API, plus the queue workers, the events relay and the schedules unless
//! `--worker=false` (ENG-488, ENG-584).
//!
//! `oxb_bin_api [--worker[=true|false]]`; `--worker` defaults to `JOBS_WORKERS`. `DEPLOY_MODE=single`
//! runs one replica with the workers on; `DEPLOY_MODE=cluster` runs any number of
//! `--worker=false` replicas plus `oxb_bin_worker` on the redis drivers.

use anyhow::Context;

fn main() -> anyhow::Result<()> {
    // not `#[tokio::main]`: the runtime stops within oxb_app::BLOCKING_GRACE (ENG-602)
    oxb_app::block_on(serve()).context("runtime")?
}

async fn serve() -> anyhow::Result<()> {
    let cfg = oxb_kernel_config::Config::load().context("config")?;
    let _guard = oxb_app::init_observability(&cfg, "api")?;
    let worker = oxb_app::worker_flag(std::env::args().skip(1), cfg.drivers.jobs_workers)?;
    oxb_app::run(cfg, oxb_app::Role::api(worker)).await?;
    Ok(())
}
