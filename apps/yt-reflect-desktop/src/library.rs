//! What the listener can do with songs, albums and playlists besides playing them: dislike, hide,
//! download, remove, and keep the queue going.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use yt_reflect_domain::catalog::{ExploreFeed, ShelfSection};
use yt_reflect_domain::queue::Repeat;
use yt_reflect_ui::ui::{CollectionVerb, MenuPage, SleepChoice, UiDownload, card_menu_action};

use super::*;
use crate::backend::{Collection, CollectionUse, DownloadJob, DownloadUpdate};
use crate::prefs::{DownloadedTrack, SavedTrack};

/// How many songs should be waiting before more are looked up.
const AUTOPLAY_BELOW: usize = 3;
const SLEEP_FADE: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sleep {
    #[default]
    Off,
    At(Instant),
    EndOfTrack,
}

impl Sleep {
    /// The choices in the order the timer button goes through them.
    pub fn following(self, now: Instant) -> Self {
        const MINUTES: [u64; 4] = [15, 30, 45, 60];
        match self {
            Self::Off => Self::At(now + Duration::from_secs(MINUTES[0] * 60)),
            Self::At(deadline) => {
                let left = deadline
                    .saturating_duration_since(now)
                    .as_secs()
                    .div_ceil(60);
                MINUTES
                    .iter()
                    .find(|&&minutes| minutes > left)
                    .map_or(Self::EndOfTrack, |minutes| {
                        Self::At(now + Duration::from_secs(minutes * 60))
                    })
            }
            Self::EndOfTrack => Self::Off,
        }
    }

    pub fn label(self, now: Instant) -> Option<String> {
        match self {
            Self::Off => None,
            Self::At(deadline) => {
                let left = deadline.saturating_duration_since(now).as_secs();
                Some(format!("{}m", left.div_ceil(60)))
            }
            Self::EndOfTrack => Some(String::from("End")),
        }
    }
}

/// Drops what the listener does not want to see, and the sections that are left empty.
fn filter_sections(prefs: &Preferences, sections: &mut Vec<ShelfSection>) {
    for section in sections.iter_mut() {
        section.items.retain(|item| wanted(prefs, item));
    }
    sections.retain(|section| !section.items.is_empty());
}

fn wanted(prefs: &Preferences, item: &CatalogItem) -> bool {
    !prefs.is_hidden(item.id())
        && match item {
            CatalogItem::Song(track) => !prefs.is_disliked(&track.video_id),
            CatalogItem::Album(_) => !prefs.hide_recommended_albums,
            CatalogItem::Artist(_) | CatalogItem::Playlist(_) => true,
        }
}

fn same_playlist(a: &str, b: &str) -> bool {
    a.strip_prefix("VL").unwrap_or(a) == b.strip_prefix("VL").unwrap_or(b)
}

impl App {
    // Recommendations

    pub(super) fn filter_feed(&self, feed: &mut HomeFeed) {
        filter_sections(&self.prefs, &mut feed.sections);
    }

    pub(super) fn explore_shelves_of(&mut self, feed: &mut ExploreFeed) -> Vec<UiShelf> {
        let prefs = &self.prefs;
        if prefs.hide_recommended_albums {
            feed.new_releases.clear();
        }
        feed.new_releases
            .retain(|album| !prefs.is_hidden(&album.browse_id));
        filter_sections(prefs, &mut feed.charts);
        filter_sections(prefs, &mut feed.sections);
        let mut shelves = Vec::new();
        if !feed.new_releases.is_empty() {
            shelves.push(UiShelf {
                title: String::from("New releases"),
                strapline: None,
                cards: feed
                    .new_releases
                    .iter()
                    .map(|album| model::album_to_card(album, &mut self.artwork))
                    .collect(),
            });
        }
        shelves.extend(sections_to_shelves(&feed.charts, &mut self.artwork));
        shelves.extend(sections_to_shelves(&feed.sections, &mut self.artwork));
        shelves
    }

