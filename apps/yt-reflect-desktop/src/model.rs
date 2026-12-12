use std::path::{Path, PathBuf};

use yt_reflect_domain::catalog::{
    AlbumPage, AlbumSummary, ArtistPage, CatalogItem, PlaylistPage, PlaylistSummary, SearchFilter,
    ShelfSection, Track,
};
use yt_reflect_domain::lyrics::Lyrics;
use yt_reflect_domain::queue::Repeat;
use yt_reflect_ui::ui::{
    SearchFilterTab, UiArtistDetail, UiCard, UiCollectionDetail, UiItemKind, UiLyricLine,
    UiLyricWord, UiPlaylistRef, UiShelf, UiTrack,
};

use crate::artwork::ArtworkCache;
use crate::prefs::SavedTrack;

#[derive(Clone, Debug)]
pub enum TrackSource {
    Local(PathBuf),
    YouTube {
        video_id: String,
        playlist_id: Option<String>,
    },
}

#[derive(Clone, Debug)]
pub struct QueueItem {
    pub id: String,
    pub source: TrackSource,
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub album: String,
    pub duration_secs: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub explicit: bool,
    pub is_video: bool,
}

pub fn track_position(items: &[QueueItem], id: &str, index: usize) -> Option<usize> {
    if items.get(index).is_some_and(|item| item.id == id) {
        Some(index)
    } else {
        items.iter().position(|item| item.id == id)
    }
}

impl QueueItem {
    pub fn from_local(path: PathBuf) -> Self {
        let title = file_stem_name(&path).to_owned();
        let id = format!("local:{}", path.display());
        Self {
            id,
            source: TrackSource::Local(path),
            title,
            artist: String::new(),
            artist_id: None,
            album: String::new(),
            duration_secs: None,
            thumbnail_url: None,
            explicit: false,
            is_video: false,
        }
    }

    pub fn from_track(track: &Track) -> Self {
        let artist = track.artist_display();
        let artist_id = track.artists.first().and_then(|a| a.id.clone());
        let album = track
            .album
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_default();
        Self {
            id: track.video_id.clone(),
            source: TrackSource::YouTube {
                video_id: track.video_id.clone(),
                playlist_id: track.playlist_id.clone(),
            },
            title: track.title.clone(),
            artist,
            artist_id,
            album,
            duration_secs: track.duration_secs,
            thumbnail_url: track.thumbnail_url.clone(),
            explicit: track.explicit,
            is_video: track.is_video,
        }
    }

    pub fn from_saved(saved: &SavedTrack) -> Self {
        Self {
            id: saved.id.clone(),
            source: TrackSource::YouTube {
                video_id: saved.id.clone(),
                playlist_id: None,
            },
            title: saved.title.clone(),
            artist: saved.artist.clone(),
            artist_id: saved.artist_id.clone(),
            album: saved.album.clone(),
            duration_secs: saved.duration_secs,
            thumbnail_url: saved.thumbnail_url.clone(),
            explicit: saved.explicit,
            is_video: saved.is_video,
        }
    }

    pub fn to_saved(&self) -> Option<SavedTrack> {
        match &self.source {
            TrackSource::YouTube { video_id, .. } => Some(SavedTrack {
                id: video_id.clone(),
                title: self.title.clone(),
                artist: self.artist.clone(),
                artist_id: self.artist_id.clone(),
                album: self.album.clone(),
                duration_secs: self.duration_secs,
                thumbnail_url: self.thumbnail_url.clone(),
                explicit: self.explicit,
                is_video: self.is_video,
            }),
            TrackSource::Local(_) => None,
        }
    }

    pub fn to_ui_track(&self, artwork: &mut ArtworkCache) -> UiTrack {
        UiTrack {
            id: self.id.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            artist_id: self.artist_id.clone(),
            duration_text: format_duration(self.duration_secs),
            image: artwork.request_thumb(self.thumbnail_url.as_deref()),
            explicit: self.explicit,
            is_video: self.is_video,
        }
    }
}

#[derive(Default)]
pub struct PlayQueue {
    pub items: Vec<QueueItem>,
    pub current: Option<usize>,
    pub repeat: Repeat,
    pub shuffle: bool,
}

impl PlayQueue {
    pub fn current_item(&self) -> Option<&QueueItem> {
        self.current.and_then(|idx| self.items.get(idx))
    }

    pub fn set_items(&mut self, items: Vec<QueueItem>, start_index: usize) -> Option<usize> {
        if items.is_empty() {
            return None;
        }
        let idx = start_index.min(items.len() - 1);
        self.items = items;
        self.current = Some(idx);
        Some(idx)
    }

    pub fn append_unique(&mut self, more: Vec<QueueItem>) {
        for item in more {
            if !self.items.iter().any(|existing| existing.id == item.id) {
                self.items.push(item);
            }
        }
    }

    pub fn insert_next(&mut self, item: QueueItem) {
        if self.items.is_empty() {
            self.items.push(item);
            self.current = Some(0);
            return;
        }
        let pos = self
            .current
            .map(|c| (c + 1).min(self.items.len()))
            .unwrap_or(self.items.len());
        self.items.insert(pos, item);
    }

