// crates/pibuz/src/api/favorite.rs - GET /api/favorite?id=N: has the logged-in
// user liked this track? For a display that shows a heart.
// Errors: 400 bad_request (no or bad id), 502 upstream (Qobuz didn't say).

use std::io::Cursor;

use tiny_http::Response;

use super::{err_json, json, ApiState};

pub fn get(state: &ApiState, query: &str) -> Response<Cursor<Vec<u8>>> {
    let id = query
        .split('&')
        .find_map(|p| p.strip_prefix("id="))
        .and_then(|v| v.parse::<u64>().ok());
    let Some(id) = id else {
        return err_json(
            400,
            "bad_request",
            "missing or bad track id",
            "GET /api/favorite?id=<track id> (/api/status shows playback.track_id)",
        );
    };
    match state.rt.block_on(state.runtime.core().get_favorite_track_ids()) {
        Ok(ids) => json(200, serde_json::json!({ "id": id, "favorite": ids.contains(&id) })),
        Err(e) => err_json(502, "upstream", &format!("favorites: {e}"), "is the account logged in?"),
    }
}
