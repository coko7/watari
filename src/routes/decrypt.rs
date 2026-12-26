use std::time::Duration;

use askama::Template;
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum_csrf::CsrfToken;
use serde::Deserialize;

use crate::error::AppError;
use crate::session::UserSession;
use crate::state::AppState;
use crate::templates::{Layout, Tpl};

/// The link to share for password-protected content: Watari's decrypt page
/// with the rustypaste URL prefilled, so recipients only type the password.
pub fn share_link(app_base_url: &str, paste_url: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(paste_url.as_bytes()).collect();
    format!(
        "{}/decrypt?url={encoded}",
        app_base_url.trim_end_matches('/')
    )
}

#[derive(Deserialize)]
pub struct DecryptPageQuery {
    url: Option<String>,
}

#[derive(Deserialize)]
pub struct DecryptQuery {
    url: String,
}

#[derive(Template)]
#[template(path = "decrypt.html")]
struct DecryptTemplate {
    layout: Layout,
    /// Prefills the link field; empty when opened from the sidebar tab.
    url: String,
}

/// `GET /decrypt[?url=...]` — intentionally unauthenticated (watari.md §9.3) so
/// recipients without an SSO account can decrypt shared content. Renders the
/// link + password form; actual bytes are fetched client-side from
/// `/decrypt/fetch`. Signed-in users (it's also a sidebar tab) keep their
/// normal sidebar.
pub async fn page(
    State(state): State<AppState>,
    session: Option<UserSession>,
    csrf_token: CsrfToken,
    Query(query): Query<DecryptPageQuery>,
) -> Response {
    let layout = match super::pages::public_layout(&state, &csrf_token, session.as_ref()) {
        Ok(l) => l,
        Err(e) => return AppError::Internal(e).into_response(),
    };
    (
        csrf_token,
        Tpl(DecryptTemplate {
            layout,
            url: query.url.unwrap_or_default(),
        }),
    )
        .into_response()
}

/// Replaces the client's total timeout, which would cut off recipients on slow
/// connections mid-stream. A stalled rustypaste still hits the read timeout.
const MAX_DOWNLOAD_TIME: Duration = Duration::from_secs(3600);

/// Rewrites a public paste URL to the internal Docker-network one, so the fetch
/// doesn't leave the deployment. `None` if it isn't under `public_base`. Both
/// bases end in `/` (see `config.rs`), which keeps the host part fixed.
fn internal_url(public_base: &str, internal_base: &str, url: &str) -> Option<String> {
    let path = url.strip_prefix(public_base)?;
    Some(format!("{internal_base}{path}"))
}

/// `GET /decrypt/fetch?url=...` — the actual SSRF-guarded proxy. This is a
/// security boundary, not a convenience check (watari.md, "Architecture
/// invariants"): `url` must be prefixed by `RUSTYPASTE_PUBLIC_URL`, full stop.
pub async fn fetch(State(state): State<AppState>, Query(query): Query<DecryptQuery>) -> Response {
    let Some(internal_url) = internal_url(
        &state.config.rustypaste_public_url,
        &state.config.rustypaste_internal_url,
        &query.url,
    ) else {
        return AppError::BadRequest("url must point at this rustypaste instance".into())
            .into_response();
    };

    let resp = match state
        .http
        .get(&internal_url)
        .timeout(MAX_DOWNLOAD_TIME)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return AppError::Upstream(format!("could not reach rustypaste: {e}")).into_response();
        }
    };

    let status = resp.status();
    if !status.is_success() {
        return (
            StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY),
            "the requested paste could not be found or has expired",
        )
            .into_response();
    }

    // Streamed, not buffered: this route is public and files can be large.
    (
        [(header::CONTENT_TYPE, "application/octet-stream")],
        Body::from_stream(resp.bytes_stream()),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::{internal_url, share_link};

    #[test]
    fn internal_url_only_accepts_the_public_host() {
        let rewrite = |url| internal_url("https://p.example.com/", "http://rustypaste:8000/", url);
        assert_eq!(
            rewrite("https://p.example.com/a.txt").as_deref(),
            Some("http://rustypaste:8000/a.txt")
        );
        for bad in [
            "https://p.example.com@evil.com/a",
            "https://p.example.com.evil.com/a",
            "https://evil.com/a",
        ] {
            assert_eq!(rewrite(bad), None, "{bad}");
        }
    }

    #[test]
    fn share_link_encodes_the_paste_url() {
        assert_eq!(
            share_link(
                "https://watari.example.com/",
                "https://paste.example.com/safe-toad.txt?x=1&y=2"
            ),
            "https://watari.example.com/decrypt?url=https%3A%2F%2Fpaste.example.com%2Fsafe-toad.txt%3Fx%3D1%26y%3D2"
        );
        assert_eq!(
            share_link(
                "https://watari.example.com",
                "https://paste.example.com/a.txt"
            ),
            "https://watari.example.com/decrypt?url=https%3A%2F%2Fpaste.example.com%2Fa.txt"
        );
    }
}
