#[path = "fuel/src/mod.rs"]
mod fuel;
mod rest;
mod server;
#[path = "web_checker/src/mod.rs"]
mod web_checker;
#[path = "keep/src/mod.rs"]
mod keep;

use crate::server::run_server;
use crate::web_checker::build_http_client;
use std::env;
use std::net::{IpAddr, Ipv4Addr};

const DEFAULT_HOST: IpAddr = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
const DEFAULT_PORT: u16 = 8080;

#[derive(Debug, PartialEq, Eq)]
enum StartupAction {
    Serve { host: IpAddr, port: u16 },
    Help,
}

fn parse_startup_args(args: &[String]) -> Result<StartupAction, String> {
    let default_host = match env::var("HOST") {
        Ok(raw) if !raw.trim().is_empty() => raw
            .trim()
            .parse::<IpAddr>()
            .map_err(|_| format!("Invalid HOST address: '{}'", raw))?,
        _ => DEFAULT_HOST,
    };

    let default_port = match env::var("PORT") {
        Ok(raw) if !raw.trim().is_empty() => raw
            .trim()
            .parse::<u16>()
            .map_err(|_| format!("Invalid PORT number: '{}'", raw))?,
        _ => DEFAULT_PORT,
    };

    parse_startup_args_with_defaults(args, default_host, default_port)
}

fn parse_startup_args_with_defaults(
    args: &[String],
    default_host: IpAddr,
    default_port: u16,
) -> Result<StartupAction, String> {
    let mut host = default_host;
    let mut port = default_port;
    let mut i = 1;

    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return Ok(StartupAction::Help),
            "-H" | "--host" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| "Expected an IP address after --host".to_string())?;
                host = value
                    .parse::<IpAddr>()
                    .map_err(|_| format!("Invalid host address: '{}'", value))?;
            }
            arg if arg.starts_with("--host=") => {
                let value = &arg["--host=".len()..];
                host = value
                    .parse::<IpAddr>()
                    .map_err(|_| format!("Invalid host address: '{}'", value))?;
            }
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

    Ok(StartupAction::Serve { host, port })
}

fn print_help() {
    println!("web_checker — Web server (Home, Link Desk, Prezzi Carburanti)\n");
    println!("USAGE:");
    println!("  web_checker                   Start the web server (default: http://0.0.0.0:8080)");
    println!("  web_checker --host <IP>       Bind to a specific IP address (or set HOST env)");
    println!("  web_checker --port <PORT>     Listen on a custom port (or set PORT env)");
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

    let (host, port) = match action {
        StartupAction::Help => {
            print_help();
            return;
        }
        StartupAction::Serve { host, port } => (host, port),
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
        if let Err(err) = run_server(host, port, client).await {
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
    fn defaults_to_cloud_run_friendly_bind_address() {
        let action = parse_startup_args_with_defaults(
            &to_args(&["web_checker"]),
            DEFAULT_HOST,
            DEFAULT_PORT,
        )
        .unwrap();
        assert_eq!(
            action,
            StartupAction::Serve {
                host: IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)),
                port: 8080,
            }
        );
    }

    #[test]
    fn parses_host_port_flags_and_help() {
        let action = parse_startup_args_with_defaults(
            &to_args(&["web_checker", "--host", "127.0.0.1", "--port", "3000"]),
            DEFAULT_HOST,
            DEFAULT_PORT,
        )
        .unwrap();
        assert_eq!(
            action,
            StartupAction::Serve {
                host: IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
                port: 3000,
            }
        );

        let action_eq = parse_startup_args_with_defaults(
            &to_args(&["web_checker", "--host=127.0.0.1", "--port=9090"]),
            DEFAULT_HOST,
            DEFAULT_PORT,
        )
        .unwrap();
        assert_eq!(
            action_eq,
            StartupAction::Serve {
                host: IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
                port: 9090,
            }
        );

        let help = parse_startup_args_with_defaults(
            &to_args(&["web_checker", "--help"]),
            DEFAULT_HOST,
            DEFAULT_PORT,
        )
        .unwrap();
        assert_eq!(help, StartupAction::Help);
    }

    #[test]
    fn rejects_invalid_flags_and_unexpected_positional_args() {
        assert!(parse_startup_args_with_defaults(
            &to_args(&["web_checker", "--port"]),
            DEFAULT_HOST,
            DEFAULT_PORT
        )
        .is_err());
        assert!(parse_startup_args_with_defaults(
            &to_args(&["web_checker", "--port", "abc"]),
            DEFAULT_HOST,
            DEFAULT_PORT
        )
        .is_err());
        assert!(parse_startup_args_with_defaults(
            &to_args(&["web_checker", "--host", "not-an-ip"]),
            DEFAULT_HOST,
            DEFAULT_PORT
        )
        .is_err());
        assert!(parse_startup_args_with_defaults(
            &to_args(&["web_checker", "https://example.com"]),
            DEFAULT_HOST,
            DEFAULT_PORT
        )
        .is_err());
    }
}
