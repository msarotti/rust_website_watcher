pub mod checker;
pub mod handlers;

pub use checker::{build_http_client, check_url};
pub use handlers::{handle_get_check, handle_post_check, serve_checker_css, serve_checker_page};
