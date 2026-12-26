use askama::Template;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum_csrf::CsrfToken;

use crate::error::AppError;
use crate::session::UserSession;
use crate::state::AppState;
use crate::templates::{Layout, Tpl};
use crate::token_map::BindingView;

use super::pages::{is_admin, layout_for};

#[derive(Template)]
#[template(path = "admin/tokens.html")]
struct AdminTokensTemplate {
    layout: Layout,
    bindings: Vec<BindingView>,
}

/// `GET /admin/tokens` — accessible only to sessions whose resolved token
/// binding is admin (watari.md §8.3); we key "admin" off having the `delete`
/// permission, since the spec doesn't define it more precisely than that.
pub async fn tokens_page(
    State(state): State<AppState>,
    session: UserSession,
    csrf_token: CsrfToken,
) -> Response {
    if !is_admin(&state, &session.token_id) {
        return AppError::Forbidden.into_response();
    }

    let layout = match layout_for(&state, &csrf_token, &session) {
        Ok(l) => l,
        Err(e) => return AppError::Internal(e).into_response(),
    };
    let bindings = state.token_map.bindings_view();

    (csrf_token, Tpl(AdminTokensTemplate { layout, bindings })).into_response()
}
