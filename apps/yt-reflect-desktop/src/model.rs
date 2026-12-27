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
    pub album_id: Option<String>,
    pub duration_secs: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub explicit: bool,
    pub is_video: bool,
    /// Place in the queue before it was shuffled.
    pub order: u64,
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
            album_id: None,
            duration_secs: None,
            thumbnail_url: None,
            explicit: false,
            is_video: false,
            order: 0,
        }
    }

    /// A song known only by its id. The rest arrives with its radio.
    pub fn from_video_id(video_id: &str) -> Self {
        Self {
            id: video_id.to_owned(),
            source: TrackSource::YouTube {
                video_id: video_id.to_owned(),
                playlist_id: None,
            },
            title: String::from("Loading track..."),
            artist: String::new(),
            artist_id: None,
            album: String::new(),
            album_id: None,
            duration_secs: None,
            thumbnail_url: Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")),
            explicit: false,
            is_video: false,
            order: 0,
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
            album_id: track.album.as_ref().map(|a| a.id.clone()),
            duration_secs: track.duration_secs,
            thumbnail_url: track_thumb_url(track),
            explicit: track.explicit,
            is_video: track.is_video,
            order: 0,
        }
    }

    pub fn from_saved(saved: &SavedTrack) -> Self {
        if let Some(path) = saved.id.strip_prefix("local:") {
            return Self::from_local(PathBuf::from(path));
        }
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
            album_id: saved.album_id.clone(),
            duration_secs: saved.duration_secs,
            thumbnail_url: saved.thumbnail_url.clone(),
            explicit: saved.explicit,
            is_video: saved.is_video,
            order: 0,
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
                album_id: self.album_id.clone(),
                duration_secs: self.duration_secs,
                thumbnail_url: self.thumbnail_url.clone(),
                explicit: self.explicit,
                is_video: self.is_video,
            }),
            TrackSource::Local(_) => None,
        }
    }

    /// Like `to_saved`, but local files are included to restore the last queue.
    pub fn to_session(&self) -> SavedTrack {
        self.to_saved().unwrap_or_else(|| SavedTrack {
            id: self.id.clone(),
            title: self.title.clone(),
            ..Default::default()
        })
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

/// The queue is always stored in playing order. Shuffling reorders it, so what is shown next is
/// what plays next, and going back returns to what was heard.
#[derive(Default)]
pub struct PlayQueue {
    pub items: Vec<QueueItem>,
    pub current: Option<usize>,
    pub repeat: Repeat,
    shuffle: bool,
    /// Changes whenever another list replaces this one.
    pub serial: u64,
    last_order: u64,
}

pub fn random_below(limit: usize) -> usize {
    let random = getrandom::u64().unwrap_or_else(|_| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| u64::from(time.subsec_nanos()))
    });
    (random % limit.max(1) as u64) as usize
}

fn shuffle_items(items: &mut [QueueItem]) {
    for last in (1..items.len()).rev() {
        items.swap(last, random_below(last + 1));
    }
}

impl PlayQueue {
    pub fn new(repeat: Repeat, shuffle: bool) -> Self {
        Self {
            repeat,
            shuffle,
            ..Default::default()
        }
    }

    /// Brings back a saved queue in the order it had, even if it was shuffled.
    pub fn restore(&mut self, items: Vec<QueueItem>, current: usize) {
        let shuffle = std::mem::take(&mut self.shuffle);
        self.set_items(items, current);
        self.shuffle = shuffle;
    }

    pub fn current_item(&self) -> Option<&QueueItem> {
        self.current.and_then(|idx| self.items.get(idx))
    }

    pub fn set_items(&mut self, items: Vec<QueueItem>, start_index: usize) -> Option<usize> {
        if items.is_empty() {
            return None;
        }
        let idx = start_index.min(items.len() - 1);
        self.items = items;
        self.serial += 1;
        self.last_order = 0;
        self.number_from(0);
        self.current = Some(idx);
        if self.shuffle {
            self.apply_shuffle();
        }
        self.current
    }

    fn number_from(&mut self, first: usize) {
        for item in &mut self.items[first..] {
            self.last_order += 1;
            item.order = self.last_order;
        }
    }

    pub fn shuffled(&self) -> bool {
        self.shuffle
    }

    pub fn set_shuffle(&mut self, shuffle: bool) {
        if self.shuffle == shuffle {
            return;
        }
        self.shuffle = shuffle;
        if shuffle {
            self.apply_shuffle();
        } else {
            let playing = self
                .current_item()
                .map(|item| (item.order, item.id.clone()));
            self.items.sort_by_key(|item| item.order);
            self.current = playing.and_then(|(order, id)| {
                self.items
                    .iter()
                    .position(|item| item.order == order && item.id == id)
            });
        }
    }

