mod mine;
mod session;

use std::sync::Arc;

use clap::{arg, Parser};
use colored::*;
use ezsockets::ClientConfig;
use url::Url;

use crate::session::SlaveSession;

#[derive(Parser, Debug)]
#[command(about, version)]
pub struct Args {
    #[arg(
        long,
        short,
        value_name = "THREAD_COUNT",
        help = "The number of CPU threads to allocate to mining",
        default_value = "1"
    )]
    pub threads: u64,

    #[arg(long, short, value_name = "URL", help = "The URL of the mining pool")]
    pub pool: String,

    #[arg(
        long,
        short,
        value_name = "SECONDS",
        help = "The number seconds before the deadline to stop mining and start submitting",
        default_value = "5"
    )]
    pub buffer_time: u64,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let args = Args::parse();

    // Check num threads
    let mut threads = args.threads;
    let num_cores: u64 = num_cpus::get() as u64;
    if threads.gt(&num_cores) {
        tracing::info!(
            "{} Number of threads ({}) exceeds available cores ({})",
            "WARNING".bold().yellow(),
            threads,
            num_cores
        );

        threads = num_cores;
    }

    let mut url = Url::parse(&args.pool).unwrap();
    url.set_query(Some(format!("threads={}", threads).as_str()));
    let config = ClientConfig::new(url);
    let (_, future) = ezsockets::connect(
        |ws| SlaveSession {
            ws: Arc::new(ws),
            threads,
        },
        config,
    )
    .await;

    future.await.unwrap();
}
