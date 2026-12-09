//! `oxb_bin_ledger_writer`: the `ledger-writer` service of EXC-20 (engine events applied to the Postgres ledger), one process of a
//! `DEPLOY_MODE=cluster` deploy; `oxb_bin_single` runs it as a task instead.

use anyhow::Context;

fn main() -> anyhow::Result<()> {
    // not `#[tokio::main]`: the runtime stops within oxb_app::BLOCKING_GRACE (ENG-602)
    oxb_app::block_on(serve()).context("runtime")?
}

async fn serve() -> anyhow::Result<()> {
    let cfg = oxb_kernel_config::Config::load().context("config")?;
    let _guard = oxb_app::init_observability(&cfg, "ledger-writer")?;
    oxb_app::run_service(cfg, oxb_app::Service::LedgerWriter).await?;
    Ok(())
}