    /// Applies a new dislike or hidden item to everything already on screen.
    pub(super) fn refilter_recommendations(&mut self) {
        if let Some(mut feed) = self.home_feed.take() {
            self.filter_feed(&mut feed);
            self.home_shelves = sections_to_shelves(&feed.sections, &mut self.artwork);
            self.home_feed = Some(feed);
        }
        if let Some(pending) = self.home_pending.take() {
            let PreparedHomeFeed { chip, feed, .. } = pending;
            self.home_pending = Some(self.prepare_home_feed(chip, feed));
        }
        if let Some(mut feed) = self.radio_feed.take() {
            self.filter_feed(&mut feed);
            self.radio_feed = Some(feed);
        }
        if let Some(mut feed) = self.explore_feed.take() {
            self.explore_shelves = self.explore_shelves_of(&mut feed);
            self.explore_feed = Some(feed);
        }
        if let Some(page) = &mut self.browse_ui {
            let prefs = &self.prefs;
            page.tracks
                .retain(|track| !prefs.is_hidden(&track.id) && !prefs.is_disliked(&track.id));
            for shelf in &mut page.shelves {
                shelf
                    .cards
                    .retain(|card| !prefs.is_hidden(&card.id) && !prefs.is_disliked(&card.id));
            }
            page.shelves.retain(|shelf| !shelf.cards.is_empty());
        }
        self.rebuild_radio_cards();
        self.rebuild_speed_dial();
    }

    /// Items that were filtered out are gone, so showing them again means asking for them.
    pub(super) fn reload_recommendations(&mut self) {
        self.request_home(None);
        self.backend.send(BackendJob::Radio);
        self.backend.send(BackendJob::Explore);
    }

    pub(super) fn hide_recommendation(&mut self, id: &str, title: &str) {
        self.prefs.hide(id, title);
        self.refilter_recommendations();
        self.status = Some(format!("{title} will not be recommended again"));
        self.checkpoint();
    }

    fn recommends(&self) -> bool {
        matches!(
            self.route,
            Route::Tab(NavTab::Home | NavTab::Explore | NavTab::Radio) | Route::Browse
        )
    }

    // Menus

    fn title_of_card(&self, id: &str) -> Option<(String, String)> {
        let search = self.search_pages.iter().flat_map(|page| &page.cards);
        let browse = self.browse_ui.iter().flat_map(|page| &page.shelves);
        let artist = self.artist_ui.iter().flat_map(|page| &page.sections);
        self.home_shelves
            .iter()
            .chain(&self.explore_shelves)
            .chain(browse)
            .chain(artist)
            .flat_map(|shelf| &shelf.cards)
            .chain(&self.radio_cards)
            .chain(&self.library_albums)
            .chain(&self.library_artists)
            .chain(search)
            .find(|card| card.id == id)
            .map(|card| (card.title.clone(), card.subtitle.clone()))
            .or_else(|| {
                self.playlists
                    .iter()
                    .find(|playlist| playlist.id == id)
                    .map(|playlist| (playlist.title.clone(), playlist.count_text.clone()))
            })
            .or_else(|| {
                self.collection_ui
                    .as_ref()
                    .filter(|collection| collection.id == id)
                    .map(|collection| (collection.title.clone(), collection.subtitle.clone()))
            })
    }

    pub(super) fn open_card_menu(&mut self, kind: UiItemKind, id: String, x: f32, y: f32) {
        let (title, artist) = self.title_of_card(&id).unwrap_or_default();
        self.context_menu = Some(UiContextMenu {
            x,
            y,
            recommended: self.recommends() && !title.is_empty(),
            track_id: id,
            title,
            artist,
            kind,
            ..Default::default()
        });
        self.anim.trigger_context_pop();
    }

