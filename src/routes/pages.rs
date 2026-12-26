use anyhow::Context;
use askama::Template;
use axum::extract::State;
use axum::response::{IntoResponse, Redirect};
use axum_csrf::CsrfToken;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::db;
use crate::session::UserSession;
use crate::state::AppState;
use crate::templates::{Layout, Tpl};
use crate::token_map::Permission;

pub const PAGE_SIZE: i64 = 20;

#[derive(Clone)]
pub struct UploadRowView {
    pub id: String,
    pub display_name: String,
    pub paste_url: String,
    /// What to share/open: the Watari decrypt page for encrypted items (the
    /// raw rustypaste URL only serves ciphertext), `paste_url` otherwise.
    pub share_url: String,
    pub encrypted: bool,
    /// RFC 3339 (UTC); `static/app.js` turns it into "14:05" / "3 days ago" in
    /// the viewer's timezone.
    pub created_at_iso: String,
}

/// Dashboard wording for each section (one per `UploadKind`).
impl db::UploadKind {
    pub fn title(self) -> &'static str {
        match self {
            db::UploadKind::Paste => "Pastes",
            db::UploadKind::File => "Uploads",
            db::UploadKind::Url => "Short URLs",
        }
    }

    pub fn name_header(self) -> &'static str {
        match self {
            db::UploadKind::Paste => "Content",
            db::UploadKind::File => "File",
            db::UploadKind::Url => "Target",
        }
    }

    pub fn link_header(self) -> &'static str {
        match self {
            db::UploadKind::Paste | db::UploadKind::File => "Link",
            db::UploadKind::Url => "Short link",
        }
    }

    /// Singular noun, used in "Delete this …?" and "No …s yet."
    pub fn noun(self) -> &'static str {
        match self {
            db::UploadKind::Paste => "paste",
            db::UploadKind::File => "upload",
            db::UploadKind::Url => "short URL",
        }
    }

    pub fn create_page(self) -> &'static str {
        match self {
            db::UploadKind::Paste => "/paste",
            db::UploadKind::File => "/upload",
            db::UploadKind::Url => "/shorten",
        }
    }

    pub fn create_label(self) -> &'static str {
        match self {
            db::UploadKind::Paste => "Paste some text",
            db::UploadKind::File => "Upload a file",
            db::UploadKind::Url => "Shorten a URL",
        }
    }
}

/// One page of a dashboard section, newest first.
pub struct SectionPage {
    pub rows: Vec<UploadRowView>,
    /// Where the next page starts; `None` on the last page.
    pub next_cursor: Option<db::UploadCursor>,
}

pub async fn load_section_page(
    state: &AppState,
    user_sub: &str,
    kind: db::UploadKind,
    cursor: Option<db::UploadCursor>,
) -> anyhow::Result<SectionPage> {
    let db_rows = db::list_uploads_page(&state.db, user_sub, kind, cursor, PAGE_SIZE)
        .await
        .context("failed to load upload_log rows")?;
    Ok(SectionPage {
        next_cursor: db_rows
            .last()
            .filter(|_| db_rows.len() as i64 == PAGE_SIZE)
            .map(|r| (r.created_at, r.id.clone())),
        rows: db_rows
            .iter()
            .map(|row| UploadRowView::new(row, &state.config.app_base_url))
            .collect(),
    })
}

impl UploadRowView {
    fn new(row: &db::UploadLogRow, app_base_url: &str) -> Self {
        let created_at_iso = OffsetDateTime::from_unix_timestamp(row.created_at)
            .ok()
            .and_then(|t| t.format(&Rfc3339).ok())
            .unwrap_or_default();
        let share_url = if row.encrypted {
            super::decrypt::share_link(app_base_url, &row.paste_url)
        } else {
            row.paste_url.clone()
        };
        Self {
            id: row.id.clone(),
            display_name: row.display_name.clone(),
            paste_url: row.paste_url.clone(),
            share_url,
            encrypted: row.encrypted,
            created_at_iso,
        }
    }
}

#[derive(Template)]
#[template(path = "partials/paste_row.html")]
pub struct PasteRowsTemplate {
    pub kind: db::UploadKind,
    pub rows: Vec<UploadRowView>,
    pub can_delete: bool,
}

#[derive(Template)]
#[template(path = "partials/load_more.html")]
pub struct LoadMoreTemplate {
    pub kind: db::UploadKind,
    pub next_cursor: Option<db::UploadCursor>,
}

pub(super) fn is_admin(state: &AppState, token_id: &str) -> bool {
    state
        .token_map
        .get(token_id)
        .map(|b| b.is_admin())
        .unwrap_or(false)
}

