//! `oxb_bin_single`: the `single` deploy of EXC-20, `api` (with the queue workers) and every
//! engine service as tasks of one process, under one graceful shutdown.
//!
//! `oxb_bin_single [--mm-bot]`; `--mm-bot` adds the optional market-maker bot.

use anyhow::Context;

fn main() -> anyhow::Result<()> {
    // not `#[tokio::main]`: the runtime stops within oxb_app::BLOCKING_GRACE (ENG-602)
    oxb_app::block_on(serve()).context("runtime")?
}

async fn serve() -> anyhow::Result<()> {
    let mut mm_bot = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--mm-bot" => mm_bot = true,
            other => anyhow::bail!("unknown argument `{other}`; usage: oxb_bin_single [--mm-bot]"),
        }
    }
    let cfg = oxb_kernel_config::Config::load().context("config")?;
    let _guard = oxb_app::init_observability(&cfg, "single")?;
    oxb_app::run_single(cfg, mm_bot).await?;
    Ok(())
}
