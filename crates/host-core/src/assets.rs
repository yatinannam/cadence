//! The receiver page, embedded from `web/receiver/dist` (D-0023).

use axum::extract::Path;
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../web/receiver/dist"]
#[allow_missing = true]
struct ReceiverAssets;

const NOT_BUILT: &str = "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\">\
<title>Cadence</title><body style=\"font-family:system-ui;margin:2em\">\
<h1>Receiver not built</h1><p>Run <code>cd web/receiver &amp;&amp; bun run build</code>, \
then rebuild cadence.</p></body></html>";

pub(crate) async fn index() -> Response {
    match file("index.html") {
        Some(response) => response,
        None => Html(NOT_BUILT).into_response(),
    }
}

pub(crate) async fn asset(Path(path): Path<String>) -> Response {
    file(&path).unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
}

fn file(path: &str) -> Option<Response> {
    let file = ReceiverAssets::get(path)?;
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    Some(
        (
            [
                (header::CONTENT_TYPE, mime.as_ref().to_string()),
                (header::CACHE_CONTROL, "no-store".to_string()),
            ],
            file.data,
        )
            .into_response(),
    )
}
