use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::PathBuf;

use yt_reflect_domain::catalog::AuthSession;
use yt_reflect_domain::innertube::InnertubeClient;

const AUTH_MAX_BYTES: u64 = 256 * 1024;

pub fn location() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let directory = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let directory = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|p| p.join(".config"))
        });
    directory.map(|root| root.join("YT-Reflect").join("auth.json"))
}

pub fn load() -> Option<AuthSession> {
    let path = location()?;
    let mut bytes = Vec::new();
    File::open(&path)
        .ok()?
        .take(AUTH_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > AUTH_MAX_BYTES {
        return None;
    }
    let session: AuthSession = serde_json::from_slice(&bytes).ok()?;
    if session.cookie.trim().is_empty() {
        return None;
    }
    Some(session)
}

pub fn save(session: &AuthSession) -> io::Result<()> {
    let path = location().ok_or(io::ErrorKind::NotFound)?;
    let directory = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(directory)?;
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = File::create(&temporary)?;
    serde_json::to_writer(&mut file, session)?;
    file.flush()?;
    file.sync_all()?;
    drop(file);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&temporary, &path)?;
    Ok(())
}

pub fn clear() {
    if let Some(path) = location() {
        let _ = fs::remove_file(path);
    }
}

pub fn build_session_from_cookie(
    raw_cookie: String,
    visitor_data: Option<String>,
    data_sync_id: Option<String>,
) -> Result<AuthSession, String> {
    let cleaned = raw_cookie
        .trim()
        .strip_prefix("Cookie:")
        .or_else(|| raw_cookie.trim().strip_prefix("cookie:"))
        .unwrap_or(raw_cookie.trim())
        .trim()
        .to_owned();
    if cleaned.is_empty() {
        return Err(String::from("Cookie text is empty"));
    }
    if InnertubeClient::sapisidhash_from_cookie(&cleaned, 1).is_none() {
        return Err(String::from(
            "Missing SAPISID / __Secure-3PAPISID in cookies. Copy cookies from music.youtube.com while signed in.",
        ));
    }
    Ok(AuthSession {
        cookie: cleaned,
        visitor_data,
        data_sync_id,
        account_name: None,
        account_email: None,
        account_handle: None,
        account_avatar_url: None,
    })
}