    pub(super) fn open_track_menu(&mut self, id: String, x: f32, y: f32) {
        let item = self.queue_item_for_id(&id).or_else(|| {
            self.play_queue
                .items
                .iter()
                .find(|item| item.id == id)
                .cloned()
        });
        // The queue shows a song once per appearance, so take the row under the cursor.
        let queue_index = self
            .hits
            .iter()
            .filter(|hit| hit.bounds.contains(self.cursor[0], self.cursor[1]))
            .find_map(|hit| match hit.action {
                UiAction::PlayQueueTrack(index) => Some(index),
                _ => None,
            })
            .filter(|&index| self.play_queue.current != Some(index));
        self.context_menu = Some(UiContextMenu {
            x,
            y,
            title: item
                .as_ref()
                .map_or_else(|| String::from("Track"), |item| item.title.clone()),
            artist: item.as_ref().map(|i| i.artist.clone()).unwrap_or_default(),
            artist_id: item.as_ref().and_then(|item| item.artist_id.clone()),
            album_id: item.as_ref().and_then(|item| item.album_id.clone()),
            liked: self.prefs.is_liked(&id),
            disliked: self.prefs.is_disliked(&id),
            download: self.download_states.get(&id).copied().unwrap_or_default(),
            in_playlist: self.removable_from_playlist(&id).is_some(),
            queue_index,
            recommended: self.recommends() && queue_index.is_none(),
            kind: UiItemKind::Song,
            playing: self
                .play_queue
                .current_item()
                .is_some_and(|item| item.id == id),
            page: MenuPage::Main,
            track_id: id,
        });
        self.anim.trigger_context_pop();
    }

    /// The menu for whatever was clicked with the right button.
    pub(super) fn menu_for(&self, target: &UiAction) -> Option<UiAction> {
        let [x, y] = self.cursor;
        match target {
            UiAction::PlayTrack { id, .. } => Some(card_menu_action(UiItemKind::Song, id, x, y)),
            UiAction::OpenCard { kind, id } | UiAction::PlayCard { kind, id } => {
                Some(card_menu_action(*kind, id, x, y))
            }
            UiAction::OpenPlaylist(id) => Some(card_menu_action(UiItemKind::Playlist, id, x, y)),
            UiAction::PlayQueueTrack(index) => self
                .play_queue
                .items
                .get(*index)
                .map(|item| card_menu_action(UiItemKind::Song, &item.id, x, y)),
            UiAction::OpenNowPlaying => self
                .play_queue
                .current_item()
                .map(|item| card_menu_action(UiItemKind::Song, &item.id, x, y)),
            UiAction::OpenContextMenu { track_id, .. } => {
                Some(card_menu_action(UiItemKind::Song, track_id, x, y))
            }
            UiAction::OpenCardMenu { kind, id, .. } => Some(card_menu_action(*kind, id, x, y)),
            _ => None,
        }
    }

    // Likes and dislikes

    pub(super) fn set_like(&mut self, id: String) {
        let was_disliked = self.prefs.is_disliked(&id);
        let liked = self.prefs.toggle_like(&id);
        self.rebuild_local_library_lists();
        if self.auth_session.is_some() {
            self.sync_liked_item(&id, liked);
        }
        self.status = Some(
            if liked {
                "Added to Liked Songs"
            } else {
                "Removed from Liked Songs"
            }
            .into(),
        );
        if self.backend.is_authenticated() && !id.starts_with("local:") {
            self.backend.send(BackendJob::LikeVideo {
                video_id: id,
                liked,
            });
        }
        if was_disliked {
            self.refilter_recommendations();
        }
        self.checkpoint();
    }

    pub(super) fn set_dislike(&mut self, id: String) {
        if id.starts_with("local:") {
            self.status = Some("Only YouTube Music songs can be disliked".into());
            return;
        }
        let disliked = self.prefs.toggle_dislike(&id);
        self.rebuild_local_library_lists();
        if self.backend.is_authenticated() {
            self.backend.send(BackendJob::DislikeVideo {
                video_id: id.clone(),
                disliked,
            });
        }
        if disliked {
            if self.auth_session.is_some() {
                self.sync_liked_item(&id, false);
            }
            self.refilter_recommendations();
            let current = self.play_queue.current;
            for index in (0..self.play_queue.items.len()).rev() {
                if Some(index) != current && self.play_queue.items[index].id == id {
                    self.play_queue.remove(index);
                }
            }
            let playing_it = self
                .play_queue
                .current_item()
                .is_some_and(|item| item.id == id);
            if playing_it && self.play_queue.upcoming() > 0 && self.wants_to_play() {
                self.skip_to_next();
            }
            self.status = Some("Disliked. It will not be recommended again".into());
        } else {
            self.status = Some("Dislike removed".into());
        }
        self.checkpoint();
    }

    // Editing playlists