    pub fn append_one(&mut self, item: QueueItem) {
        self.items.push(item);
        if self.current.is_none() {
            self.current = Some(0);
        }
    }

    pub fn add_local(&mut self, paths: Vec<PathBuf>) -> Option<usize> {
        if paths.is_empty() {
            return None;
        }
        let first = self.items.len();
        for path in paths {
            self.items.push(QueueItem::from_local(path));
        }
        if self.current.is_none() {
            self.current = Some(first);
        }
        Some(first)
    }

    pub fn select(&mut self, index: usize) {
        if index < self.items.len() {
            self.current = Some(index);
        }
    }

    pub fn previous(&self) -> Option<usize> {
        let cur = self.current?;
        if cur > 0 {
            Some(cur - 1)
        } else if self.repeat == Repeat::All && !self.items.is_empty() {
            Some(self.items.len() - 1)
        } else {
            None
        }
    }

    pub fn next(&self, automatic: bool) -> Option<usize> {
        let cur = self.current?;
        if automatic && self.repeat == Repeat::One {
            return Some(cur);
        }
        if self.shuffle && self.items.len() > 1 {
            let step = (cur.wrapping_mul(31).wrapping_add(7)) % (self.items.len() - 1);
            let candidate = if step >= cur { step + 1 } else { step };
            return Some(candidate % self.items.len());
        }
        if cur + 1 < self.items.len() {
            Some(cur + 1)
        } else if self.repeat == Repeat::All && !self.items.is_empty() {
            Some(0)
        } else {
            None
        }
    }

    pub fn repeat_mode_u8(&self) -> u8 {
        match self.repeat {
            Repeat::Off => 0,
            Repeat::All => 1,
            Repeat::One => 2,
        }
    }
}

pub fn file_stem_name(path: &Path) -> &str {
    path.file_stem()
        .and_then(|s| s.to_str())
        .or_else(|| path.to_str())
        .unwrap_or("Audio file")
}

pub fn format_duration(secs: Option<u64>) -> String {
    match secs {
        Some(s) if s > 0 => format!("{}:{:02}", s / 60, s % 60),
        _ => String::new(),
    }
}

pub fn search_filter_to_domain(tab: SearchFilterTab) -> SearchFilter {
    match tab {
        SearchFilterTab::All => SearchFilter::All,
        SearchFilterTab::Songs => SearchFilter::Songs,
        SearchFilterTab::Videos => SearchFilter::Videos,
        SearchFilterTab::Albums => SearchFilter::Albums,
        SearchFilterTab::Artists => SearchFilter::Artists,
        SearchFilterTab::Playlists => SearchFilter::Playlists,
    }
}

fn track_thumb_url(track: &Track) -> Option<String> {
    if let Some(url) = track.thumbnail_url.as_deref()
        && !url.trim().is_empty()
    {
        return Some(url.to_owned());
    }
    if !track.video_id.is_empty() {
        return Some(format!(
            "https://i.ytimg.com/vi/{}/hqdefault.jpg",
            track.video_id
        ));
    }
    None
}

pub fn track_to_ui(track: &Track, artwork: &mut ArtworkCache) -> UiTrack {
    let thumb = track_thumb_url(track);
    UiTrack {
        id: track.video_id.clone(),
        title: track.title.clone(),
        artist: track.artist_display(),
        album: track
            .album
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_default(),
        artist_id: track.artists.first().and_then(|a| a.id.clone()),
        duration_text: format_duration(track.duration_secs),
        image: artwork.request_thumb(thumb.as_deref()),
        explicit: track.explicit,
        is_video: track.is_video,
    }
}

pub fn album_to_card(album: &AlbumSummary, artwork: &mut ArtworkCache) -> UiCard {
    let artist = album
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let subtitle = match (artist.is_empty(), album.year) {
        (false, Some(y)) => format!("{artist} - {y}"),
        (false, None) => artist,
        (true, Some(y)) => y.to_string(),
        (true, None) => String::from("Album"),
    };
    UiCard {
        id: album.browse_id.clone(),
        title: album.title.clone(),
        subtitle,
        kind: UiItemKind::Album,
        image: artwork.register_thumb(album.thumbnail_url.as_deref()),
        badge: album.year.map(|y| y.to_string()),
    }
}

pub fn catalog_item_to_card(item: &CatalogItem, artwork: &mut ArtworkCache) -> UiCard {
    match item {
        CatalogItem::Song(track) => {
            let thumb = track_thumb_url(track);
            UiCard {
                id: track.video_id.clone(),
                title: track.title.clone(),
                subtitle: track.artist_display(),
                kind: UiItemKind::Song,
                image: artwork.register_thumb(thumb.as_deref()),
                badge: track
                    .duration_secs
                    .map(|s| format!("{}:{:02}", s / 60, s % 60)),
            }
        }
        CatalogItem::Album(album) => album_to_card(album, artwork),
        CatalogItem::Artist(artist) => UiCard {
            id: artist.browse_id.clone(),
            title: artist.name.clone(),
            subtitle: artist
                .subscribers
                .clone()
                .unwrap_or_else(|| String::from("Artist")),
            kind: UiItemKind::Artist,
            image: artwork.register_thumb(artist.thumbnail_url.as_deref()),
            badge: None,
        },
        CatalogItem::Playlist(playlist) => UiCard {
            id: playlist.id.clone(),
            title: playlist.title.clone(),
            subtitle: playlist
                .author
                .clone()
                .or_else(|| playlist.song_count.clone())
                .unwrap_or_else(|| String::from("Playlist")),
            kind: UiItemKind::Playlist,
            image: artwork.register_thumb(playlist.thumbnail_url.as_deref()),
            badge: playlist.song_count.clone(),
        },
    }
}

