pub mod client;
pub mod handlers;
pub mod models;

pub use handlers::{handle_get_fuel, handle_post_fuel, serve_fuel_css, serve_fuel_page};
