pub mod handlers;

pub fn serve_keep_page() -> hyper::Response<hyper::Body> {
    handlers::serve_keep_page()
}

pub fn serve_keep_css() -> hyper::Response<hyper::Body> {
    handlers::serve_keep_css()
}