pub(super) fn can_delete(state: &AppState, token_id: &str) -> bool {
    state
        .token_map
        .get(token_id)
        .map(|b| b.has(Permission::Delete))
        .unwrap_or(false)
}

pub(super) fn layout_for(
    state: &AppState,
    token: &CsrfToken,
    session: &UserSession,
) -> anyhow::Result<Layout> {
    let csrf_token = token
        .authenticity_token()
        .map_err(|e| anyhow::anyhow!("csrf token error: {e}"))?;
    Ok(Layout::for_user(
        csrf_token,
        session.email.clone(),
        is_admin(state, &session.token_id),
    ))
}

/// Layout for public pages (`/home`, `/decrypt`): the signed-in sidebar when a
/// session exists, the anonymous one (Home, Decrypt, "Log in") otherwise.
pub(crate) fn public_layout(
    state: &AppState,
    token: &CsrfToken,
    session: Option<&UserSession>,
) -> anyhow::Result<Layout> {
    match session {
        Some(session) => layout_for(state, token, session),
        None => token
            .authenticity_token()
            .map(Layout::anonymous)
            .map_err(|e| anyhow::anyhow!("csrf token error: {e}")),
    }
}

struct DashboardSection {
    kind: db::UploadKind,
    page: SectionPage,
}

#[derive(Template)]
#[template(path = "dashboard.html")]
struct DashboardTemplate {
    layout: Layout,
    sections: Vec<DashboardSection>,
    can_delete: bool,
}

/// `GET /` — the dashboard for signed-in users. Anonymous visitors land on the
/// public Home page instead of being sent straight to the SSO login.
pub async fn dashboard(
    State(state): State<AppState>,
    session: Option<UserSession>,
    csrf_token: CsrfToken,
) -> axum::response::Response {
    let Some(session) = session else {
        return Redirect::to("/home").into_response();
    };
    let layout = match layout_for(&state, &csrf_token, &session) {
        Ok(l) => l,
        Err(e) => return crate::error::AppError::Internal(e).into_response(),
    };

    let mut sections = Vec::with_capacity(db::UploadKind::ALL.len());
    for kind in db::UploadKind::ALL {
        let page = match load_section_page(&state, &session.user_sub, kind, None).await {
            Ok(page) => page,
            Err(e) => return crate::error::AppError::Internal(e).into_response(),
        };
        sections.push(DashboardSection { kind, page });
    }

    (
        csrf_token,
        Tpl(DashboardTemplate {
            layout,
            sections,
            can_delete: can_delete(&state, &session.token_id),
        }),
    )
        .into_response()
}

#[derive(Template)]
#[template(path = "home.html")]
struct HomeTemplate {
    layout: Layout,
}

/// `GET /home` — public.
pub async fn home_page(
    State(state): State<AppState>,
    session: Option<UserSession>,
    csrf_token: CsrfToken,
) -> axum::response::Response {
    match public_layout(&state, &csrf_token, session.as_ref()) {
        Ok(layout) => (csrf_token, Tpl(HomeTemplate { layout })).into_response(),
        Err(e) => crate::error::AppError::Internal(e).into_response(),
    }
}

#[derive(Template)]
#[template(path = "upload.html")]
struct UploadTemplate {
    layout: Layout,
}

pub async fn upload_page(
    State(state): State<AppState>,
    session: UserSession,
    csrf_token: CsrfToken,
) -> axum::response::Response {
    match layout_for(&state, &csrf_token, &session) {
        Ok(layout) => (csrf_token, Tpl(UploadTemplate { layout })).into_response(),
        Err(e) => crate::error::AppError::Internal(e).into_response(),
    }
}

#[derive(Template)]
#[template(path = "paste.html")]
struct PasteTemplate {
    layout: Layout,
}

pub async fn paste_page(
    State(state): State<AppState>,
    session: UserSession,
    csrf_token: CsrfToken,
) -> axum::response::Response {
    match layout_for(&state, &csrf_token, &session) {
        Ok(layout) => (csrf_token, Tpl(PasteTemplate { layout })).into_response(),
        Err(e) => crate::error::AppError::Internal(e).into_response(),
    }
}

#[derive(Template)]
#[template(path = "shorten.html")]
struct ShortenTemplate {
    layout: Layout,
}

pub async fn shorten_page(
    State(state): State<AppState>,
    session: UserSession,
    csrf_token: CsrfToken,
) -> axum::response::Response {
    match layout_for(&state, &csrf_token, &session) {
        Ok(layout) => (csrf_token, Tpl(ShortenTemplate { layout })).into_response(),
        Err(e) => crate::error::AppError::Internal(e).into_response(),
    }
}