    /// The current song goes first and everything else follows in random order.
    fn apply_shuffle(&mut self) {
        let Some(current) = self.current.filter(|&index| index < self.items.len()) else {
            return;
        };
        self.items.swap(0, current);
        self.current = Some(0);
        shuffle_items(&mut self.items[1..]);
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.items.len() || self.current == Some(index) {
            return false;
        }
        self.items.remove(index);
        if let Some(current) = &mut self.current
            && *current > index
        {
            *current -= 1;
        }
        true
    }

    pub fn clear_upcoming(&mut self) {
        if let Some(current) = self.current {
            self.items.truncate(current + 1);
        }
    }

    pub fn upcoming(&self) -> usize {
        self.current
            .map_or(0, |current| self.items.len().saturating_sub(current + 1))
    }

    pub fn append_unique(&mut self, more: Vec<QueueItem>) {
        let mut known: std::collections::HashSet<String> =
            self.items.iter().map(|item| item.id.clone()).collect();
        let more = more
            .into_iter()
            .filter(|item| known.insert(item.id.clone()))
            .collect();
        self.append(more);
    }

    pub fn append(&mut self, more: Vec<QueueItem>) {
        let first = self.items.len();
        self.items.extend(more);
        self.number_from(first);
        if self.shuffle {
            let unheard = self.current.map_or(0, |current| current + 1);
            shuffle_items(&mut self.items[unheard..]);
        }
        if self.current.is_none() && !self.items.is_empty() {
            self.current = Some(0);
        }
    }

    pub fn insert_all_next(&mut self, items: Vec<QueueItem>) {
        for item in items.into_iter().rev() {
            self.insert_next(item);
        }
    }

    pub fn insert_next(&mut self, mut item: QueueItem) {
        if self.items.is_empty() {
            self.append(vec![item]);
            return;
        }
        // Sorting is stable, so it stays right behind the current song without shuffle.
        item.order = self
            .current_item()
            .map_or(self.last_order, |item| item.order);
        let pos = self
            .current
            .map(|c| (c + 1).min(self.items.len()))
            .unwrap_or(self.items.len());
        self.items.insert(pos, item);
    }

    pub fn append_one(&mut self, item: QueueItem) {
        let first = self.items.len();
        self.items.push(item);
        self.number_from(first);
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
        self.number_from(first);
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
        kind: UiItemKind::Album,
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
        kind: UiItemKind::Playlist,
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
            album_id: None,
            duration_secs: None,
            thumbnail_url: None,
            explicit: false,
            is_video: false,
            order: 0,
        }
    }

    fn ids(queue: &PlayQueue) -> Vec<&str> {
        queue.items.iter().map(|item| item.id.as_str()).collect()
    }

    #[test]
    fn shuffle_plays_every_song_once_and_can_be_undone() {
        let names: Vec<String> = (0..40).map(|i| i.to_string()).collect();
        let mut queue = PlayQueue::default();
        queue.set_items(names.iter().map(|id| sample_item(id)).collect(), 12);
        queue.set_shuffle(true);
        assert_eq!(queue.current_item().unwrap().id, "12");
        assert_ne!(ids(&queue)[1..], names[1..]);

        let mut heard = vec![queue.current_item().unwrap().id.clone()];
        while let Some(next) = queue.next(true) {
            let before = queue.current;
            queue.select(next);
            assert_eq!(queue.previous(), before);
            heard.push(queue.current_item().unwrap().id.clone());
        }
        heard.sort_by_key(|id| id.parse::<u32>().unwrap());
        assert_eq!(heard, names);

        let last = queue.current_item().unwrap().id.clone();
        queue.set_shuffle(false);
        assert_eq!(ids(&queue), names);
        assert_eq!(queue.current_item().unwrap().id, last);
    }

    #[test]
    fn queue_edits_keep_the_current_song() {
        let mut queue = PlayQueue::default();
        queue.set_items(["a", "b", "c", "d"].map(sample_item).to_vec(), 1);
        queue.insert_all_next(vec![sample_item("x"), sample_item("y")]);
        assert_eq!(ids(&queue), ["a", "b", "x", "y", "c", "d"]);
        queue.set_shuffle(true);
        queue.append_unique(vec![sample_item("a"), sample_item("e")]);
        assert_eq!(queue.items.len(), 7);
        queue.set_shuffle(false);
        assert_eq!(ids(&queue)[..2], ["a", "b"]);
        assert_eq!(ids(&queue)[4..], ["c", "d", "e"]);
        assert!(!queue.remove(1), "the current song stays");
        assert!(queue.remove(0));
        assert_eq!(queue.current_item().unwrap().id, "b");
        assert_eq!(queue.upcoming(), 5);
        queue.clear_upcoming();
        assert_eq!(ids(&queue), ["b"]);
        assert_eq!(queue.next(true), None);
        queue.repeat = Repeat::One;
        assert_eq!((queue.next(true), queue.next(false)), (Some(0), None));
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
