use crate::web_checker::check_url;
use reqwest::Client;
use std::env;

pub const DEFAULT_PORT: u16 = 3000;

#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    Serve { port: u16 },
    CliCheck { url: String },
    Help,
}

pub fn parse_args(args: &[String]) -> Result<Mode, String> {
    let default_port = env::var("PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);

    parse_args_with_default_port(args, default_port)
}

fn parse_args_with_default_port(args: &[String], default_port: u16) -> Result<Mode, String> {
    if args.len() <= 1 {
        return Ok(Mode::Serve { port: default_port });
    }

    let mut port = default_port;
    let mut force_serve = false;
    let mut positional: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return Ok(Mode::Help),
            "--serve" => {
                force_serve = true;
            }
            "-p" | "--port" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| "Expected a port number after --port".to_string())?;
                port = value
                    .parse::<u16>()
                    .map_err(|_| format!("Invalid port number: '{}'", value))?;
                force_serve = true;
            }
            arg if arg.starts_with("--port=") => {
                let value = &arg["--port=".len()..];
                port = value
                    .parse::<u16>()
                    .map_err(|_| format!("Invalid port number: '{}'", value))?;
                force_serve = true;
            }
            arg => {
                positional = Some(arg.to_string());
            }
        }
        i += 1;
    }

    if let Some(url) = positional {
        if !force_serve {
            return Ok(Mode::CliCheck { url });
        }
    }

    Ok(Mode::Serve { port })
}

pub fn print_help() {
    println!("web_checker — Check if a URL is reachable via browser UI or CLI\n");
    println!("USAGE:");
    println!(
        "  web_checker                   Start the web server (default: http://127.0.0.1:3000)"
    );
    println!(
        "  web_checker --port <PORT>     Start the web server on a custom port (or set PORT env)"
    );
    println!("  web_checker <URL>             Check a single URL directly from the command line");
    println!("  web_checker --help            Show this help message");
}

pub async fn run_cli_check(client: &Client, url: &str) -> bool {
    println!("Checking: {}...", url);
    let result = check_url(client, url).await;
    if result.reachable {
        println!(
            "✅ Success! {} is reachable ({} in {} ms).",
            result.url,
            result.status_text.as_deref().unwrap_or("2xx"),
            result.elapsed_ms
        );
        true
    } else {
        eprintln!(
            "❌ Error: {}",
            result.error.as_deref().unwrap_or("Unknown error")
        );
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn defaults_to_serve_mode() {
        let mode = parse_args_with_default_port(&to_args(&["web_checker"]), 3000).unwrap();
        assert_eq!(mode, Mode::Serve { port: 3000 });
    }

    #[test]
    fn parses_port_flags() {
        let mode = parse_args_with_default_port(&to_args(&["web_checker", "--port", "8080"]), 3000)
            .unwrap();
        assert_eq!(mode, Mode::Serve { port: 8080 });

        let mode_eq =
            parse_args_with_default_port(&to_args(&["web_checker", "--port=9090"]), 3000).unwrap();
        assert_eq!(mode_eq, Mode::Serve { port: 9090 });
    }

    #[test]
    fn parses_cli_check_and_help() {
        let check =
            parse_args_with_default_port(&to_args(&["web_checker", "example.com"]), 3000).unwrap();
        assert_eq!(
            check,
            Mode::CliCheck {
                url: "example.com".to_string()
            }
        );

        let help =
            parse_args_with_default_port(&to_args(&["web_checker", "--help"]), 3000).unwrap();
        assert_eq!(help, Mode::Help);
    }

    #[test]
    fn rejects_invalid_port() {
        assert!(parse_args_with_default_port(&to_args(&["web_checker", "--port"]), 3000).is_err());
        assert!(
            parse_args_with_default_port(&to_args(&["web_checker", "--port", "abc"]), 3000)
                .is_err()
        );
    }
}
