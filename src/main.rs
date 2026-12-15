#[path = "fuel/src/mod.rs"]
mod fuel;
mod rest;
mod server;
#[path = "web_checker/src/mod.rs"]
mod web_checker;

use crate::server::run_server;
use crate::web_checker::build_http_client;
use std::env;

const DEFAULT_PORT: u16 = 3000;

#[derive(Debug, PartialEq, Eq)]
enum StartupAction {
    Serve { port: u16 },
    Help,
}

fn parse_startup_args(args: &[String]) -> Result<StartupAction, String> {
    let default_port = env::var("PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);

    parse_startup_args_with_default_port(args, default_port)
}

fn parse_startup_args_with_default_port(
    args: &[String],
    default_port: u16,
) -> Result<StartupAction, String> {
    let mut port = default_port;
    let mut i = 1;

    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return Ok(StartupAction::Help),
            "-p" | "--port" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| "Expected a port number after --port".to_string())?;
                port = value
                    .parse::<u16>()
                    .map_err(|_| format!("Invalid port number: '{}'", value))?;
            }
            arg if arg.starts_with("--port=") => {
                let value = &arg["--port=".len()..];
                port = value
                    .parse::<u16>()
                    .map_err(|_| format!("Invalid port number: '{}'", value))?;
            }
            unexpected => {
                return Err(format!("Unknown argument: '{}'", unexpected));
            }
        }
        i += 1;
    }

    Ok(StartupAction::Serve { port })
}

fn print_help() {
    println!("web_checker — Local web server (Home, Link Desk, Prezzi Carburanti)\n");
    println!("USAGE:");
    println!(
        "  web_checker                   Start the web server (default: http://127.0.0.1:3000)"
    );
    println!(
        "  web_checker --port <PORT>     Start the web server on a custom port (or set PORT env)"
    );
    println!("  web_checker --help            Show this help message");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let action = match parse_startup_args(&args) {
        Ok(action) => action,
        Err(err) => {
            eprintln!("Error: {}", err);
            eprintln!("Run with --help for usage.");
            std::process::exit(2);
        }
    };

    let port = match action {
        StartupAction::Help => {
            print_help();
            return;
        }
        StartupAction::Serve { port } => port,
    };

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
        if let Err(err) = run_server(port, client).await {
            eprintln!("❌ {}", err);
            std::process::exit(1);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn defaults_to_serve_mode() {
        let action =
            parse_startup_args_with_default_port(&to_args(&["web_checker"]), 3000).unwrap();
        assert_eq!(action, StartupAction::Serve { port: 3000 });
    }

    #[test]
    fn parses_port_flags_and_help() {
        let action = parse_startup_args_with_default_port(
            &to_args(&["web_checker", "--port", "8080"]),
            3000,
        )
        .unwrap();
        assert_eq!(action, StartupAction::Serve { port: 8080 });

        let action_eq =
            parse_startup_args_with_default_port(&to_args(&["web_checker", "--port=9090"]), 3000)
                .unwrap();
        assert_eq!(action_eq, StartupAction::Serve { port: 9090 });

        let help = parse_startup_args_with_default_port(&to_args(&["web_checker", "--help"]), 3000)
            .unwrap();
        assert_eq!(help, StartupAction::Help);
    }

    #[test]
    fn rejects_invalid_port_and_unexpected_positional_args() {
        assert!(
            parse_startup_args_with_default_port(&to_args(&["web_checker", "--port"]), 3000)
                .is_err()
        );
        assert!(parse_startup_args_with_default_port(
            &to_args(&["web_checker", "--port", "abc"]),
            3000
        )
        .is_err());
        assert!(parse_startup_args_with_default_port(
            &to_args(&["web_checker", "https://example.com"]),
            3000
        )
        .is_err());
    }
}
