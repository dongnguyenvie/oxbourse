use app_core::Config;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about = "App server and CLI")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the HTTP server (default)
    Serve {
        #[arg(long)]
        addr: Option<String>,
    },
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut cfg = Config::from_env();
    if let Some(Cmd::Serve { addr: Some(a) }) = Cli::parse().cmd {
        cfg.addr = a;
    }
    let listener = tokio::net::TcpListener::bind(&cfg.addr).await?;
    println!("listening on http://{}", cfg.addr);
    axum::serve(listener, app_server::router()).await
}
