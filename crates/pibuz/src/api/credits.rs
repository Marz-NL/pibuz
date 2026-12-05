// crates/pibuz/src/api/credits.rs - GET /api/credits?id=N: who made this track,
// as Qobuz lists it under "Credits": every person with their roles ("Name,
// Role, Role", as Qobuz and Music Assistant both write them), the copyright,
// the label, and the classical work. For a display that shows the credits.
// Errors: 400 bad_request (no or bad id), 502 upstream (Qobuz did not say).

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
            "GET /api/credits?id=<track id> (/api/status shows playback.track_id)",
        );
    };
    match state.rt.block_on(state.runtime.core().get_track(id)) {
        Ok(t) => {
            // Qobuz sends one string: "Name, Role, Role - Name, Role"
            let performers: Vec<String> = t
                .performers
                .as_deref()
                .unwrap_or("")
                .split(" - ")
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect();
            let label = t.album.as_ref().and_then(|a| a.label.as_ref()).map(|l| l.name.clone());
            json(
                200,
                serde_json::json!({
                    "id": id,
                    "performers": performers,
                    "composer": t.composer.as_ref().map(|c| c.name.clone()),
                    "copyright": t.copyright,
                    "label": label,
                    "work": t.work,
                }),
            )
        }
        Err(e) => err_json(502, "upstream", &format!("track: {e}"), "is the account logged in?"),
    }
}