    /// The entry of this song in the open playlist, if the account can edit it.
    fn removable_from_playlist(&self, id: &str) -> Option<String> {
        if self.route != Route::Playlist || !self.backend.is_authenticated() {
            return None;
        }
        let page = self.playlist_page.as_ref()?;
        self.playlists
            .iter()
            .any(|own| same_playlist(&own.id, &page.playlist.id))
            .then_some(())?;
        page.songs
            .iter()
            .find(|track| track.video_id == id)?
            .set_video_id
            .clone()
            .filter(|entry| !entry.is_empty())
    }

    pub(super) fn remove_from_open_playlist(&mut self, id: &str) {
        let Some(entry) = self.removable_from_playlist(id) else {
            self.status = Some("This playlist cannot be edited".into());
            return;
        };
        let Some(page) = &mut self.playlist_page else {
            return;
        };
        if let Some(index) = page
            .songs
            .iter()
            .position(|track| track.set_video_id.as_deref() == Some(entry.as_str()))
        {
            page.songs.remove(index);
            if let Some(ui) = &mut self.collection_ui
                && index < ui.tracks.len()
            {
                ui.tracks.remove(index);
            }
        }
        self.status = Some("Removed from playlist".into());
        self.backend.send(BackendJob::RemoveFromPlaylist {
            playlist_id: page.playlist.id.clone(),
            video_id: id.to_owned(),
            set_video_id: entry,
        });
    }

    pub(super) fn removed_from_playlist(&mut self, playlist_id: &str, result: Result<(), String>) {
        let Err(error) = result else {
            return;
        };
        self.status = Some(format!("Could not remove it from the playlist: {error}"));
        // The song was taken off the page before the server answered. Show the real list again.
        if self.route == Route::Playlist
            && let Some(open) = self.collection_id.clone()
            && same_playlist(&open, playlist_id)
        {
            self.backend.send(BackendJob::Playlist {
                epoch: self.nav_epoch,
                playlist_id: open,
            });
        }
    }

    // Whole albums and playlists

    /// The songs of the open page, when it has all of them.
    fn open_collection(&self, id: &str) -> Option<(String, Vec<Track>)> {
        if let Some(page) = &self.album_page
            && page.album.browse_id == id
        {
            return Some((page.album.title.clone(), page.songs.clone()));
        }
        self.playlist_page
            .as_ref()
            .filter(|page| same_playlist(&page.playlist.id, id) && page.continuation.is_none())
            .map(|page| (page.playlist.title.clone(), page.songs.clone()))
    }

    pub(super) fn use_collection(&mut self, kind: UiItemKind, id: String, verb: CollectionVerb) {
        let purpose = match verb {
            CollectionVerb::Play => CollectionUse::Play,
            CollectionVerb::Shuffle => CollectionUse::Shuffle,
            CollectionVerb::PlayNext => CollectionUse::PlayNext,
            CollectionVerb::Enqueue => CollectionUse::Enqueue,
            CollectionVerb::Download => CollectionUse::Download,
            CollectionVerb::Save => {
                if self.backend.is_authenticated() {
                    self.status = Some("Saving to your library...".into());
                    self.backend.send(BackendJob::SavePlaylist {
                        playlist_id: id,
                        saved: true,
                    });
                } else {
                    self.status = Some("Sign in with Google to save playlists".into());
                }
                return;
            }
        };
        if let Some((title, tracks)) = self.open_collection(&id) {
            self.apply_collection(purpose, title, tracks);
            return;
        }
        let collection = match kind {
            UiItemKind::Album => Collection::Album(id),
            UiItemKind::Playlist => Collection::Playlist(id),
            _ => return,
        };
        self.status = Some("Loading songs...".into());
        self.backend.send(BackendJob::Collect {
            collection,
            purpose,
        });
    }