pub fn sections_to_shelves(sections: &[ShelfSection], artwork: &mut ArtworkCache) -> Vec<UiShelf> {
    sections
        .iter()
        .filter(|s| !s.items.is_empty())
        .map(|s| UiShelf {
            title: s.title.clone(),
            strapline: s.strapline.clone(),
            cards: s
                .items
                .iter()
                .map(|item| catalog_item_to_card(item, artwork))
                .collect(),
        })
        .collect()
}

pub fn artist_to_ui(
    page: &ArtistPage,
    starred: bool,
    artwork: &mut ArtworkCache,
) -> UiArtistDetail {
    let hero_image = artwork
        .request_hero(page.thumbnail_url.as_deref())
        .or_else(|| artwork.request_thumb(page.thumbnail_url.as_deref()));
    UiArtistDetail {
        id: page.browse_id.clone(),
        name: page.name.clone(),
        subscribers: page
            .monthly_listeners
            .clone()
            .or_else(|| page.subscribers.clone()),
        description: page.description.clone(),
        hero_image,
        latest_release: page
            .latest_release
            .as_ref()
            .map(|a| album_to_card(a, artwork)),
        top_songs: page
            .top_songs
            .iter()
            .map(|t| track_to_ui(t, artwork))
            .collect(),
        sections: sections_to_shelves(&page.sections, artwork),
        starred,
    }
}

pub fn album_to_ui(page: &AlbumPage, artwork: &mut ArtworkCache) -> UiCollectionDetail {
    let subtitle = page
        .album
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    UiCollectionDetail {
        id: page.album.browse_id.clone(),
        title: page.album.title.clone(),
        subtitle: if subtitle.is_empty() {
            String::from("Album")
        } else {
            subtitle
        },
        year: page.album.year.map(|y| y.to_string()),
        description: page.description.clone(),
        image: artwork.request_thumb(page.album.thumbnail_url.as_deref()),
        tracks: page.songs.iter().map(|t| track_to_ui(t, artwork)).collect(),
    }
}

pub fn playlist_to_ui(page: &PlaylistPage, artwork: &mut ArtworkCache) -> UiCollectionDetail {
    UiCollectionDetail {
        id: page.playlist.id.clone(),
        title: page.playlist.title.clone(),
        subtitle: page
            .playlist
            .author
            .clone()
            .unwrap_or_else(|| String::from("Playlist")),
        year: page.playlist.song_count.clone(),
        description: None,
        image: artwork.request_thumb(page.playlist.thumbnail_url.as_deref()),
        tracks: page.songs.iter().map(|t| track_to_ui(t, artwork)).collect(),
    }
}

pub fn playlist_summary_to_ref(
    playlist: &PlaylistSummary,
    artwork: &mut ArtworkCache,
) -> UiPlaylistRef {
    UiPlaylistRef {
        id: playlist.id.clone(),
        title: playlist.title.clone(),
        count_text: playlist
            .song_count
            .clone()
            .or_else(|| playlist.author.clone())
            .unwrap_or_default(),
        image: artwork.request_thumb(playlist.thumbnail_url.as_deref()),
    }
}

pub fn lyrics_to_ui(lyrics: &Lyrics) -> Vec<UiLyricLine> {
    lyrics
        .lines
        .iter()
        .map(|line| UiLyricLine {
            text: line.text.clone(),
            at_ms: line.at_ms,
            words: line
                .words
                .iter()
                .map(|w| UiLyricWord {
                    start: w.range.start,
                    end: w.range.end,
                    at_ms: w.at_ms,
                })
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item(id: &str) -> QueueItem {
        QueueItem {
            id: id.to_owned(),
            source: TrackSource::YouTube {
                video_id: id.to_owned(),
                playlist_id: None,
            },
            title: id.to_owned(),
            artist: String::new(),
            artist_id: None,
            album: String::new(),
            duration_secs: None,
            thumbnail_url: None,
            explicit: false,
            is_video: false,
        }
    }

    #[test]
    fn track_position_uses_id_identity_and_index_hint() {
        let items = vec![sample_item("a"), sample_item("b"), sample_item("c")];
        assert_eq!(track_position(&items, "b", 1), Some(1));
        assert_eq!(track_position(&items, "b", 0), Some(1));
        assert_eq!(track_position(&items, "c", 99), Some(2));
        assert_eq!(track_position(&items, "missing", 0), None);
    }
}
