use crate::rest;
use hyper::{Body, Response};

const KEEP_HTML: &str = include_str!("../template/keep.html");
const KEEP_CSS: &str = include_str!("../style/keep.css");

pub fn serve_keep_page() -> Response<Body> {
    rest::html_response(KEEP_HTML)
}

pub fn serve_keep_css() -> Response<Body> {
    rest::css_response(KEEP_CSS)
}