    pub(super) fn apply_collection(
        &mut self,
        purpose: CollectionUse,
        title: String,
        tracks: Vec<Track>,
    ) {
        for track in &tracks {
            self.index_track(track);
        }
        let mut items: Vec<QueueItem> = tracks
            .iter()
            .filter(|track| !track.video_id.is_empty())
            .map(QueueItem::from_track)
            .collect();
        if let CollectionUse::Extend(serial) = purpose {
            if self.play_queue.serial == serial {
                self.play_queue.append_unique(items);
            }
            return;
        }
        if items.is_empty() {
            self.status = Some(format!("{title} has no songs that can be played"));
            return;
        }
        let count = items.len();
        match purpose {
            CollectionUse::Play | CollectionUse::Shuffle => {
                if purpose == CollectionUse::Shuffle {
                    self.play_queue.set_shuffle(true);
                }
                let start = if self.play_queue.shuffled() {
                    model::random_below(count)
                } else {
                    0
                };
                self.play_track_list(items, start);
            }
            CollectionUse::PlayNext => {
                let idle = self.play_queue.items.is_empty();
                self.play_queue.insert_all_next(items);
                self.status = Some(format!("Playing next: {title}"));
                if idle {
                    self.load_queue_index(0, 0, true);
                }
            }
            CollectionUse::Enqueue => {
                let idle = self.play_queue.items.is_empty();
                self.play_queue.append(items);
                self.status = Some(format!("Added to queue: {title}"));
                if idle {
                    self.load_queue_index(0, 0, true);
                }
            }
            CollectionUse::Download => {
                let mut seen = HashSet::new();
                items.retain(|item| seen.insert(item.id.clone()));
                let started = items
                    .into_iter()
                    .filter(|item| self.start_download(item))
                    .count();
                self.status = Some(if started == 0 {
                    format!("{title} is already downloaded")
                } else {
                    format!("Downloading {title}: {started} songs")
                });
            }
            CollectionUse::Extend(_) => {}
        }
    }

    /// The page shows the first songs of a long playlist. Add the others while these play.
    pub(super) fn extend_from_open_playlist(&mut self) {
        if let Some(page) = &self.playlist_page
            && page.continuation.is_some()
        {
            self.backend.send(BackendJob::Collect {
                collection: Collection::Playlist(page.playlist.id.clone()),
                purpose: CollectionUse::Extend(self.play_queue.serial),
            });
        }
    }

    // Downloads

    /// Newest first, then the local files that were opened.
    pub(super) fn downloaded_items(&self) -> Vec<QueueItem> {
        self.prefs
            .downloads
            .iter()
            .rev()
            .map(|download| QueueItem::from_saved(&download.track))
            .chain(
                self.prefs
                    .queue
                    .paths()
                    .iter()
                    .cloned()
                    .map(QueueItem::from_local),
            )
            .collect()
    }

