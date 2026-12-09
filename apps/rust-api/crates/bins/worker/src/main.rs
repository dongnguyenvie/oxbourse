//! `oxb_bin_worker`: the queue workers, the events relay and the schedules, no HTTP
//! (`DEPLOY_MODE=cluster`, ENG-488, ENG-584).

use anyhow::Context;

fn main() -> anyhow::Result<()> {
    // not `#[tokio::main]`: the runtime stops within oxb_app::BLOCKING_GRACE (ENG-602)
    oxb_app::block_on(serve()).context("runtime")?
}

async fn serve() -> anyhow::Result<()> {
    let cfg = oxb_kernel_config::Config::load().context("config")?;
    let _guard = oxb_app::init_observability(&cfg, "worker")?;
    if cfg.drivers.queue == oxb_kernel_config::Driver::Memory {
        tracing::warn!(
            "QUEUE_DRIVER=memory: this worker only runs jobs enqueued in its own process; use QUEUE_DRIVER=redis with DEPLOY_MODE=cluster"
        );
    }
    oxb_app::run(cfg, oxb_app::Role::worker()).await?;
    Ok(())
}
