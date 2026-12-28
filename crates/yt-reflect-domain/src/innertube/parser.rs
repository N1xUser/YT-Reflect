use serde_json::Value;

use crate::catalog::{
    AccountInfo, AlbumPage, AlbumRef, AlbumSummary, ArtistItemsPage, ArtistPage, ArtistRef,
    ArtistSummary, AudioCodec, CatalogItem, ExploreFeed, HistoryPage, HomeChip, HomeFeed,
    LibraryPage, MoodCategory, MoodSection, NextQueuePage, PlaylistPage, PlaylistSummary,
    RelatedPage, SearchPage, SearchSuggestions, SearchSummary, ShelfSection, Track,
};

#[derive(Clone, Debug)]
pub(crate) struct RawAudioCandidate {
    pub url: String,
    pub itag: u32,
    pub loudness_db_x100: Option<i32>,
    pub mime_type: String,
    pub codec: AudioCodec,
    pub bitrate_bps: u32,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub duration_ms: Option<u64>,
    pub content_length: Option<u64>,
}

#[derive(Clone, Debug)]
pub(crate) struct AutomixTarget {
    pub video_id: Option<String>,
    pub playlist_id: Option<String>,
    pub params: Option<String>,
}

pub(crate) fn runs_text(value: Option<&Value>) -> Option<String> {
    let runs = value?.get("runs")?.as_array()?;
    let mut out = String::new();
    for run in runs {
        if let Some(text) = run.get("text").and_then(Value::as_str) {
            out.push_str(text);
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

pub(crate) fn extract_thumbnail(value: Option<&Value>) -> Option<String> {
    let val = value?;
    let thumbs = val
        .pointer("/musicThumbnailRenderer/thumbnail/thumbnails")
        .or_else(|| val.pointer("/croppedSquareThumbnailRenderer/thumbnail/thumbnails"))
        .or_else(|| val.pointer("/thumbnail/thumbnails"))
        .or_else(|| val.get("thumbnails"))
        .and_then(Value::as_array)?;
    thumbs
        .iter()
        .filter_map(|t| {
            let url = t.get("url").and_then(Value::as_str)?;
            let width = t.get("width").and_then(Value::as_u64).unwrap_or(0);
            Some((width, url))
        })
        .max_by_key(|(w, _)| *w)
        .map(|(_, url)| normalize_thumbnail_url(url))
}

pub(crate) fn normalize_thumbnail_url(url: &str) -> String {
    if let Some(stripped) = url.strip_prefix("//") {
        format!("https://{stripped}")
    } else {
        url.to_owned()
    }
}

pub(crate) fn upscale_thumbnail_url(url: &str, size_px: u32) -> String {
    let normalized = normalize_thumbnail_url(url);
    if normalized.contains("lh3.googleusercontent.com")
        || normalized.contains("yt3.ggpht.com")
        || normalized.contains("yt3.googleusercontent.com")
    {
        let (base, _query) = normalized
            .split_once('?')
            .map_or((normalized.as_str(), ""), |(b, q)| (b, q));
        let last_slash = base.rfind('/').unwrap_or(0);
        if let Some(eq_idx) = base.rfind('=')
            && eq_idx > last_slash
        {
            let suffix = &base[eq_idx + 1..];
            if suffix.starts_with('w') || suffix.starts_with('s') {
                let prefix = &base[..eq_idx];
                return format!("{prefix}=w{size_px}-h{size_px}-l90-rj");
            }
        }
    } else if normalized.contains("i.ytimg.com/vi/") {
        let (base, _query) = normalized
            .split_once('?')
            .map_or((normalized.as_str(), ""), |(b, q)| (b, q));
        if size_px >= 640 {
            if let Some(prefix) = base
                .strip_suffix("/hqdefault.jpg")
                .or_else(|| base.strip_suffix("/mqdefault.jpg"))
                .or_else(|| base.strip_suffix("/default.jpg"))
            {
                return format!("{prefix}/sddefault.jpg");
            }
        } else if let Some(prefix) = base
            .strip_suffix("/default.jpg")
            .or_else(|| base.strip_suffix("/mqdefault.jpg"))
        {
            return format!("{prefix}/hqdefault.jpg");
        }
    }
    normalized
}

pub(crate) fn parse_duration_secs(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if !trimmed.contains(':') {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let mut total = 0_u64;
    for part in parts {
        let n = part.trim().parse::<u64>().ok()?;
        total = total.checked_mul(60)?.checked_add(n)?;
    }
    Some(total)
}

pub(crate) fn parse_year(text: &str) -> Option<u32> {
    let trimmed = text.trim();
    if trimmed.len() == 4 && trimmed.bytes().all(|b| b.is_ascii_digit()) {
        let year = trimmed.parse::<u32>().ok()?;
        if (1900..=2100).contains(&year) {
            return Some(year);
        }
    }
    None
}

fn is_separator_run(text: &str) -> bool {
    let t = text.trim();
    t.is_empty()
        || t == "\u{2022}"
        || t == ","
        || t == "&"
        || t == "-"
        || t == "|"
        || t == "\u{00b7}"
}

fn is_type_label(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "song"
            | "video"
            | "album"
            | "single"
            | "ep"
            | "artist"
            | "playlist"
            | "podcast"
            | "episode"
            | "profile"
    )
}

fn has_explicit_badge(renderer: &Value) -> bool {
    let check_arr = |arr: &[Value]| -> bool {
        arr.iter().any(|badge| {
            badge
                .pointer("/musicInlineBadgeRenderer/icon/iconType")
                .and_then(Value::as_str)
                == Some("MUSIC_EXPLICIT_BADGE")
        })
    };
    renderer
        .get("badges")
        .and_then(Value::as_array)
        .is_some_and(|a| check_arr(a))
        || renderer
            .get("subtitleBadges")
            .and_then(Value::as_array)
            .is_some_and(|a| check_arr(a))
}

fn extract_continuation_from_array(continuations: Option<&Value>) -> Option<String> {
    let arr = continuations?.as_array()?;
    for item in arr {
        if let Some(tok) = item
            .pointer("/nextContinuationData/continuation")
            .or_else(|| item.pointer("/nextRadioContinuationData/continuation"))
            .or_else(|| item.pointer("/reloadContinuationData/continuation"))
            .and_then(Value::as_str)
            && !tok.is_empty()
        {
            return Some(tok.to_owned());
        }
    }
    None
}

fn extract_continuation_from_items(items: Option<&[Value]>) -> Option<String> {
    let arr = items?;
    for item in arr {
        if let Some(tok) = item
            .pointer("/continuationItemRenderer/continuationEndpoint/continuationCommand/token")
            .and_then(Value::as_str)
            && !tok.is_empty()
        {
            return Some(tok.to_owned());
        }
    }
    None
}

fn extract_browse_page_type(endpoint: Option<&Value>) -> Option<&str> {
    endpoint?
        .pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
        .and_then(Value::as_str)
}

fn extract_video_type(renderer: &Value) -> Option<&str> {
    renderer
        .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        .or_else(|| {
            renderer.pointer("/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        })
        .or_else(|| {
            renderer
                .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        })
        .and_then(Value::as_str)
}

pub(crate) fn parse_responsive_list_item(renderer: &Value) -> Option<CatalogItem> {
    let flex_columns = renderer.get("flexColumns").and_then(Value::as_array)?;
    let first_col_runs = flex_columns
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
        .and_then(Value::as_array);
    let title = flex_columns
        .first()
        .and_then(|c| runs_text(c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")))?;

    let thumbnail = extract_thumbnail(renderer.get("thumbnail"));
    let explicit = has_explicit_badge(renderer);

    let nav_browse = renderer.pointer("/navigationEndpoint/browseEndpoint");
    let nav_browse_id = nav_browse
        .and_then(|b| b.get("browseId"))
        .and_then(Value::as_str);
    let page_type = extract_browse_page_type(nav_browse);

    let video_id = renderer
        .pointer("/playlistItemData/videoId")
        .and_then(Value::as_str)
        .or_else(|| {
            renderer
                .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        })
        .or_else(|| {
            first_col_runs
                .and_then(|runs| runs.first())
                .and_then(|r| r.pointer("/navigationEndpoint/watchEndpoint/videoId"))
                .and_then(Value::as_str)
        })
        .or_else(|| {
            renderer
                .pointer("/navigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        });

    let second_runs = flex_columns
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
        .and_then(Value::as_array);
    let third_runs = flex_columns
        .get(2)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
        .and_then(Value::as_array);
    let fixed_duration = renderer
        .pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text")
        .and_then(|v| runs_text(Some(v)))
        .and_then(|t| parse_duration_secs(&t));

    if let Some(vid) = video_id
        && !vid.is_empty()
    {
        let mut artists = Vec::new();
        let mut album = None;
        let mut duration_secs = fixed_duration;

        let all_meta_runs = second_runs
            .into_iter()
            .flatten()
            .chain(third_runs.into_iter().flatten());

        for run in all_meta_runs {
            let text = match run.get("text").and_then(Value::as_str) {
                Some(t) => t.trim(),
                None => continue,
            };
            if is_separator_run(text) || is_type_label(text) {
                continue;
            }
            if duration_secs.is_none()
                && let Some(d) = parse_duration_secs(text)
            {
                duration_secs = Some(d);
                continue;
            }
            if let Some(b_ep) = run.pointer("/navigationEndpoint/browseEndpoint") {
                let b_id = b_ep.get("browseId").and_then(Value::as_str).unwrap_or("");
                let b_type = extract_browse_page_type(Some(b_ep));
                if b_type == Some("MUSIC_PAGE_TYPE_ALBUM") || b_id.starts_with("MPREb_") {
                    if album.is_none() {
                        album = Some(AlbumRef {
                            id: b_id.to_owned(),
                            name: text.to_owned(),
                        });
                    }
                } else if b_type == Some("MUSIC_PAGE_TYPE_ARTIST")
                    || b_type == Some("MUSIC_PAGE_TYPE_USER_CHANNEL")
                    || b_id.starts_with("UC")
                {
                    artists.push(ArtistRef {
                        id: (!b_id.is_empty()).then(|| b_id.to_owned()),
                        name: text.to_owned(),
                    });
                }
            }
        }

        if artists.is_empty() {
            let album_name = album.as_ref().map(|a| a.name.as_str());
            if let Some(runs) = second_runs {
                for run in runs {
                    let text = match run.get("text").and_then(Value::as_str) {
                        Some(t) => t.trim(),
                        None => continue,
                    };
                    let lower = text.to_ascii_lowercase();
                    if is_separator_run(text)
                        || is_type_label(text)
                        || parse_duration_secs(text).is_some()
                        || parse_year(text).is_some()
                        || album_name == Some(text)
                        || lower.contains("views")
                        || lower.contains("plays")
                        || lower.contains("subscribers")
                    {
                        continue;
                    }
                    artists.push(ArtistRef {
                        id: None,
                        name: text.to_owned(),
                    });
                    break;
                }
            }
        }

        let video_type = extract_video_type(renderer);
        let is_video = matches!(
            video_type,
            Some("MUSIC_VIDEO_TYPE_OMV") | Some("MUSIC_VIDEO_TYPE_UGC")
        );
        let playlist_id = renderer
                .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/playlistId")
                .or_else(|| {
                    first_col_runs
                        .and_then(|runs| runs.first())
                        .and_then(|r| r.pointer("/navigationEndpoint/watchEndpoint/playlistId"))
                })
                .and_then(Value::as_str)
                .map(str::to_owned);
        let set_video_id = renderer
            .pointer("/playlistItemData/playlistSetVideoId")
            .and_then(Value::as_str)
            .map(str::to_owned);

        return Some(CatalogItem::Song(Track {
            video_id: vid.to_owned(),
            title,
            artists,
            album,
            duration_secs,
            thumbnail_url: thumbnail,
            explicit,
            is_video,
            set_video_id,
            playlist_id,
        }));
    }

    if let Some(browse_id) = nav_browse_id {
        if page_type == Some("MUSIC_PAGE_TYPE_ARTIST")
            || page_type == Some("MUSIC_PAGE_TYPE_USER_CHANNEL")
            || browse_id.starts_with("UC")
        {
            let subscribers = second_runs.and_then(|runs| {
                runs.iter()
                    .filter_map(|r| r.get("text").and_then(Value::as_str))
                    .map(str::trim)
                    .find(|t| !is_separator_run(t) && !is_type_label(t))
                    .map(str::to_owned)
            });
            return Some(CatalogItem::Artist(ArtistSummary {
                browse_id: browse_id.to_owned(),
                name: title,
                subscribers,
                thumbnail_url: thumbnail,
                radio_playlist_id: None,
                shuffle_playlist_id: None,
            }));
        }

        if page_type == Some("MUSIC_PAGE_TYPE_ALBUM") || browse_id.starts_with("MPREb_") {
            let mut artists = Vec::new();
            let mut year = None;
            if let Some(runs) = second_runs {
                for run in runs {
                    let text = match run.get("text").and_then(Value::as_str) {
                        Some(t) => t.trim(),
                        None => continue,
                    };
                    if is_separator_run(text) || is_type_label(text) {
                        continue;
                    }
                    if let Some(y) = parse_year(text) {
                        year = Some(y);
                        continue;
                    }
                    let artist_id = run
                        .pointer("/navigationEndpoint/browseEndpoint/browseId")
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    artists.push(ArtistRef {
                        id: artist_id,
                        name: text.to_owned(),
                    });
                }
            }
            let playlist_id = renderer
                .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId")
                .and_then(Value::as_str)
                .map(str::to_owned);
            return Some(CatalogItem::Album(AlbumSummary {
                browse_id: browse_id.to_owned(),
                playlist_id,
                title,
                artists,
                year,
                thumbnail_url: thumbnail,
                explicit,
            }));
        }

        if page_type == Some("MUSIC_PAGE_TYPE_PLAYLIST")
            || browse_id.starts_with("VL")
            || browse_id.starts_with("PL")
            || browse_id.starts_with("RDCLAK")
        {
            let clean_id = browse_id.strip_prefix("VL").unwrap_or(browse_id).to_owned();
            let mut author = None;
            let mut song_count = None;
            if let Some(runs) = second_runs {
                for run in runs {
                    let text = match run.get("text").and_then(Value::as_str) {
                        Some(t) => t.trim(),
                        None => continue,
                    };
                    if is_separator_run(text) || is_type_label(text) {
                        continue;
                    }
                    if text.to_ascii_lowercase().contains("song")
                        || text.to_ascii_lowercase().contains("track")
                        || text.to_ascii_lowercase().contains("view")
                    {
                        song_count = Some(text.to_owned());
                    } else if author.is_none() {
                        author = Some(text.to_owned());
                    }
                }
            }
            return Some(CatalogItem::Playlist(PlaylistSummary {
                id: clean_id,
                title,
                author,
                song_count,
                thumbnail_url: thumbnail,
            }));
        }
    }

    None
}

pub(crate) fn parse_two_row_item(renderer: &Value) -> Option<CatalogItem> {
    let title = runs_text(renderer.get("title"))?;
    let thumbnail = extract_thumbnail(renderer.get("thumbnailRenderer"));
    let explicit = has_explicit_badge(renderer);
    let subtitle_runs = renderer.pointer("/subtitle/runs").and_then(Value::as_array);

    if let Some(watch_ep) = renderer.pointer("/navigationEndpoint/watchEndpoint") {
        let video_id = watch_ep.get("videoId").and_then(Value::as_str)?;
        let playlist_id = watch_ep
            .get("playlistId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut artists = Vec::new();
        let mut album = None;
        if let Some(runs) = subtitle_runs {
            for run in runs {
                let text = match run.get("text").and_then(Value::as_str) {
                    Some(t) => t.trim(),
                    None => continue,
                };
                if is_separator_run(text) || is_type_label(text) {
                    continue;
                }
                if let Some(b_ep) = run.pointer("/navigationEndpoint/browseEndpoint") {
                    let b_id = b_ep.get("browseId").and_then(Value::as_str).unwrap_or("");
                    let b_type = extract_browse_page_type(Some(b_ep));
                    if b_type == Some("MUSIC_PAGE_TYPE_ALBUM") || b_id.starts_with("MPREb_") {
                        album = Some(AlbumRef {
                            id: b_id.to_owned(),
                            name: text.to_owned(),
                        });
                    } else {
                        artists.push(ArtistRef {
                            id: (!b_id.is_empty()).then(|| b_id.to_owned()),
                            name: text.to_owned(),
                        });
                    }
                } else if !text.to_ascii_lowercase().contains("views")
                    && !text.to_ascii_lowercase().contains("plays")
                {
                    artists.push(ArtistRef {
                        id: None,
                        name: text.to_owned(),
                    });
                }
            }
        }
        let video_type = watch_ep
            .pointer("/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
            .and_then(Value::as_str);
        let is_video = matches!(
            video_type,
            Some("MUSIC_VIDEO_TYPE_OMV") | Some("MUSIC_VIDEO_TYPE_UGC")
        );
        return Some(CatalogItem::Song(Track {
            video_id: video_id.to_owned(),
            title,
            artists,
            album,
            duration_secs: None,
            thumbnail_url: thumbnail,
            explicit,
            is_video,
            set_video_id: None,
            playlist_id,
        }));
    }

    if let Some(watch_pl) = renderer.pointer("/navigationEndpoint/watchPlaylistEndpoint") {
        let playlist_id = watch_pl.get("playlistId").and_then(Value::as_str)?;
        let author = runs_text(renderer.get("subtitle"));
        return Some(CatalogItem::Playlist(PlaylistSummary {
            id: playlist_id.to_owned(),
            title,
            author,
            song_count: None,
            thumbnail_url: thumbnail,
        }));
    }

    let browse_ep = renderer.pointer("/navigationEndpoint/browseEndpoint")?;
    let browse_id = browse_ep.get("browseId").and_then(Value::as_str)?;
    let page_type = extract_browse_page_type(Some(browse_ep));

    if page_type == Some("MUSIC_PAGE_TYPE_ARTIST")
        || page_type == Some("MUSIC_PAGE_TYPE_USER_CHANNEL")
        || browse_id.starts_with("UC")
    {
        let subscribers = runs_text(renderer.get("subtitle"));
        return Some(CatalogItem::Artist(ArtistSummary {
            browse_id: browse_id.to_owned(),
            name: title,
            subscribers,
            thumbnail_url: thumbnail,
            radio_playlist_id: None,
            shuffle_playlist_id: None,
        }));
    }

    if page_type == Some("MUSIC_PAGE_TYPE_ALBUM") || browse_id.starts_with("MPREb_") {
        let mut artists = Vec::new();
        let mut year = None;
        if let Some(runs) = subtitle_runs {
            for run in runs {
                let text = match run.get("text").and_then(Value::as_str) {
                    Some(t) => t.trim(),
                    None => continue,
                };
                if is_separator_run(text) || is_type_label(text) {
                    continue;
                }
                if let Some(y) = parse_year(text) {
                    year = Some(y);
                    continue;
                }
                let artist_id = run
                    .pointer("/navigationEndpoint/browseEndpoint/browseId")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                artists.push(ArtistRef {
                    id: artist_id,
                    name: text.to_owned(),
                });
            }
        }
        let playlist_id = renderer
            .pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        return Some(CatalogItem::Album(AlbumSummary {
            browse_id: browse_id.to_owned(),
            playlist_id,
            title,
            artists,
            year,
            thumbnail_url: thumbnail,
            explicit,
        }));
    }

    let clean_id = browse_id.strip_prefix("VL").unwrap_or(browse_id).to_owned();
    let author = runs_text(renderer.get("subtitle"));
    Some(CatalogItem::Playlist(PlaylistSummary {
        id: clean_id,
        title,
        author,
        song_count: None,
        thumbnail_url: thumbnail,
    }))
}

fn parse_card_shelf(card: &Value) -> Option<ShelfSection> {
    let title = runs_text(card.pointer("/header/musicCardShelfHeaderBasicRenderer/title"))
        .unwrap_or_else(|| String::from("Top result"));
    let mut items = Vec::new();

    let mut card_artist: Option<ArtistRef> = None;

    if let Some(top_title) = runs_text(card.get("title")) {
        let thumbnail = extract_thumbnail(card.get("thumbnail"));
        let explicit = has_explicit_badge(card);
        let subtitle_runs = card.pointer("/subtitle/runs").and_then(Value::as_array);
        if let Some(vid) = card
            .pointer("/onTap/watchEndpoint/videoId")
            .and_then(Value::as_str)
        {
            let mut artists = Vec::new();
            let mut duration_secs = None;
            if let Some(runs) = subtitle_runs {
                for run in runs {
                    let text = match run.get("text").and_then(Value::as_str) {
                        Some(t) => t.trim(),
                        None => continue,
                    };
                    if is_separator_run(text) || is_type_label(text) {
                        continue;
                    }
                    if let Some(d) = parse_duration_secs(text) {
                        duration_secs = Some(d);
                        continue;
                    }
                    let id = run
                        .pointer("/navigationEndpoint/browseEndpoint/browseId")
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    artists.push(ArtistRef {
                        id,
                        name: text.to_owned(),
                    });
                }
            }
            card_artist = artists.first().cloned();
            items.push(CatalogItem::Song(Track {
                video_id: vid.to_owned(),
                title: top_title,
                artists,
                album: None,
                duration_secs,
                thumbnail_url: thumbnail,
                explicit,
                is_video: false,
                set_video_id: None,
                playlist_id: card
                    .pointer("/onTap/watchEndpoint/playlistId")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            }));
        } else if let Some(b_ep) = card.pointer("/onTap/browseEndpoint")
            && let Some(browse_id) = b_ep.get("browseId").and_then(Value::as_str)
        {
            let page_type = extract_browse_page_type(Some(b_ep));
            if page_type == Some("MUSIC_PAGE_TYPE_ARTIST") || browse_id.starts_with("UC") {
                card_artist = Some(ArtistRef {
                    id: Some(browse_id.to_owned()),
                    name: top_title.clone(),
                });
                items.push(CatalogItem::Artist(ArtistSummary {
                    browse_id: browse_id.to_owned(),
                    name: top_title,
                    subscribers: runs_text(card.get("subtitle")),
                    thumbnail_url: thumbnail,
                    radio_playlist_id: None,
                    shuffle_playlist_id: None,
                }));
            } else if page_type == Some("MUSIC_PAGE_TYPE_ALBUM") || browse_id.starts_with("MPREb_")
            {
                items.push(CatalogItem::Album(AlbumSummary {
                    browse_id: browse_id.to_owned(),
                    playlist_id: None,
                    title: top_title,
                    artists: Vec::new(),
                    year: None,
                    thumbnail_url: thumbnail,
                    explicit,
                }));
            } else {
                items.push(CatalogItem::Playlist(PlaylistSummary {
                    id: browse_id.strip_prefix("VL").unwrap_or(browse_id).to_owned(),
                    title: top_title,
                    author: runs_text(card.get("subtitle")),
                    song_count: None,
                    thumbnail_url: thumbnail,
                }));
            }
        }
    }

    if let Some(contents) = card.get("contents").and_then(Value::as_array) {
        for content in contents {
            if let Some(r) = content.get("musicResponsiveListItemRenderer")
                && let Some(mut item) = parse_responsive_list_item(r)
            {
                if let Some(artist) = &card_artist {
                    match &mut item {
                        CatalogItem::Song(track) if track.artists.is_empty() => {
                            track.artists.push(artist.clone());
                        }
                        CatalogItem::Album(album) if album.artists.is_empty() => {
                            album.artists.push(artist.clone());
                        }
                        _ => {}
                    }
                }
                items.push(item);
            }
        }
    }

    if items.is_empty() {
        None
    } else {
        Some(ShelfSection {
            title,
            strapline: None,
            items,
            browse_id: None,
            params: None,
        })
    }
}

pub(crate) fn parse_section_content(content: &Value) -> Option<ShelfSection> {
    if let Some(carousel) = content.get("musicCarouselShelfRenderer") {
        let header = carousel.pointer("/header/musicCarouselShelfBasicHeaderRenderer");
        let title = runs_text(header.and_then(|h| h.get("title")))?;
        let strapline = runs_text(header.and_then(|h| h.get("strapline")));
        let more_ep = header
            .and_then(|h| {
                h.pointer("/moreContentButton/buttonRenderer/navigationEndpoint/browseEndpoint")
            })
            .or_else(|| {
                header.and_then(|h| h.pointer("/title/runs/0/navigationEndpoint/browseEndpoint"))
            });
        let browse_id = more_ep
            .and_then(|e| e.get("browseId"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let params = more_ep
            .and_then(|e| e.get("params"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut items = Vec::new();
        if let Some(arr) = carousel.get("contents").and_then(Value::as_array) {
            for entry in arr {
                if let Some(r) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(item) = parse_two_row_item(r) {
                        items.push(item);
                    }
                } else if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                    && let Some(item) = parse_responsive_list_item(r)
                {
                    items.push(item);
                }
            }
        }
        if !items.is_empty() {
            return Some(ShelfSection {
                title,
                strapline,
                items,
                browse_id,
                params,
            });
        }
    }

    if let Some(shelf) = content.get("musicShelfRenderer") {
        let title = runs_text(shelf.get("title")).unwrap_or_else(|| String::from("Songs"));
        let bottom_ep = shelf.pointer("/bottomEndpoint/browseEndpoint");
        let browse_id = bottom_ep
            .and_then(|e| e.get("browseId"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let params = bottom_ep
            .and_then(|e| e.get("params"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut items = Vec::new();
        if let Some(arr) = shelf.get("contents").and_then(Value::as_array) {
            for entry in arr {
                if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                    && let Some(item) = parse_responsive_list_item(r)
                {
                    items.push(item);
                }
            }
        }
        if !items.is_empty() {
            return Some(ShelfSection {
                title,
                strapline: None,
                items,
                browse_id,
                params,
            });
        }
    }

    if let Some(grid) = content.get("gridRenderer") {
        let title = runs_text(grid.pointer("/header/gridHeaderRenderer/title"))
            .unwrap_or_else(|| String::from("Featured"));
        let mut items = Vec::new();
        if let Some(arr) = grid.get("items").and_then(Value::as_array) {
            for entry in arr {
                if let Some(r) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(item) = parse_two_row_item(r) {
                        items.push(item);
                    }
                } else if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                    && let Some(item) = parse_responsive_list_item(r)
                {
                    items.push(item);
                }
            }
        }
        if !items.is_empty() {
            return Some(ShelfSection {
                title,
                strapline: None,
                items,
                browse_id: None,
                params: None,
            });
        }
    }

    if let Some(card) = content.get("musicCardShelfRenderer") {
        return parse_card_shelf(card);
    }

    None
}

pub(crate) fn parse_home_feed(root: &Value) -> HomeFeed {
    if let Some(cont) = root.pointer("/continuationContents/sectionListContinuation") {
        let sections = cont
            .get("contents")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_section_content).collect())
            .unwrap_or_default();
        let continuation = extract_continuation_from_array(cont.get("continuations"));
        return HomeFeed {
            chips: Vec::new(),
            sections,
            continuation,
            background_url: None,
        };
    }

    let section_list = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer")
        .or_else(|| root.pointer("/contents/sectionListRenderer"));

    let mut chips = Vec::new();
    if let Some(chip_arr) = section_list
        .and_then(|s| s.pointer("/header/chipCloudRenderer/chips"))
        .and_then(Value::as_array)
    {
        for chip in chip_arr {
            if let Some(r) = chip.get("chipCloudChipRenderer")
                && let (Some(title), Some(browse_id)) = (
                    runs_text(r.get("text")),
                    r.pointer("/navigationEndpoint/browseEndpoint/browseId")
                        .and_then(Value::as_str),
                )
            {
                let params = r
                    .pointer("/navigationEndpoint/browseEndpoint/params")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                chips.push(HomeChip {
                    title,
                    browse_id: browse_id.to_owned(),
                    params,
                });
            }
        }
    }

    let sections = section_list
        .and_then(|s| s.get("contents"))
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(parse_section_content).collect())
        .unwrap_or_default();

    let continuation =
        extract_continuation_from_array(section_list.and_then(|s| s.get("continuations")));
    let background_url = extract_thumbnail(root.get("background"));

    HomeFeed {
        chips,
        sections,
        continuation,
        background_url,
    }
}

pub(crate) fn parse_explore_feed(root: &Value, charts: Vec<ShelfSection>) -> ExploreFeed {
    let contents = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array);

    let mut new_releases = Vec::new();
    let mut moods = Vec::new();
    let mut sections = Vec::new();

    if let Some(arr) = contents {
        for content in arr {
            if let Some(carousel) = content.get("musicCarouselShelfRenderer") {
                let more_id = carousel
                    .pointer("/header/musicCarouselShelfBasicHeaderRenderer/moreContentButton/buttonRenderer/navigationEndpoint/browseEndpoint/browseId")
                    .and_then(Value::as_str);

                if let Some(entries) = carousel.get("contents").and_then(Value::as_array) {
                    let mut found_moods = false;
                    for entry in entries {
                        if let Some(nav_btn) = entry.get("musicNavigationButtonRenderer")
                            && let (Some(title), Some(browse_id)) = (
                                runs_text(nav_btn.get("buttonText")),
                                nav_btn
                                    .pointer("/clickCommand/browseEndpoint/browseId")
                                    .and_then(Value::as_str),
                            )
                        {
                            let params = nav_btn
                                .pointer("/clickCommand/browseEndpoint/params")
                                .and_then(Value::as_str)
                                .map(str::to_owned);
                            let color = nav_btn
                                .pointer("/solid/leftStripeColor")
                                .and_then(Value::as_u64)
                                .map(|c| c as u32);
                            moods.push(MoodCategory {
                                title,
                                browse_id: browse_id.to_owned(),
                                params,
                                color,
                            });
                            found_moods = true;
                        }
                    }
                    if found_moods {
                        continue;
                    }
                }

                if more_id == Some("FEmusic_new_releases_albums")
                    && let Some(entries) = carousel.get("contents").and_then(Value::as_array)
                {
                    for entry in entries {
                        if let Some(r) = entry.get("musicTwoRowItemRenderer")
                            && let Some(CatalogItem::Album(album)) = parse_two_row_item(r)
                        {
                            new_releases.push(album);
                        }
                    }
                }
            }

            if let Some(section) = parse_section_content(content) {
                sections.push(section);
            }
        }
    }

    ExploreFeed {
        new_releases,
        moods,
        charts,
        sections,
    }
}

pub(crate) fn parse_charts_sections(root: &Value) -> Vec<ShelfSection> {
    root.pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(parse_section_content).collect())
        .unwrap_or_default()
}

pub(crate) fn parse_search_summary(root: &Value) -> SearchSummary {
    let contents = root
        .pointer("/contents/tabbedSearchResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array);
    let mut sections = Vec::new();
    if let Some(arr) = contents {
        for content in arr {
            if let Some(section) = parse_section_content(content) {
                sections.push(section);
            }
        }
    }
    SearchSummary { sections }
}

pub(crate) fn parse_search_page(root: &Value) -> SearchPage {
    if let Some(cont) = root.pointer("/continuationContents/musicShelfContinuation") {
        let items = cont
            .get("contents")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|entry| entry.get("musicResponsiveListItemRenderer"))
                    .filter_map(parse_responsive_list_item)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let continuation = if items.is_empty() {
            None
        } else {
            extract_continuation_from_array(cont.get("continuations"))
        };
        return SearchPage {
            items,
            continuation,
        };
    }

    let contents = root
        .pointer("/contents/tabbedSearchResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array);

    let mut items = Vec::new();
    let mut continuation = None;
    if let Some(arr) = contents {
        for content in arr {
            if let Some(shelf) = content.get("musicShelfRenderer") {
                if let Some(entries) = shelf.get("contents").and_then(Value::as_array) {
                    for entry in entries {
                        if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                            && let Some(item) = parse_responsive_list_item(r)
                        {
                            items.push(item);
                        }
                    }
                }
                if continuation.is_none() {
                    continuation = extract_continuation_from_array(shelf.get("continuations"));
                }
            }
        }
    }

    SearchPage {
        items,
        continuation,
    }
}

pub(crate) fn parse_search_suggestions(root: &Value) -> SearchSuggestions {
    let mut queries = Vec::new();
    let mut items = Vec::new();

    if let Some(sections) = root.get("contents").and_then(Value::as_array) {
        for section in sections {
            if let Some(entries) = section
                .pointer("/searchSuggestionsSectionRenderer/contents")
                .and_then(Value::as_array)
            {
                for entry in entries {
                    if let Some(q) =
                        runs_text(entry.pointer("/searchSuggestionRenderer/suggestion"))
                    {
                        queries.push(q);
                    } else if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                        && let Some(item) = parse_responsive_list_item(r)
                    {
                        items.push(item);
                    }
                }
            }
        }
    }

    SearchSuggestions { queries, items }
}

pub(crate) fn parse_artist_page(root: &Value, browse_id: &str) -> ArtistPage {
    let immersive = root.pointer("/header/musicImmersiveHeaderRenderer");
    let visual = root.pointer("/header/musicVisualHeaderRenderer");
    let basic = root.pointer("/header/musicHeaderRenderer");
    let detail = root.pointer("/header/musicDetailHeaderRenderer");

    let name = runs_text(immersive.and_then(|h| h.get("title")))
        .or_else(|| runs_text(visual.and_then(|h| h.get("title"))))
        .or_else(|| runs_text(basic.and_then(|h| h.get("title"))))
        .or_else(|| runs_text(detail.and_then(|h| h.get("title"))))
        .unwrap_or_default();

    let thumbnail_url = extract_thumbnail(immersive.and_then(|h| h.get("thumbnail")))
        .or_else(|| extract_thumbnail(visual.and_then(|h| h.get("foregroundThumbnail"))))
        .or_else(|| extract_thumbnail(visual.and_then(|h| h.get("thumbnail"))))
        .or_else(|| extract_thumbnail(detail.and_then(|h| h.get("thumbnail"))));

    let subscribers = runs_text(immersive.and_then(|h| {
        h.pointer("/subscriptionButton2/subscribeButtonRenderer/subscriberCountWithSubscribeText")
    }))
    .or_else(|| {
        runs_text(immersive.and_then(|h| {
            h.pointer("/subscriptionButton/subscribeButtonRenderer/longSubscriberCountText")
        }))
    })
    .or_else(|| {
        runs_text(immersive.and_then(|h| {
            h.pointer("/subscriptionButton/subscribeButtonRenderer/shortSubscriberCountText")
        }))
    });

    let monthly_listeners = runs_text(immersive.and_then(|h| h.get("monthlyListenerCount")));

    let radio_playlist_id = immersive
        .and_then(|h| {
            h.pointer(
                "/startRadioButton/buttonRenderer/navigationEndpoint/watchEndpoint/playlistId",
            )
        })
        .and_then(Value::as_str)
        .map(str::to_owned);

    let shuffle_playlist_id = immersive
        .and_then(|h| {
            h.pointer("/playButton/buttonRenderer/navigationEndpoint/watchEndpoint/playlistId")
        })
        .and_then(Value::as_str)
        .map(str::to_owned);

    let tab_contents = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array);

    let mut description = runs_text(immersive.and_then(|h| h.get("description")));
    let mut sections = Vec::new();
    let mut top_songs = Vec::new();
    let mut latest_release = None;

    if let Some(arr) = tab_contents {
        for content in arr {
            if description.is_none()
                && let Some(desc) =
                    runs_text(content.pointer("/musicDescriptionShelfRenderer/description"))
            {
                description = Some(desc);
            }
            if let Some(section) = parse_section_content(content) {
                if top_songs.is_empty()
                    && (section.title.eq_ignore_ascii_case("songs")
                        || section.title.to_ascii_lowercase().contains("top songs"))
                {
                    for item in &section.items {
                        if let CatalogItem::Song(track) = item {
                            top_songs.push(track.clone());
                        }
                    }
                }
                if latest_release.is_none() {
                    let lower = section.title.to_ascii_lowercase();
                    if lower.contains("album")
                        || lower.contains("single")
                        || lower.contains("release")
                    {
                        for item in &section.items {
                            if let CatalogItem::Album(album) = item {
                                latest_release = Some(album.clone());
                                break;
                            }
                        }
                    }
                }
                sections.push(section);
            }
        }
    }

    if top_songs.is_empty() {
        for section in &sections {
            for item in &section.items {
                if let CatalogItem::Song(track) = item {
                    top_songs.push(track.clone());
                }
            }
            if !top_songs.is_empty() {
                break;
            }
        }
    }

    ArtistPage {
        browse_id: browse_id.to_owned(),
        name,
        description,
        subscribers,
        monthly_listeners,
        thumbnail_url,
        radio_playlist_id,
        shuffle_playlist_id,
        top_songs,
        latest_release,
        sections,
    }
}

fn collect_browse_sections<'a>(root: &'a Value) -> Vec<&'a Value> {
    let mut out = Vec::new();
    let push_arr = |arr: Option<&'a Vec<Value>>, out: &mut Vec<&'a Value>| {
        if let Some(items) = arr {
            out.extend(items.iter());
        }
    };
    if let Some(tabs) = root
        .pointer("/contents/twoColumnBrowseResultsRenderer/tabs")
        .and_then(Value::as_array)
    {
        for tab in tabs {
            push_arr(
                tab.pointer("/tabRenderer/content/sectionListRenderer/contents")
                    .and_then(Value::as_array),
                &mut out,
            );
        }
    }
    if let Some(tabs) = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs")
        .and_then(Value::as_array)
    {
        for tab in tabs {
            push_arr(
                tab.pointer("/tabRenderer/content/sectionListRenderer/contents")
                    .and_then(Value::as_array),
                &mut out,
            );
        }
    }
    push_arr(
        root.pointer("/contents/twoColumnBrowseResultsRenderer/secondaryContents/sectionListRenderer/contents")
            .and_then(Value::as_array),
        &mut out,
    );
    push_arr(
        root.pointer("/contents/sectionListRenderer/contents")
            .and_then(Value::as_array),
        &mut out,
    );
    push_arr(
        root.pointer("/continuationContents/sectionListContinuation/contents")
            .and_then(Value::as_array),
        &mut out,
    );
    out
}

pub(crate) fn parse_album_page(root: &Value, browse_id: &str) -> AlbumPage {
    let sections = collect_browse_sections(root);
    let responsive = sections
        .iter()
        .find_map(|s| s.get("musicResponsiveHeaderRenderer"))
        .or_else(|| root.pointer("/header/musicResponsiveHeaderRenderer"))
        .or_else(|| {
            root.pointer(
                "/header/musicEditablePlaylistDetailHeaderRenderer/header/musicResponsiveHeaderRenderer",
            )
        });
    let detail = root
        .pointer("/header/musicDetailHeaderRenderer")
        .or_else(|| {
            root.pointer(
                "/header/musicEditablePlaylistDetailHeaderRenderer/header/musicDetailHeaderRenderer",
            )
        });

    let title = runs_text(responsive.and_then(|h| h.get("title")))
        .or_else(|| runs_text(detail.and_then(|h| h.get("title"))))
        .unwrap_or_default();

    let thumbnail_url = extract_thumbnail(responsive.and_then(|h| h.get("thumbnail")))
        .or_else(|| extract_thumbnail(detail.and_then(|h| h.get("thumbnail"))))
        .or_else(|| extract_thumbnail(root.get("background")));

    let mut artists = Vec::new();
    let artist_runs = responsive
        .and_then(|h| h.pointer("/straplineTextOne/runs"))
        .or_else(|| detail.and_then(|h| h.pointer("/subtitle/runs")))
        .and_then(Value::as_array);
    if let Some(runs) = artist_runs {
        for run in runs {
            let text = match run.get("text").and_then(Value::as_str) {
                Some(t) => t.trim(),
                None => continue,
            };
            if is_separator_run(text) || is_type_label(text) || parse_year(text).is_some() {
                continue;
            }
            let id = run
                .pointer("/navigationEndpoint/browseEndpoint/browseId")
                .and_then(Value::as_str)
                .map(str::to_owned);
            artists.push(ArtistRef {
                id,
                name: text.to_owned(),
            });
        }
    }

    let year = responsive
        .and_then(|h| h.pointer("/subtitle/runs"))
        .or_else(|| detail.and_then(|h| h.pointer("/subtitle/runs")))
        .and_then(Value::as_array)
        .and_then(|runs| {
            runs.iter()
                .filter_map(|r| r.get("text").and_then(Value::as_str))
                .find_map(parse_year)
        });

    let playlist_id = sections
        .iter()
        .find_map(|s| s.pointer("/musicPlaylistShelfRenderer/playlistId").and_then(Value::as_str))
        .or_else(|| {
            responsive
                .and_then(|h| h.get("buttons"))
                .and_then(Value::as_array)
                .and_then(|btns| {
                    btns.iter().find_map(|b| {
                        b.pointer("/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId")
                            .or_else(|| {
                                b.pointer("/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/playlistId")
                            })
                            .and_then(Value::as_str)
                    })
                })
        })
        .map(str::to_owned);

    let description = sections
        .iter()
        .find_map(|s| runs_text(s.pointer("/musicDescriptionShelfRenderer/description")))
        .or_else(|| runs_text(responsive.and_then(|h| h.get("description"))))
        .or_else(|| runs_text(detail.and_then(|h| h.get("description"))));

    let album = AlbumSummary {
        browse_id: browse_id.to_owned(),
        playlist_id,
        title: title.clone(),
        artists: artists.clone(),
        year,
        thumbnail_url: thumbnail_url.clone(),
        explicit: false,
    };

    let mut songs = Vec::new();
    let mut other_versions = Vec::new();
    for section in &sections {
        let shelf_contents = section
            .pointer("/musicPlaylistShelfRenderer/contents")
            .or_else(|| section.pointer("/musicShelfRenderer/contents"))
            .and_then(Value::as_array);
        if let Some(entries) = shelf_contents {
            for entry in entries {
                if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                    && let Some(CatalogItem::Song(mut track)) = parse_responsive_list_item(r)
                {
                    if track.artists.is_empty() {
                        track.artists = artists.clone();
                    }
                    if track.thumbnail_url.is_none() {
                        track.thumbnail_url = thumbnail_url.clone();
                    }
                    if track.album.is_none() {
                        track.album = Some(AlbumRef {
                            id: browse_id.to_owned(),
                            name: title.clone(),
                        });
                    }
                    songs.push(track);
                }
            }
        }
        if let Some(carousel) = section.get("musicCarouselShelfRenderer") {
            let header_title =
                runs_text(carousel.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title"))
                    .unwrap_or_default()
                    .to_ascii_lowercase();
            if (header_title.contains("version") || header_title.contains("more from"))
                && let Some(entries) = carousel.get("contents").and_then(Value::as_array)
            {
                for entry in entries {
                    if let Some(r) = entry.get("musicTwoRowItemRenderer")
                        && let Some(CatalogItem::Album(a)) = parse_two_row_item(r)
                    {
                        other_versions.push(a);
                    }
                }
            }
        }
    }

    AlbumPage {
        album,
        description,
        songs,
        other_versions,
    }
}

pub(crate) fn parse_playlist_page(root: &Value, playlist_id: &str) -> PlaylistPage {
    let sections = collect_browse_sections(root);
    let header = sections
        .iter()
        .find_map(|s| {
            s.get("musicResponsiveHeaderRenderer").or_else(|| {
                s.pointer("/musicEditablePlaylistDetailHeaderRenderer/header/musicResponsiveHeaderRenderer")
            })
        })
        .or_else(|| root.pointer("/header/musicResponsiveHeaderRenderer"))
        .or_else(|| root.pointer("/header/musicDetailHeaderRenderer"));

    let title = runs_text(header.and_then(|h| h.get("title"))).unwrap_or_default();
    let author = runs_text(header.and_then(|h| h.get("straplineTextOne")));
    let song_count = runs_text(header.and_then(|h| h.get("secondSubtitle")));
    let thumbnail_url = extract_thumbnail(header.and_then(|h| h.get("thumbnail")));

    let mut songs = Vec::new();
    let mut continuation = None;
    let mut related = Vec::new();

    let push_song_entries =
        |entries: &[Value], songs: &mut Vec<Track>, cont: &mut Option<String>| {
            for entry in entries {
                if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                    && let Some(CatalogItem::Song(track)) = parse_responsive_list_item(r)
                {
                    songs.push(track);
                }
            }
            if cont.is_none() {
                *cont = extract_continuation_from_items(Some(entries));
            }
        };

    if let Some(entries) = root
        .pointer("/continuationContents/musicPlaylistShelfContinuation/contents")
        .and_then(Value::as_array)
    {
        push_song_entries(entries, &mut songs, &mut continuation);
        if continuation.is_none() {
            continuation = extract_continuation_from_array(
                root.pointer("/continuationContents/musicPlaylistShelfContinuation/continuations"),
            );
        }
    }

    if let Some(actions) = root
        .get("onResponseReceivedActions")
        .and_then(Value::as_array)
    {
        for action in actions {
            if let Some(entries) = action
                .pointer("/appendContinuationItemsAction/continuationItems")
                .and_then(Value::as_array)
            {
                push_song_entries(entries, &mut songs, &mut continuation);
            }
        }
    }

    for section in &sections {
        if let Some(shelf) = section.get("musicPlaylistShelfRenderer") {
            if let Some(entries) = shelf.get("contents").and_then(Value::as_array) {
                push_song_entries(entries, &mut songs, &mut continuation);
            }
            if continuation.is_none() {
                continuation = extract_continuation_from_array(shelf.get("continuations"));
            }
        } else if let Some(carousel) = section.get("musicCarouselShelfRenderer")
            && let Some(entries) = carousel.get("contents").and_then(Value::as_array)
        {
            for entry in entries {
                if let Some(r) = entry.get("musicTwoRowItemRenderer")
                    && let Some(item) = parse_two_row_item(r)
                {
                    related.push(item);
                }
            }
        }
    }

    PlaylistPage {
        playlist: PlaylistSummary {
            id: playlist_id
                .strip_prefix("VL")
                .unwrap_or(playlist_id)
                .to_owned(),
            title,
            author,
            song_count,
            thumbnail_url,
        },
        songs,
        continuation,
        related,
    }
}

fn parse_playlist_panel_video(renderer: &Value) -> Option<(Track, bool)> {
    let video_id = renderer.get("videoId").and_then(Value::as_str)?;
    let title = runs_text(renderer.get("title"))?;
    let selected = renderer
        .get("selected")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let duration_secs = runs_text(renderer.get("lengthText")).and_then(|t| parse_duration_secs(&t));
    let thumbnail_url = extract_thumbnail(renderer.get("thumbnail"));
    let explicit = has_explicit_badge(renderer);
    let playlist_id = renderer
        .pointer("/navigationEndpoint/watchEndpoint/playlistId")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let set_video_id = renderer
        .get("playlistSetVideoId")
        .and_then(Value::as_str)
        .map(str::to_owned);

    let mut artists = Vec::new();
    let mut album = None;
    if let Some(runs) = renderer
        .pointer("/longBylineText/runs")
        .or_else(|| renderer.pointer("/shortBylineText/runs"))
        .and_then(Value::as_array)
    {
        for run in runs {
            let text = match run.get("text").and_then(Value::as_str) {
                Some(t) => t.trim(),
                None => continue,
            };
            if is_separator_run(text) || parse_year(text).is_some() {
                continue;
            }
            if let Some(b_ep) = run.pointer("/navigationEndpoint/browseEndpoint") {
                let b_id = b_ep.get("browseId").and_then(Value::as_str).unwrap_or("");
                let b_type = extract_browse_page_type(Some(b_ep));
                if b_type == Some("MUSIC_PAGE_TYPE_ALBUM") || b_id.starts_with("MPREb_") {
                    album = Some(AlbumRef {
                        id: b_id.to_owned(),
                        name: text.to_owned(),
                    });
                } else {
                    artists.push(ArtistRef {
                        id: (!b_id.is_empty()).then(|| b_id.to_owned()),
                        name: text.to_owned(),
                    });
                }
            } else if artists.is_empty() {
                artists.push(ArtistRef {
                    id: None,
                    name: text.to_owned(),
                });
            }
        }
    }

    let video_type = renderer
        .pointer("/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        .and_then(Value::as_str);
    let is_video = matches!(
        video_type,
        Some("MUSIC_VIDEO_TYPE_OMV") | Some("MUSIC_VIDEO_TYPE_UGC")
    );

    Some((
        Track {
            video_id: video_id.to_owned(),
            title,
            artists,
            album,
            duration_secs,
            thumbnail_url,
            explicit,
            is_video,
            set_video_id,
            playlist_id,
        },
        selected,
    ))
}

pub(crate) fn parse_next_queue(root: &Value) -> (NextQueuePage, Option<AutomixTarget>) {
    let tabs = root
        .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs")
        .and_then(Value::as_array);
    let first_tab = tabs.and_then(|t| t.first());
    let tab_page = |page_type: &str, position: usize| {
        let endpoint = |tab: &Value| tab.pointer("/tabRenderer/endpoint/browseEndpoint").cloned();
        let typed = tabs.into_iter().flatten().filter_map(endpoint).find(|endpoint| {
            endpoint
                .pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
                .and_then(Value::as_str)
                == Some(page_type)
        });
        typed
            .or_else(|| tabs.and_then(|t| t.get(position)).and_then(endpoint))
            .and_then(|endpoint| endpoint.get("browseId")?.as_str().map(str::to_owned))
    };
    let lyrics_browse_id = tab_page("MUSIC_PAGE_TYPE_TRACK_LYRICS", 1);
    let related_browse_id = tab_page("MUSIC_PAGE_TYPE_TRACK_RELATED", 2);

    let title = first_tab.and_then(|t| {
        runs_text(t.pointer(
            "/tabRenderer/content/musicQueueRenderer/header/musicQueueHeaderRenderer/subtitle",
        ))
    });

    let panel = root
        .pointer("/continuationContents/playlistPanelContinuation")
        .or_else(|| {
            first_tab.and_then(|t| {
                t.pointer("/tabRenderer/content/musicQueueRenderer/content/playlistPanelRenderer")
            })
        });

    let mut tracks = Vec::new();
    let mut current_index = None;
    let mut automix = None;
    let mut playlist_id = panel
        .and_then(|p| p.get("playlistId"))
        .and_then(Value::as_str)
        .map(str::to_owned);

    if let Some(entries) = panel
        .and_then(|p| p.get("contents"))
        .and_then(Value::as_array)
    {
        for entry in entries {
            if let Some(r) = entry.get("playlistPanelVideoRenderer") {
                if let Some((track, selected)) = parse_playlist_panel_video(r) {
                    if playlist_id.is_none() {
                        playlist_id = track.playlist_id.clone();
                    }
                    if selected {
                        current_index = Some(tracks.len());
                    }
                    tracks.push(track);
                }
            } else if let Some(wp) = entry.pointer(
                "/automixPreviewVideoRenderer/content/automixPlaylistVideoRenderer/navigationEndpoint/watchPlaylistEndpoint",
            ) {
                automix = Some(AutomixTarget {
                    video_id: wp.get("videoId").and_then(Value::as_str).map(str::to_owned),
                    playlist_id: wp
                        .get("playlistId")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    params: wp.get("params").and_then(Value::as_str).map(str::to_owned),
                });
            }
        }
    }

    let continuation = extract_continuation_from_array(panel.and_then(|p| p.get("continuations")));

    (
        NextQueuePage {
            title,
            tracks,
            current_index,
            lyrics_browse_id,
            related_browse_id,
            continuation,
            playlist_id,
        },
        automix,
    )
}

pub(crate) fn parse_browse_lyrics(root: &Value) -> Option<String> {
    let sections = root
        .pointer("/contents/sectionListRenderer/contents")
        .and_then(Value::as_array)?;
    for section in sections {
        if let Some(text) = runs_text(section.pointer("/musicDescriptionShelfRenderer/description"))
        {
            return Some(text);
        }
    }
    None
}

fn decibels_x100(value: &Value) -> Option<i32> {
    value
        .as_f64()
        .filter(|db| db.is_finite())
        .map(|db| (db * 100.0).round() as i32)
}

/// `perceptualLoudnessDb` is absolute (LUFS); `loudnessDb` is relative to YouTube's -14 LUFS target.
pub(crate) fn parse_player_loudness_x100(root: &Value) -> Option<i32> {
    let config = root.pointer("/playerConfig/audioConfig")?;
    config
        .get("loudnessDb")
        .and_then(decibels_x100)
        .or_else(|| {
            config
                .get("perceptualLoudnessDb")
                .and_then(decibels_x100)
                .map(|lufs| lufs + 1400)
        })
}

pub(crate) fn parse_player_audio_candidates(
    root: &Value,
) -> Result<(Vec<RawAudioCandidate>, Option<u64>), String> {
    let status = root
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        .unwrap_or("UNKNOWN");
    if status != "OK" {
        let reason = root
            .pointer("/playabilityStatus/reason")
            .and_then(Value::as_str)
            .unwrap_or(status);
        return Err(format!("{status}: {reason}"));
    }

    let video_duration_ms = root
        .pointer("/videoDetails/lengthSeconds")
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&seconds| seconds > 0)
        .map(|seconds| seconds.saturating_mul(1000));

    let mut candidates = Vec::new();
    let streaming = match root.get("streamingData") {
        Some(s) => s,
        None => return Ok((candidates, video_duration_ms)),
    };

    let adaptive = streaming
        .get("adaptiveFormats")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let progressive = streaming
        .get("formats")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    for format in adaptive.iter().chain(progressive.iter()) {
        let mime_type = match format.get("mimeType").and_then(Value::as_str) {
            Some(m) if m.to_ascii_lowercase().starts_with("audio/") => m,
            _ => continue,
        };
        let url = match format.get("url").and_then(Value::as_str) {
            Some(u) if u.starts_with("https://") || u.starts_with("http://") => u,
            _ => continue,
        };
        let codec = AudioCodec::from_mime_type(mime_type);
        let bitrate_bps = format
            .get("averageBitrate")
            .and_then(Value::as_u64)
            .or_else(|| format.get("bitrate").and_then(Value::as_u64))
            .unwrap_or(0) as u32;
        let sample_rate_hz = format
            .get("audioSampleRate")
            .and_then(|v| {
                v.as_str()
                    .and_then(|s| s.parse::<u32>().ok())
                    .or_else(|| v.as_u64().map(|n| n as u32))
            })
            .unwrap_or(match codec {
                AudioCodec::Opus => 48_000,
                AudioCodec::Aac => 44_100,
                _ => 48_000,
            });
        let channels = format
            .get("audioChannels")
            .and_then(Value::as_u64)
            .unwrap_or(2) as u16;
        let duration_ms = format
            .get("approxDurationMs")
            .and_then(|v| {
                v.as_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .or_else(|| v.as_u64())
            })
            .filter(|&ms| ms > 0)
            .or(video_duration_ms);
        let content_length = format.get("contentLength").and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .or_else(|| v.as_u64())
        });
        candidates.push(RawAudioCandidate {
            url: url.to_owned(),
            itag: format.get("itag").and_then(Value::as_u64).unwrap_or(0) as u32,
            loudness_db_x100: format.get("loudnessDb").and_then(decibels_x100),
            mime_type: mime_type.to_owned(),
            codec,
            bitrate_bps,
            sample_rate_hz,
            channels,
            duration_ms,
            content_length,
        });
    }

    candidates.sort_by(|a, b| {
        let a_mp4 = a.mime_type.to_ascii_lowercase().starts_with("audio/mp4");
        let b_mp4 = b.mime_type.to_ascii_lowercase().starts_with("audio/mp4");
        b_mp4
            .cmp(&a_mp4)
            .then_with(|| b.bitrate_bps.cmp(&a.bitrate_bps))
            .then_with(|| b.sample_rate_hz.cmp(&a.sample_rate_hz))
    });

    Ok((candidates, video_duration_ms))
}

pub(crate) fn parse_playback_tracking_url(root: &Value) -> Option<String> {
    root.pointer("/playbackTracking/videostatsPlaybackUrl/baseUrl")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

pub(crate) fn parse_account_info(root: &Value) -> Option<AccountInfo> {
    let header = root.pointer(
        "/actions/0/openPopupAction/popup/multiPageMenuRenderer/header/activeAccountHeaderRenderer",
    )?;
    let name = runs_text(header.get("accountName"))?;
    let email = runs_text(header.get("email"));
    let handle = runs_text(header.get("channelHandle"));
    let avatar_url = extract_thumbnail(header.get("accountPhoto"));
    let data_sync_id = root
        .pointer("/responseContext/mainAppWebResponseContext/datasyncId")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Some(AccountInfo {
        name,
        email,
        handle,
        avatar_url,
        data_sync_id,
    })
}

pub(crate) fn parse_mood_sections(root: &Value) -> Vec<MoodSection> {
    let contents = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array);
    let mut sections = Vec::new();
    let Some(arr) = contents else {
        return sections;
    };
    for content in arr {
        if let Some(grid) = content.get("gridRenderer") {
            let title = runs_text(grid.pointer("/header/gridHeaderRenderer/title"))
                .unwrap_or_else(|| String::from("Moods and genres"));
            let mut items = Vec::new();
            if let Some(entries) = grid.get("items").and_then(Value::as_array) {
                for entry in entries {
                    if let Some(nav_btn) = entry.get("musicNavigationButtonRenderer")
                        && let (Some(label), Some(browse_id)) = (
                            runs_text(nav_btn.get("buttonText")),
                            nav_btn
                                .pointer("/clickCommand/browseEndpoint/browseId")
                                .and_then(Value::as_str),
                        )
                    {
                        let params = nav_btn
                            .pointer("/clickCommand/browseEndpoint/params")
                            .and_then(Value::as_str)
                            .map(str::to_owned);
                        let color = nav_btn
                            .pointer("/solid/leftStripeColor")
                            .and_then(Value::as_u64)
                            .map(|c| c as u32);
                        items.push(MoodCategory {
                            title: label,
                            browse_id: browse_id.to_owned(),
                            params,
                            color,
                        });
                    }
                }
            }
            if !items.is_empty() {
                sections.push(MoodSection { title, items });
            }
        }
    }
    sections
}

pub(crate) fn parse_library_page(root: &Value, tab_index: usize) -> LibraryPage {
    let mut items = Vec::new();
    let mut continuation = None;

    if let Some(grid_cont) = root.pointer("/continuationContents/gridContinuation") {
        if let Some(entries) = grid_cont.get("items").and_then(Value::as_array) {
            for entry in entries {
                if let Some(r) = entry.get("musicTwoRowItemRenderer")
                    && let Some(item) = parse_two_row_item(r)
                {
                    items.push(item);
                }
            }
        }
        continuation = extract_continuation_from_array(grid_cont.get("continuations"));
        return LibraryPage {
            items,
            continuation,
        };
    }

    if let Some(shelf_cont) = root.pointer("/continuationContents/musicShelfContinuation") {
        if let Some(entries) = shelf_cont.get("contents").and_then(Value::as_array) {
            for entry in entries {
                if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                    && let Some(item) = parse_responsive_list_item(r)
                {
                    items.push(item);
                }
            }
            continuation = extract_continuation_from_items(Some(entries));
        }
        if continuation.is_none() {
            continuation = extract_continuation_from_array(shelf_cont.get("continuations"));
        }
        return LibraryPage {
            items,
            continuation,
        };
    }

    if let Some(section_cont) = root.pointer("/continuationContents/sectionListContinuation") {
        if let Some(entries) = section_cont.get("contents").and_then(Value::as_array) {
            for entry in entries {
                if let Some(section) = parse_section_content(entry) {
                    items.extend(section.items);
                }
            }
        }
        continuation = extract_continuation_from_array(section_cont.get("continuations"));
        return LibraryPage {
            items,
            continuation,
        };
    }

    let tab = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs")
        .and_then(Value::as_array)
        .and_then(|tabs| tabs.get(tab_index).or_else(|| tabs.first()));
    let section_list = tab.and_then(|t| t.pointer("/tabRenderer/content/sectionListRenderer"));

    if let Some(contents) = section_list
        .and_then(|s| s.get("contents"))
        .and_then(Value::as_array)
    {
        for content in contents {
            if let Some(grid) = content.get("gridRenderer") {
                if let Some(entries) = grid.get("items").and_then(Value::as_array) {
                    for entry in entries {
                        if let Some(r) = entry.get("musicTwoRowItemRenderer") {
                            if let Some(item) = parse_two_row_item(r) {
                                items.push(item);
                            }
                        } else if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                            && let Some(item) = parse_responsive_list_item(r)
                        {
                            items.push(item);
                        }
                    }
                }
                if continuation.is_none() {
                    continuation = extract_continuation_from_array(grid.get("continuations"));
                }
            } else if let Some(shelf) = content.get("musicShelfRenderer") {
                if let Some(entries) = shelf.get("contents").and_then(Value::as_array) {
                    for entry in entries {
                        if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                            && let Some(item) = parse_responsive_list_item(r)
                        {
                            items.push(item);
                        }
                    }
                    if continuation.is_none() {
                        continuation = extract_continuation_from_items(Some(entries));
                    }
                }
                if continuation.is_none() {
                    continuation = extract_continuation_from_array(shelf.get("continuations"));
                }
            } else if let Some(section) = parse_section_content(content) {
                items.extend(section.items);
            }
        }
    }

    if continuation.is_none() {
        continuation =
            extract_continuation_from_array(section_list.and_then(|s| s.get("continuations")));
    }

    LibraryPage {
        items,
        continuation,
    }
}

pub(crate) fn parse_history_page(root: &Value) -> HistoryPage {
    let sections = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(parse_section_content).collect())
        .unwrap_or_default();
    HistoryPage { sections }
}

pub(crate) fn parse_related_page(root: &Value) -> RelatedPage {
    let mut page = RelatedPage::default();
    let sections = root
        .pointer("/contents/sectionListRenderer/contents")
        .or_else(|| {
            root.pointer(
                "/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents",
            )
        })
        .and_then(Value::as_array);
    let Some(arr) = sections else {
        return page;
    };

    for content in arr {
        if let Some(section) = parse_section_content(content) {
            for item in section.items {
                match item {
                    CatalogItem::Song(song) => page.songs.push(song),
                    CatalogItem::Album(album) => page.albums.push(album),
                    CatalogItem::Artist(artist) => page.artists.push(artist),
                    CatalogItem::Playlist(playlist) => page.playlists.push(playlist),
                }
            }
        } else if let Some(entries) = content
            .pointer("/itemSectionRenderer/contents")
            .and_then(Value::as_array)
        {
            for entry in entries {
                if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                    && let Some(item) = parse_responsive_list_item(r)
                {
                    match item {
                        CatalogItem::Song(song) => page.songs.push(song),
                        CatalogItem::Album(album) => page.albums.push(album),
                        CatalogItem::Artist(artist) => page.artists.push(artist),
                        CatalogItem::Playlist(playlist) => page.playlists.push(playlist),
                    }
                }
            }
        }
    }

    page
}

pub(crate) fn parse_artist_items_page(root: &Value) -> ArtistItemsPage {
    if let Some(grid_cont) = root.pointer("/continuationContents/gridContinuation") {
        let items = grid_cont
            .get("items")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|e| e.get("musicTwoRowItemRenderer"))
                    .filter_map(parse_two_row_item)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let continuation = if items.is_empty() {
            None
        } else {
            extract_continuation_from_array(grid_cont.get("continuations"))
        };
        return ArtistItemsPage {
            title: String::new(),
            items,
            continuation,
        };
    }

    if let Some(pl_cont) = root.pointer("/continuationContents/musicPlaylistShelfContinuation") {
        let items = pl_cont
            .get("contents")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|e| e.get("musicResponsiveListItemRenderer"))
                    .filter_map(parse_responsive_list_item)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let continuation = if items.is_empty() {
            None
        } else {
            extract_continuation_from_array(pl_cont.get("continuations"))
        };
        return ArtistItemsPage {
            title: String::new(),
            items,
            continuation,
        };
    }

    if let Some(actions) = root
        .get("onResponseReceivedActions")
        .and_then(Value::as_array)
    {
        let mut items = Vec::new();
        let mut continuation = None;
        for action in actions {
            if let Some(entries) = action
                .pointer("/appendContinuationItemsAction/continuationItems")
                .and_then(Value::as_array)
            {
                for entry in entries {
                    if let Some(r) = entry.get("musicResponsiveListItemRenderer")
                        && let Some(item) = parse_responsive_list_item(r)
                    {
                        items.push(item);
                    }
                }
                if continuation.is_none() {
                    continuation = extract_continuation_from_items(Some(entries));
                }
            }
        }
        if !items.is_empty() {
            return ArtistItemsPage {
                title: String::new(),
                items,
                continuation,
            };
        }
    }

    let header_title =
        runs_text(root.pointer("/header/musicHeaderRenderer/title")).unwrap_or_default();
    let section = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0");

    let Some(content) = section else {
        return ArtistItemsPage {
            title: header_title,
            items: Vec::new(),
            continuation: None,
        };
    };

    if let Some(grid) = content.get("gridRenderer") {
        let title =
            runs_text(grid.pointer("/header/gridHeaderRenderer/title")).unwrap_or(header_title);
        let items = grid
            .get("items")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|e| e.get("musicTwoRowItemRenderer"))
                    .filter_map(parse_two_row_item)
                    .collect()
            })
            .unwrap_or_default();
        let continuation = extract_continuation_from_array(grid.get("continuations"));
        return ArtistItemsPage {
            title,
            items,
            continuation,
        };
    }

    if let Some(shelf) = content.get("musicShelfRenderer") {
        let title = runs_text(shelf.get("title")).unwrap_or(header_title);
        let entries = shelf.get("contents").and_then(Value::as_array);
        let items = entries
            .map(|arr| {
                arr.iter()
                    .filter_map(|e| e.get("musicResponsiveListItemRenderer"))
                    .filter_map(parse_responsive_list_item)
                    .collect()
            })
            .unwrap_or_default();
        let continuation = extract_continuation_from_array(shelf.get("continuations"))
            .or_else(|| extract_continuation_from_items(entries.map(Vec::as_slice)));
        return ArtistItemsPage {
            title,
            items,
            continuation,
        };
    }

    if let Some(pl) = content.get("musicPlaylistShelfRenderer") {
        let entries = pl.get("contents").and_then(Value::as_array);
        let items = entries
            .map(|arr| {
                arr.iter()
                    .filter_map(|e| e.get("musicResponsiveListItemRenderer"))
                    .filter_map(parse_responsive_list_item)
                    .collect()
            })
            .unwrap_or_default();
        let continuation = extract_continuation_from_items(entries.map(Vec::as_slice))
            .or_else(|| extract_continuation_from_array(pl.get("continuations")));
        return ArtistItemsPage {
            title: header_title,
            items,
            continuation,
        };
    }

    if let Some(parsed) = parse_section_content(content) {
        return ArtistItemsPage {
            title: if parsed.title.is_empty() {
                header_title
            } else {
                parsed.title
            },
            items: parsed.items,
            continuation: None,
        };
    }

    ArtistItemsPage {
        title: header_title,
        items: Vec::new(),
        continuation: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_tabs_are_found_by_page_type() {
        let tab = |id: &str, kind: &str| {
            serde_json::json!({"tabRenderer": {"endpoint": {"browseEndpoint": {
                "browseId": id,
                "browseEndpointContextSupportedConfigs": {
                    "browseEndpointContextMusicConfig": {"pageType": kind}
                }
            }}}})
        };
        let root = serde_json::json!({"contents": {"singleColumnMusicWatchNextResultsRenderer": {
            "tabbedRenderer": {"watchNextTabbedResultsRenderer": {"tabs": [
                {"tabRenderer": {"title": "Up next"}},
                tab("MPLY1", "MUSIC_PAGE_TYPE_TRACK_LYRICS"),
                {"tabRenderer": {"title": "Comments"}},
                tab("MPTR1", "MUSIC_PAGE_TYPE_TRACK_RELATED"),
            ]}}
        }}});
        let (page, _) = parse_next_queue(&root);
        assert_eq!(page.lyrics_browse_id.as_deref(), Some("MPLY1"));
        assert_eq!(page.related_browse_id.as_deref(), Some("MPTR1"));
    }
}