    pub(super) fn start_download(&mut self, item: &QueueItem) -> bool {
        let Some(track) = item.to_saved() else {
            return false;
        };
        if self.download_states.contains_key(&track.id) {
            return false;
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        self.download_states
            .insert(track.id.clone(), UiDownload::Queued);
        self.download_cancels
            .insert(track.id.clone(), Arc::clone(&cancelled));
        self.backend.download(DownloadJob {
            track,
            directory: prefs::downloads_directory(self.ephemeral),
            quality_mode: audio_quality_mode(self.prefs.audio_quality),
            cancelled,
        });
        true
    }

    pub(super) fn download_song(&mut self, id: &str) {
        let Some(item) = self.queue_item_for_id(id) else {
            return;
        };
        self.status = Some(if self.start_download(&item) {
            format!("Downloading {}", item.title)
        } else {
            format!("{} is already downloaded", item.title)
        });
    }

    /// Cancels it if it is still running, or deletes the file.
    pub(super) fn remove_download(&mut self, id: &str) {
        if let Some(cancel) = self.download_cancels.remove(id) {
            cancel.store(true, Ordering::Release);
            self.download_states.remove(id);
            self.status = Some("Download cancelled".into());
            return;
        }
        let Some(index) = self
            .prefs
            .downloads
            .iter()
            .position(|download| download.track.id == id)
        else {
            return;
        };
        match backend::remove_download(&self.prefs.downloads[index].path) {
            Ok(()) => {
                let removed = self.prefs.downloads.remove(index);
                self.download_states.remove(id);
                self.status = Some(format!("Removed download: {}", removed.track.title));
                self.checkpoint();
            }
            Err(error) => self.status = Some(format!("Could not remove the download: {error}")),
        }
    }

    pub(super) fn update_download(&mut self, id: String, update: DownloadUpdate) {
        // A cancelled download may still report once, also after the same song was asked for again.
        let expected = self.download_cancels.contains_key(&id);
        match update {
            DownloadUpdate::Progress(permille) if expected => {
                self.download_states
                    .insert(id, UiDownload::Progress((permille / 10).min(100) as u8));
            }
            DownloadUpdate::Done {
                track,
                path,
                loudness_db_x100,
                bytes,
            } => {
                if !expected {
                    let _ = backend::remove_download(&path);
                    return;
                }
                self.download_cancels.remove(&id);
                self.download_states.insert(id, UiDownload::Done);
                let track: SavedTrack = *track;
                self.status = Some(match self.download_cancels.len() {
                    0 => format!("Downloaded {}", track.title),
                    left => format!("Downloaded {}, {left} left", track.title),
                });
                self.prefs
                    .downloads
                    .retain(|download| download.track.id != track.id);
                self.prefs.downloads.push(DownloadedTrack {
                    track,
                    path,
                    loudness_db_x100,
                    bytes,
                });
                self.checkpoint();
            }
            DownloadUpdate::Failed(error) if expected => {
                self.download_cancels.remove(&id);
                self.download_states.remove(&id);
                let title = self
                    .queue_item_for_id(&id)
                    .map_or_else(|| id.clone(), |item| item.title);
                self.status = Some(format!("Could not download {title}: {error}"));
            }
            _ => {}
        }
    }

    pub(super) fn open_downloads_folder(&mut self) {
        let folder = prefs::downloads_directory(self.ephemeral);
        if let Err(error) = std::fs::create_dir_all(&folder).and_then(|()| open::that(&folder)) {
            self.status = Some(format!("Could not open the download folder: {error}"));
        }
    }

    // Keeping the music going

    pub(super) fn wants_to_play(&self) -> bool {
        if self.loading {
            self.want_playing
        } else {
            self.loaded && self.audio.snapshot().playing
        }
    }

    pub(super) fn set_playing(&mut self, playing: bool) {
        self.want_playing = playing;
        // While a song opens, the choice is passed along once its stream is known.
        if !self.loading || !playing {
            self.audio.set_playing(playing);
        }
    }

    /// What plays when the current song ends by itself.
    pub(super) fn automatic_next(&self) -> Option<usize> {
        if self.sleep == Sleep::EndOfTrack {
            return None;
        }
        self.play_queue.next(true)
    }

    /// Goes to the next song, without any wait if it is already prepared.
    pub(super) fn skip_to_next(&mut self) {
        let Some(index) = self.play_queue.next(false) else {
            return;
        };
        if self.loaded
            && !self.loading
            && let Some(next) = &self.standby
            && next.info.is_some()
            && next.index == index
            && self
                .play_queue
                .items
                .get(index)
                .is_some_and(|item| item.id == next.id)
            && self.audio.play_prepared(next.request)
        {
            self.want_playing = true;
            return;
        }
        self.load_queue_index(index, 0, true);
    }

    /// Looks up similar songs before the queue runs out.
    pub(super) fn keep_queue_going(&mut self) {
        if !self.prefs.autoplay
            || self.smoke
            || !self.loaded
            || self.play_queue.repeat != Repeat::Off
            || self.play_queue.upcoming() >= AUTOPLAY_BELOW
        {
            return;
        }
        let Some(last) = self.play_queue.items.last() else {
            return;
        };
        let TrackSource::YouTube { video_id, .. } = &last.source else {
            return;
        };
        let seed = (self.play_queue.serial, video_id.clone());
        if self.autoplay_seed.as_ref() == Some(&seed) {
            return;
        }
        self.backend.send(BackendJob::Autoplay {
            queue: seed.0,
            video_id: seed.1.clone(),
        });
        self.autoplay_seed = Some(seed);
    }

    pub(super) fn extend_with_similar(&mut self, tracks: &[Track]) {
        for track in tracks {
            self.index_track(track);
        }
        let more = tracks
            .iter()
            .filter(|track| {
                !self.prefs.is_disliked(&track.video_id) && !self.prefs.is_hidden(&track.video_id)
            })
            .map(QueueItem::from_track)
            .collect();
        self.play_queue.append_unique(more);
    }

    pub(super) fn cycle_sleep(&mut self) {
        let now = Instant::now();
        let choice = match self.sleep.following(now) {
            Sleep::Off => SleepChoice::Off,
            Sleep::At(deadline) => SleepChoice::Minutes(((deadline - now).as_secs() / 60) as u16),
            Sleep::EndOfTrack => SleepChoice::EndOfSong,
        };
        self.set_sleep(choice);
    }

    pub(super) fn advance_sleep(&mut self) {
        let Sleep::At(deadline) = self.sleep else {
            return;
        };
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.sleep = Sleep::Off;
            self.set_playing(false);
            self.audio.volume(self.prefs.volume);
            self.status = Some("Good night. The sleep timer stopped the music".into());
            self.redraw();
        } else if left < SLEEP_FADE {
            self.audio
                .volume(self.prefs.volume * left.as_secs_f32() / SLEEP_FADE.as_secs_f32());
        }
    }

