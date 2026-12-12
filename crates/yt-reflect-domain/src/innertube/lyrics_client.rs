use reqwest::blocking::Client;
use serde_json::Value;
use url::Url;

use crate::catalog::ResolvedLyrics;
use crate::lyrics::Lyrics;

const LRCLIB_BASE: &str = "https://lrclib.net/api";
const LRCLIB_AGENT: &str = "YT-Reflect/1.0.0-beta.1 (https://github.com/N1xUser/YT-Reflect)";

pub(crate) fn fetch_lrclib(
    http: &Client,
    title: &str,
    artist: &str,
    duration_secs: Option<u64>,
) -> Option<ResolvedLyrics> {
    let clean_title = clean_track_text(title);
    let clean_artist = clean_track_text(artist);
    if clean_title.is_empty() {
        return None;
    }

    if let Some(secs) = duration_secs.filter(|&s| s > 0)
        && let Some(found) = exact_match(http, &clean_title, &clean_artist, secs)
    {
        return Some(found);
    }

    fuzzy_search(http, &clean_title, &clean_artist, duration_secs)
}

fn exact_match(
    http: &Client,
    title: &str,
    artist: &str,
    duration_secs: u64,
) -> Option<ResolvedLyrics> {
    let mut url = Url::parse(&format!("{LRCLIB_BASE}/get")).ok()?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("track_name", title);
        if !artist.is_empty() {
            pairs.append_pair("artist_name", artist);
        }
        pairs.append_pair("duration", &duration_secs.to_string());
    }
    let resp = http
        .get(url)
        .header("User-Agent", LRCLIB_AGENT)
        .send()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: Value = resp.json().ok()?;
    extract_lrclib_entry(&json)
}

fn fuzzy_search(
    http: &Client,
    title: &str,
    artist: &str,
    duration_secs: Option<u64>,
) -> Option<ResolvedLyrics> {
    let mut url = Url::parse(&format!("{LRCLIB_BASE}/search")).ok()?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("track_name", title);
        if !artist.is_empty() {
            pairs.append_pair("artist_name", artist);
        }
    }
    let resp = http
        .get(url)
        .header("User-Agent", LRCLIB_AGENT)
        .send()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let items: Vec<Value> = resp.json().ok()?;

    let target = duration_secs.map(|d| d as f64);
    let best_synced = items
        .iter()
        .filter(|entry| {
            entry
                .get("syncedLyrics")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty())
        })
        .min_by(|a, b| {
            let da = duration_distance(a, target);
            let db = duration_distance(b, target);
            da.total_cmp(&db)
        });

    if let Some(entry) = best_synced
        && let Some(res) = extract_lrclib_entry(entry)
    {
        return Some(res);
    }

    let best_plain = items
        .iter()
        .filter(|entry| {
            entry
                .get("plainLyrics")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty())
        })
        .min_by(|a, b| {
            let da = duration_distance(a, target);
            let db = duration_distance(b, target);
            da.total_cmp(&db)
        })?;

    extract_lrclib_entry(best_plain)
}

fn duration_distance(entry: &Value, target: Option<f64>) -> f64 {
    match (target, entry.get("duration").and_then(Value::as_f64)) {
        (Some(t), Some(d)) => (d - t).abs(),
        _ => 0.0,
    }
}

fn extract_lrclib_entry(entry: &Value) -> Option<ResolvedLyrics> {
    if let Some(synced) = entry
        .get("syncedLyrics")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let parsed = Lyrics::parse(synced);
        if !parsed.lines.is_empty() {
            return Some(ResolvedLyrics {
                source: String::from("LRCLIB"),
                synced: true,
                lyrics: parsed,
                raw: synced.to_owned(),
            });
        }
    }
    if let Some(plain) = entry
        .get("plainLyrics")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let parsed = Lyrics::parse(plain);
        if !parsed.lines.is_empty() {
            return Some(ResolvedLyrics {
                source: String::from("LRCLIB"),
                synced: false,
                lyrics: parsed,
                raw: plain.to_owned(),
            });
        }
    }
    None
}

pub(crate) fn clean_track_text(input: &str) -> String {
    let base = input.split(" | ").next().unwrap_or(input);
    let mut out = String::with_capacity(base.len());
    let mut paren_depth = 0_u32;
    let mut bracket_depth = 0_u32;
    for ch in base.chars() {
        match ch {
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            _ if paren_depth == 0 && bracket_depth == 0 => out.push(ch),
            _ => {}
        }
    }
    let collapsed: String = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        input.trim().to_owned()
    } else {
        collapsed
    }
}
