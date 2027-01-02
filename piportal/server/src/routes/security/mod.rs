mod accounts;
mod api_keys;
mod sessions;

use axum::{
    Router,
    routing::{delete, get, post, put},
};

use crate::state::AppState;

use self::{
    accounts::{change_password, create_admin_user, delete_admin_user, list_admin_users, update_admin_role},
    api_keys::{create_api_key, delete_api_key, list_api_keys, list_audit_logs, revoke_api_key},
    sessions::{get_entry_code_info, list_sessions, revoke_other_sessions, revoke_session, rotate_entry_code},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/admin/security/password", put(change_password))
        .route(
            "/api/admin/security/users",
            get(list_admin_users).post(create_admin_user),
        )
        .route("/api/admin/security/users/{id}/role", put(update_admin_role))
        .route("/api/admin/security/users/{id}", delete(delete_admin_user))
        .route("/api/admin/security/sessions", get(list_sessions))
        .route("/api/admin/security/sessions/{id}", delete(revoke_session))
        .route(
            "/api/admin/security/sessions/revoke-others",
            post(revoke_other_sessions),
        )
        .route("/api/admin/security/entry-code", get(get_entry_code_info))
        .route(
            "/api/admin/security/rotate-entry-code",
            post(rotate_entry_code),
        )
        .route(
            "/api/admin/api-keys",
            get(list_api_keys).post(create_api_key),
        )
        .route("/api/admin/api-keys/{id}/revoke", post(revoke_api_key))
        .route("/api/admin/api-keys/{id}", delete(delete_api_key))
        .route("/api/admin/audit-logs", get(list_audit_logs))
}