    /// A song cannot be played at all. Go on with the next one, unless nothing seems to work.
    pub(super) fn give_up_on_track(&mut self, message: String) {
        self.loading = false;
        self.failures += 1;
        let title = self
            .play_queue
            .current_item()
            .map(|item| item.title.clone())
            .unwrap_or_default();
        diagnostics::record(format_args!(
            "Track failed, {} in a row: {message}",
            self.failures
        ));
        let next = self
            .play_queue
            .next(false)
            .filter(|&next| Some(next) != self.play_queue.current);
        if let Some(next) = next
            && self.failures < 3
            && self.want_playing
        {
            self.load_queue_index(next, 0, true);
            self.status = Some(format!("{title} could not be played, so it was skipped"));
        } else {
            self.loaded = false;
            self.status = Some(format!("{title} could not be played: {message}"));
        }
        self.redraw();
    }
}

/// The hour on the wall clock of this computer.
#[cfg(target_os = "windows")]
fn local_hour() -> Option<u16> {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
    }
    let mut time = SystemTime::default();
    unsafe { GetLocalTime(&mut time) };
    Some(time.hour)
}

#[cfg(not(target_os = "windows"))]
fn local_hour() -> Option<u16> {
    None
}

pub fn greeting() -> &'static str {
    match local_hour() {
        Some(5..=11) => "Good morning",
        Some(12..=18) => "Good afternoon",
        Some(_) => "Good evening",
        None => "Welcome back",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yt_reflect_domain::catalog::{AlbumSummary, PlaylistSummary};

    #[test]
    fn hidden_and_disliked_items_leave_the_recommendations() {
        let song = |id: &str| {
            CatalogItem::Song(Track {
                video_id: id.into(),
                ..Default::default()
            })
        };
        let album = CatalogItem::Album(AlbumSummary {
            browse_id: "album".into(),
            ..Default::default()
        });
        let playlist = CatalogItem::Playlist(PlaylistSummary {
            id: "playlist".into(),
            ..Default::default()
        });
        let section = |items: Vec<CatalogItem>| ShelfSection {
            items,
            ..Default::default()
        };
        let feed = vec![
            section(vec![song("a"), song("b"), album.clone(), playlist]),
            section(vec![album]),
        ];
        let ids = |prefs: &Preferences| {
            let mut sections = feed.clone();
            filter_sections(prefs, &mut sections);
            sections
                .iter()
                .map(|s| s.items.iter().map(|i| i.id().to_owned()).collect())
                .collect::<Vec<Vec<String>>>()
        };
        let mut prefs = Preferences::default();
        assert_eq!(ids(&prefs).len(), 2);
        prefs.toggle_dislike("a");
        prefs.hide("playlist", "Playlist");
        assert_eq!(ids(&prefs)[0], ["b", "album"]);
        prefs.hide_recommended_albums = true;
        assert_eq!(ids(&prefs), [vec![String::from("b")]]);
    }

    #[test]
    fn the_sleep_timer_goes_through_every_choice() {
        let now = Instant::now();
        let mut sleep = Sleep::Off;
        let mut labels = Vec::new();
        loop {
            sleep = sleep.following(now);
            match sleep.label(now) {
                Some(label) => labels.push(label),
                None => break,
            }
        }
        assert_eq!(labels, ["15m", "30m", "45m", "60m", "End"]);
        let later = now + Duration::from_secs(8 * 60);
        let running = Sleep::Off.following(now);
        assert_eq!(running.label(later).as_deref(), Some("7m"));
        assert_eq!(
            running.following(later).label(later).as_deref(),
            Some("15m")
        );
    }
}
