mod cli;
#[path = "fuel/src/mod.rs"]
mod fuel;
mod rest;
mod server;
#[path = "web_checker/src/mod.rs"]
mod web_checker;

use crate::cli::{parse_args, print_help, run_cli_check, Mode};
use crate::server::run_server;
use crate::web_checker::build_http_client;
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = match parse_args(&args) {
        Ok(mode) => mode,
        Err(err) => {
            eprintln!("Error: {}", err);
            eprintln!("Run with --help for usage.");
            std::process::exit(2);
        }
    };

    if matches!(mode, Mode::Help) {
        print_help();
        return;
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed to initialize Tokio runtime");

    let client = match build_http_client() {
        Ok(client) => client,
        Err(err) => {
            eprintln!("❌ {}", err);
            std::process::exit(1);
        }
    };

    rt.block_on(async move {
        match mode {
            Mode::Serve { port } => {
                if let Err(err) = run_server(port, client).await {
                    eprintln!("❌ {}", err);
                    std::process::exit(1);
                }
            }
            Mode::CliCheck { url } => {
                if !run_cli_check(&client, &url).await {
                    std::process::exit(1);
                }
            }
            Mode::Help => unreachable!(),
        }
    });
}
