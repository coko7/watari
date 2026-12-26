use axum::extract::{FromRequestParts, OptionalFromRequestParts};
use axum::http::request::Parts;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::{Cookie, CookieJar, PrivateCookieJar, SameSite};
use serde::{Deserialize, Serialize};
use time::Duration as TimeDuration;
use time::OffsetDateTime;

use crate::db;
use crate::state::AppState;

pub const SESSION_COOKIE: &str = "session_id";
pub const OIDC_STATE_COOKIE: &str = "__oidc_state";
pub const OIDC_STATE_TTL_SECONDS: i64 = 600; // 10 minutes, per watari.md §6.2

/// What we stash in the short-lived, encrypted `__oidc_state` cookie while the
/// user is off at the IdP mid-login (watari.md §6.2).
#[derive(Debug, Serialize, Deserialize)]
pub struct OidcState {
    pub pkce_verifier: String,
    pub csrf_state: String,
    pub nonce: String,
    pub created_at: i64,
}

pub fn now_unix() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

/// Browsers only delete a cookie when the path matches the one it was set with.
fn removal_cookie(name: &'static str) -> Cookie<'static> {
    Cookie::build(name).path("/").build()
}

pub fn set_oidc_state_cookie(jar: PrivateCookieJar, state: &OidcState) -> PrivateCookieJar {
    let value = serde_json::to_string(state).expect("OidcState always serializes");
    let cookie = Cookie::build((OIDC_STATE_COOKIE, value))
        .http_only(true)
        .secure(true)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(TimeDuration::seconds(OIDC_STATE_TTL_SECONDS))
        .build();
    jar.add(cookie)
}

pub fn take_oidc_state_cookie(jar: PrivateCookieJar) -> (PrivateCookieJar, Option<OidcState>) {
    let raw = jar.get(OIDC_STATE_COOKIE).map(|c| c.value().to_string());
    let jar = jar.remove(removal_cookie(OIDC_STATE_COOKIE));
    let state = raw
        .and_then(|v| serde_json::from_str::<OidcState>(&v).ok())
        .filter(|s| now_unix() - s.created_at <= OIDC_STATE_TTL_SECONDS);
    (jar, state)
}

pub fn set_session_cookie(jar: CookieJar, session_id: &str, ttl_seconds: i64) -> CookieJar {
    let cookie = Cookie::build((SESSION_COOKIE, session_id.to_string()))
        .http_only(true)
        .secure(true)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(TimeDuration::seconds(ttl_seconds))
        .build();
    jar.add(cookie)
}

pub fn clear_session_cookie(jar: CookieJar) -> CookieJar {
    jar.remove(removal_cookie(SESSION_COOKIE))
}

/// An authenticated user, extracted from the `session_id` cookie + a live
/// SQLite session row (watari.md §6.3). Unauthenticated or expired sessions
/// redirect to `/auth/login` rather than returning a bare 401, matching the
/// spec's session middleware behavior.
#[derive(Debug, Clone)]
pub struct UserSession {
    pub user_sub: String,
    pub email: String,
    pub token_id: String,
}

pub struct RedirectToLogin;

impl IntoResponse for RedirectToLogin {
    fn into_response(self) -> Response {
        Redirect::to("/auth/login").into_response()
    }
}

impl FromRequestParts<AppState> for UserSession {
    type Rejection = RedirectToLogin;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let jar = CookieJar::from_headers(&parts.headers);
        let session_id = jar
            .get(SESSION_COOKIE)
            .map(|c| c.value().to_string())
            .ok_or(RedirectToLogin)?;

        let row = db::get_session(&state.db, &session_id, now_unix())
            .await
            .ok()
            .flatten()
            .ok_or(RedirectToLogin)?;

        Ok(UserSession {
            user_sub: row.user_sub,
            email: row.email,
            token_id: row.token_id,
        })
    }
}

/// `Option<UserSession>`: for public pages (e.g. `/decrypt`) that show the
/// signed-in sidebar when a valid session exists but must not redirect
/// anonymous visitors to login.
impl OptionalFromRequestParts<AppState> for UserSession {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, Self::Rejection> {
        Ok(
            <UserSession as FromRequestParts<AppState>>::from_request_parts(parts, state)
                .await
                .ok(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderMap, header};

    #[test]
    fn clearing_the_session_cookie_targets_the_path_it_was_set_with() {
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, "session_id=abc".parse().unwrap());
        let jar = clear_session_cookie(CookieJar::from_headers(&headers));

        let response = jar.into_response();
        let set_cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(set_cookie.contains("Path=/;"), "{set_cookie}");
        assert!(set_cookie.contains("Max-Age=0"), "{set_cookie}");
    }
}
