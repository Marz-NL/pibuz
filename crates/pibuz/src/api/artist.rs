// crates/pibuz/src/api/artist.rs — GET /api/artist?id=N (02 §3.4, P1 row
// "/api/artist"; caller: `pibuz artist <ID>`). An artist's name, picture and
// album count, and the biography Qobuz carries for them (licensed, e.g. from
// TiVo), both as Qobuz sends it (HTML) and as plain text for a display.
// Errors: 400 bad_request (no or bad id), 404 not_found (unknown artist).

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
            "missing or bad artist id",
            "GET /api/artist?id=<artist id> (pibuz now --json shows artist_id)",
        );
    };
    match state.rt.block_on(state.runtime.core().get_artist(id)) {
        Ok(a) => {
            let bio = a.biography.as_ref().map(|b| {
                let html = b.content.clone().unwrap_or_default();
                serde_json::json!({
                    "source": b.source,
                    "summary": plain_text(b.summary.as_deref().unwrap_or("")),
                    "text": plain_text(&html),
                    "html": html,
                })
            });
            // The discography, for when there is no biography: per album its
            // title, year, label, genre, kind and quality, newest first
            let mut albums: Vec<serde_json::Value> = a
                .albums
                .as_ref()
                .map(|l| {
                    l.items
                        .iter()
                        .filter_map(|al| serde_json::to_value(al).ok())
                        .map(|v| {
                            let date = v["release_date_original"]
                                .as_str()
                                .or_else(|| v["dates"]["original"].as_str())
                                .unwrap_or("")
                                .to_string();
                            serde_json::json!({
                                "title": v["title"],
                                "date": date,
                                "year": date.get(..4),
                                "label": v["label"]["name"],
                                "genre": v["genre"]["name"],
                                "type": v["release_type"],
                                "tracks": v["tracks_count"].as_u64().or(v["track_count"].as_u64()),
                                "hires": v["hires"],
                                "bit_depth": v["maximum_bit_depth"],
                                "sample_rate": v["maximum_sampling_rate"],
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            albums.sort_by(|x, y| y["date"].as_str().cmp(&x["date"].as_str()));
            json(
                200,
                serde_json::json!({
                    "id": a.id,
                    "name": a.name,
                    "albums_count": a.albums_count,
                    "image": a.image,
                    "biography": bio,
                    "albums": albums,
                }),
            )
        }
        Err(e) => err_json(
            404,
            "not_found",
            &format!("artist {id}: {e}"),
            "check the id: pibuz now --json shows artist_id",
        ),
    }
}

/// Qobuz biographies are HTML. Paragraphs become blank-line separated, a <br>
/// a space, other tags go, and entities (named and numeric) are decoded.
pub(crate) fn plain_text(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut chars = html.chars();
    while let Some(c) = chars.next() {
        if c != '<' {
            text.push(c);
            continue;
        }
        let tag: String = chars.by_ref().take_while(|&t| t != '>').collect();
        let closing = tag.starts_with('/');
        let name = tag
            .trim_start_matches('/')
            .split(|ch: char| ch.is_whitespace() || ch == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match name.as_str() {
            "br" => text.push('\n'),
            "p" | "div" if closing => text.push_str("\n\n"),
            _ => {}
        }
    }
    let text = decode_entities(&text);
    // one line per paragraph: wrapped lines joined, blank lines separate
    let mut paras: Vec<String> = Vec::new();
    let mut cur = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            if !cur.is_empty() {
                paras.push(std::mem::take(&mut cur));
            }
        } else {
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(line);
        }
    }
    if !cur.is_empty() {
        paras.push(cur);
    }
    paras.join("\n\n")
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|&e| e <= 10);
        let decoded = end.and_then(|e| {
            let ent = &rest[1..e];
            let ch = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => ent
                    .strip_prefix("#x")
                    .or_else(|| ent.strip_prefix("#X"))
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            };
            ch.map(|c| (c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::plain_text;

    #[test]
    fn biography_html_becomes_paragraphs() {
        let html = "<p>First &amp; <b>bold</b>\nline.</p><p>Second&#8217;s<br/>part&nbsp;&#x21;</p>";
        assert_eq!(plain_text(html), "First & bold line.\n\nSecond\u{2019}s part !");
    }

    #[test]
    fn stray_ampersands_survive() {
        assert_eq!(plain_text("Simon & Garfunkel &unknown"), "Simon & Garfunkel &unknown");
    }
}
