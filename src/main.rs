mod mine;
mod session;

use clap::{arg, Parser};
use colored::*;
use ezsockets::ClientConfig;
use url::Url;

pub struct Slave {
    ws: ezsockets::Client<Self>,
    threads: u64,
}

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
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let args = Args::parse();

    // Check num threads
    let mut threads = args.threads;
    let num_cores: u64 = num_cpus::get() as u64;
    if threads.gt(&num_cores) {
        println!(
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
    let (_, future) = ezsockets::connect(|ws| Slave { ws, threads }, config).await;

    tracing::info!("Connecting to {}", args.pool);

    future.await.unwrap();
}
