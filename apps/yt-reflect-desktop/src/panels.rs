use yt_reflect_domain::catalog::{Comment, CommentsPage, RelatedPage};
use yt_reflect_ui::ui::{PanelStatus, RepliesState, SleepChoice, UiComment, UiComments, UiRelated};

use super::*;
use crate::library::Sleep;

const MAX_COMMENT: usize = 4000;
const MAX_LYRICS_OFFSET: i32 = 30_000;

struct Entry {
    data: Comment,
    expanded: bool,
}

struct Thread {
    head: Entry,
    replies: Vec<Entry>,
    next: Option<String>,
    state: RepliesState,
}

#[derive(Default)]
pub(super) struct CommentsPanel {
    video_id: String,
    epoch: u64,
    threads: Vec<Thread>,
    next: Option<String>,
    top: Option<String>,
    newest: Option<String>,
    create: Option<String>,
    reply_to: Option<String>,
    pub(super) ui: UiComments,
}

#[derive(Default)]
pub(super) struct RelatedPanel {
    video_id: String,
    epoch: u64,
    pub(super) ui: UiRelated,
}

fn entries(comments: Vec<Comment>) -> impl Iterator<Item = Entry> {
    comments.into_iter().map(|data| Entry {
        data,
        expanded: false,
    })
}

fn threads(comments: Vec<Comment>) -> impl Iterator<Item = Thread> {
    entries(comments).map(|head| Thread {
        next: head.data.replies_token.clone(),
        state: if head.data.replies_token.is_some() {
            RepliesState::Closed
        } else {
            RepliesState::None
        },
        head,
        replies: Vec::new(),
    })
}

fn to_ui(entry: &Entry, artwork: &mut ArtworkCache) -> UiComment {
    let comment = &entry.data;
    UiComment {
        id: comment.id.clone(),
        author: comment.author.clone(),
        avatar: artwork.register_thumb(Some(&comment.avatar_url)),
        published: comment.published.clone(),
        text: comment.text.clone(),
        likes: if comment.liked && !comment.likes_when_liked.is_empty() {
            comment.likes_when_liked.clone()
        } else {
            comment.likes.clone()
        },
        liked: comment.liked,
        by_creator: comment.by_creator,
        hearted: comment.hearted,
        depth: comment.depth,
        replies: comment.replies.clone(),
        expanded: entry.expanded,
        ..Default::default()
    }
}

impl CommentsPanel {
    fn entry(&mut self, id: &str) -> Option<&mut Entry> {
        self.threads
            .iter_mut()
            .flat_map(|thread| std::iter::once(&mut thread.head).chain(&mut thread.replies))
            .find(|entry| entry.data.id == id)
    }

    fn thread(&mut self, id: &str) -> Option<&mut Thread> {
        self.threads
            .iter_mut()
            .find(|thread| thread.head.data.id == id)
    }

    fn rebuild(&mut self, artwork: &mut ArtworkCache) {
        self.ui.items.clear();
        for thread in &self.threads {
            let mut head = to_ui(&thread.head, artwork);
            head.replies_state = thread.state;
            self.ui.items.push(head);
            if thread.state != RepliesState::Open {
                continue;
            }
            self.ui
                .items
                .extend(thread.replies.iter().map(|reply| to_ui(reply, artwork)));
            if thread.next.is_some()
                && !thread.replies.is_empty()
                && let Some(last) = self.ui.items.last_mut()
            {
                last.more_replies_of = Some(thread.head.data.id.clone());
            }
        }
        self.ui.has_more = self.next.is_some();
        self.ui.can_sort = self.top.is_some() && self.newest.is_some();
    }
}

pub(super) fn edit_text(
    buffer: &mut String,
    key: &Key,
    text: Option<&str>,
    modifiers: &Modifiers,
    max: usize,
) -> bool {
    if key == &Key::Named(NamedKey::Backspace) {
        buffer.pop();
        return true;
    }
    if modifiers.state().control_key() || modifiers.state().alt_key() {
        return false;
    }
    let before = buffer.len();
    for ch in text.unwrap_or_default().chars() {
        if !ch.is_control() && buffer.len() < max {
            buffer.push(ch);
        }
    }
    buffer.len() != before
}

impl App {
    fn current_video(&self) -> Option<String> {
        match &self.play_queue.current_item()?.source {
            TrackSource::YouTube { video_id, .. } => Some(video_id.clone()),
            TrackSource::Local(_) => None,
        }
    }

    pub(super) fn update_panels(&mut self) {
        match self.drawer {
            DrawerTab::Comments => {
                let current = self.current_video();
                if self.play_queue.current_item().is_none() {
                    self.comments.ui.status = PanelStatus::Idle;
                } else if let Some(video_id) = current {
                    if self.comments.video_id != video_id {
                        self.load_comments(video_id);
                    }
                } else if self.comments.ui.status != PanelStatus::Unavailable {
                    self.reset_comments(String::new(), PanelStatus::Unavailable);
                }
                if self.max_drawer_scroll_y > 0.0
                    && self.drawer_scroll_y >= self.max_drawer_scroll_y - 240.0
                {
                    self.load_more_comments();
                }
            }
            DrawerTab::Related => {
                let current = self.current_video();
                if self.play_queue.current_item().is_none() {
                    self.related.ui.status = PanelStatus::Idle;
                } else if let Some(video_id) = current {
                    if self.related.video_id != video_id {
                        self.related = RelatedPanel {
                            epoch: self.related.epoch.wrapping_add(1),
                            video_id: video_id.clone(),
                            ui: UiRelated {
                                status: PanelStatus::Loading,
                                ..Default::default()
                            },
                        };
                        self.reset_drawer_scroll();
                        self.backend.send(BackendJob::Related {
                            epoch: self.related.epoch,
                            video_id,
                        });
                        self.redraw();
                    }
                } else {
                    self.related.video_id.clear();
                    self.related.ui.status = PanelStatus::Unavailable;
                }
            }
            _ => {}
        }
    }

    fn reset_drawer_scroll(&mut self) {
        self.drawer_scroll_y = 0.0;
        self.drawer_scroll_spring = Spring::new(0.0, 170.0, 25.0);
    }

    fn reset_comments(&mut self, video_id: String, status: PanelStatus) {
        self.comments = CommentsPanel {
            video_id,
            epoch: self.comments.epoch.wrapping_add(1),
            ui: UiComments {
                status,
                ..Default::default()
            },
            ..Default::default()
        };
        self.reset_drawer_scroll();
        self.redraw();
    }

    fn load_comments(&mut self, video_id: String) {
        self.reset_comments(video_id.clone(), PanelStatus::Loading);
        self.backend.send(BackendJob::Comments {
            epoch: self.comments.epoch,
            video_id,
        });
    }

    fn load_more_comments(&mut self) {
        if self.comments.ui.loading_more || self.comments.ui.status != PanelStatus::Ready {
            return;
        }
        let Some(token) = self.comments.next.take() else {
            return;
        };
        self.comments.ui.loading_more = true;
        self.backend.send(BackendJob::CommentsMore {
            epoch: self.comments.epoch,
            token,
            replace: false,
            parent: None,
        });
        self.redraw();
    }

    fn load_replies(&mut self, id: &str) {
        let epoch = self.comments.epoch;
        let Some(thread) = self.comments.thread(id) else {
            return;
        };
        let Some(token) = thread.next.take() else {
            return;
        };
        if thread.replies.is_empty() {
            thread.state = RepliesState::Loading;
        }
        self.backend.send(BackendJob::CommentsMore {
            epoch,
            token,
            replace: false,
            parent: Some(id.to_owned()),
        });
    }

    pub(super) fn comment_action(&mut self, action: UiAction) {
        match action {
            UiAction::ReloadComments => self.comments.video_id.clear(),
            UiAction::SortComments { newest } => {
                let token = if newest {
                    self.comments.newest.clone()
                } else {
                    self.comments.top.clone()
                };
                if self.comments.ui.newest != newest
                    && let Some(token) = token
                {
                    self.comments.ui.newest = newest;
                    self.comments.ui.loading_more = true;
                    self.comments.epoch = self.comments.epoch.wrapping_add(1);
                    self.backend.send(BackendJob::CommentsMore {
                        epoch: self.comments.epoch,
                        token,
                        replace: true,
                        parent: None,
                    });
                }
            }
            UiAction::LoadMoreComments => self.load_more_comments(),
            UiAction::LoadMoreReplies(id) => self.load_replies(&id),
            UiAction::ToggleReplies(id) => {
                let Some(thread) = self.comments.thread(&id) else {
                    return;
                };
                match thread.state {
                    RepliesState::Open => thread.state = RepliesState::Closed,
                    RepliesState::Closed if !thread.replies.is_empty() => {
                        thread.state = RepliesState::Open;
                    }
                    RepliesState::Closed => self.load_replies(&id),
                    RepliesState::None | RepliesState::Loading => {}
                }
            }
            UiAction::ExpandComment(id) => {
                if let Some(entry) = self.comments.entry(&id) {
                    entry.expanded = !entry.expanded;
                }
            }
            UiAction::LikeComment(id) => self.like_comment(&id),
            UiAction::ReplyToComment(id) => {
                if !self.backend.is_authenticated() {
                    self.status = Some("Sign in with Google to reply".into());
                    return;
                }
                let Some(author) = self
                    .comments
                    .entry(&id)
                    .filter(|entry| entry.data.reply_params.is_some())
                    .map(|entry| entry.data.author.clone())
                else {
                    self.status = Some("Replies are closed for this comment".into());
                    return;
                };
                self.comments.reply_to = Some(id);
                self.comments.ui.replying_to = Some(author);
                self.comments.ui.focused = true;
                self.search_focused = false;
            }
            UiAction::FocusComment => {
                self.comments.ui.focused = true;
                self.search_focused = false;
            }
            UiAction::CancelComment => {
                self.comments.ui.focused = false;
                self.comments.ui.draft.clear();
                self.comments.ui.replying_to = None;
                self.comments.ui.note = None;
                self.comments.reply_to = None;
            }
            UiAction::SubmitComment => self.send_comment(),
            _ => {}
        }
        self.comments.rebuild(&mut self.artwork);
    }

    fn like_comment(&mut self, id: &str) {
        if !self.backend.is_authenticated() {
            self.status = Some("Sign in with Google to like comments".into());
            return;
        }
        let epoch = self.comments.epoch;
        let Some(entry) = self.comments.entry(id) else {
            return;
        };
        let action = if entry.data.liked {
            entry.data.unlike_action.clone()
        } else {
            entry.data.like_action.clone()
        };
        let Some(action) = action else {
            self.status = Some("This comment cannot be liked".into());
            return;
        };
        entry.data.liked = !entry.data.liked;
        self.backend.send(BackendJob::LikeComment {
            epoch,
            id: id.to_owned(),
            action,
        });
    }

    fn send_comment(&mut self) {
        let text = self.comments.ui.draft.trim().to_owned();
        if text.is_empty() || self.comments.ui.sending {
            return;
        }
        let parent = self.comments.reply_to.clone();
        let params = match &parent {
            Some(id) => self
                .comments
                .entry(id)
                .and_then(|entry| entry.data.reply_params.clone()),
            None => self.comments.create.clone(),
        };
        let Some(params) = params else {
            self.comments.ui.note = Some("YouTube does not allow comments here".into());
            return;
        };
        self.comments.ui.sending = true;
        self.comments.ui.note = None;
        self.backend.send(BackendJob::SendComment {
            epoch: self.comments.epoch,
            params,
            parent,
            text,
        });
    }

    pub(super) fn comment_key(&mut self, key: &Key, text: Option<&str>) -> bool {
        let control = self.modifiers.state().control_key();
        match key {
            Key::Named(NamedKey::Escape) => self.comments.ui.focused = false,
            Key::Named(NamedKey::Enter) if control => self.activate(UiAction::SubmitComment),
            Key::Named(NamedKey::Enter) => self.comments.ui.draft.push('\n'),
            Key::Character(ch) if control && ch.eq_ignore_ascii_case("v") => {
                if let Ok(pasted) = clipboard::read_text() {
                    let room = MAX_COMMENT.saturating_sub(self.comments.ui.draft.len());
                    self.comments.ui.draft.extend(
                        pasted
                            .chars()
                            .filter(|ch| !ch.is_control() || *ch == '\n')
                            .take(room),
                    );
                }
            }
            _ => {
                return edit_text(
                    &mut self.comments.ui.draft,
                    key,
                    text,
                    &self.modifiers,
                    MAX_COMMENT,
                );
            }
        }
        true
    }

    pub(super) fn comments_loaded(
        &mut self,
        epoch: u64,
        result: Result<Option<CommentsPage>, String>,
    ) {
        if epoch != self.comments.epoch {
            return;
        }
        match result {
            Ok(Some(page)) => {
                self.comments.ui.status = PanelStatus::Ready;
                self.comments.ui.count = page.count.unwrap_or_default();
                self.comments.threads = threads(page.comments).collect();
                self.comments.next = page.continuation;
                self.comments.top = page.top_token;
                self.comments.newest = page.newest_token;
                self.comments.create = page.create_params;
            }
            Ok(None) => self.comments.ui.status = PanelStatus::Unavailable,
            Err(error) => {
                diagnostics::record(format_args!("Comments failed: {error}"));
                self.comments.ui.status = PanelStatus::Failed;
            }
        }
        self.comments.rebuild(&mut self.artwork);
    }

    pub(super) fn more_comments_loaded(
        &mut self,
        epoch: u64,
        replace: bool,
        parent: Option<String>,
        result: Result<CommentsPage, String>,
    ) {
        if epoch != self.comments.epoch {
            return;
        }
        if parent.is_none() {
            self.comments.ui.loading_more = false;
        }
        match (result, parent) {
            (Ok(page), Some(parent)) => {
                if let Some(thread) = self.comments.thread(&parent) {
                    thread.replies.extend(entries(page.comments));
                    thread.next = page.continuation;
                    thread.state = if thread.replies.is_empty() {
                        RepliesState::None
                    } else {
                        RepliesState::Open
                    };
                }
            }
            (Ok(page), None) => {
                if replace {
                    self.comments.threads.clear();
                    self.reset_drawer_scroll();
                }
                self.comments.threads.extend(threads(page.comments));
                self.comments.next = page.continuation;
            }
            (Err(error), parent) => {
                diagnostics::record(format_args!("More comments failed: {error}"));
                self.status = Some("Could not load more comments".into());
                if let Some(thread) = parent.and_then(|id| self.comments.thread(&id)) {
                    thread.next = thread.head.data.replies_token.clone();
                    if thread.state == RepliesState::Loading {
                        thread.state = RepliesState::Closed;
                    }
                }
            }
        }
        self.comments.rebuild(&mut self.artwork);
    }

    pub(super) fn comment_sent(
        &mut self,
        epoch: u64,
        parent: Option<String>,
        text: String,
        result: Result<(), String>,
    ) {
        if epoch != self.comments.epoch {
            self.status = Some(match result {
                Ok(()) => String::from("Comment sent"),
                Err(error) => format!("The comment was not sent: {error}"),
            });
            return;
        }
        self.comments.ui.sending = false;
        if let Err(error) = result {
            self.comments.ui.note = Some(format!("Not sent: {error}"));
            return;
        }
        let session = self.auth_session.as_ref();
        let mut data = Comment {
            id: format!("sent-{}", self.comments.threads.len()),
            author: session
                .and_then(|session| {
                    session
                        .account_handle
                        .clone()
                        .or_else(|| session.account_name.clone())
                })
                .unwrap_or_else(|| String::from("You")),
            avatar_url: session
                .and_then(|session| session.account_avatar_url.clone())
                .unwrap_or_default(),
            published: String::from("just now"),
            text,
            ..Default::default()
        };
        let thread = parent.and_then(|id| {
            self.comments.threads.iter_mut().find(|thread| {
                thread.head.data.id == id || thread.replies.iter().any(|reply| reply.data.id == id)
            })
        });
        if let Some(thread) = thread {
            data.depth = 1;
            data.id = format!("{}-{}", data.id, thread.replies.len());
            thread.replies.push(Entry {
                data,
                expanded: false,
            });
            thread.state = RepliesState::Open;
        } else {
            self.comments
                .threads
                .splice(0..0, threads(vec![data]))
                .for_each(drop);
            self.reset_drawer_scroll();
        }
        self.comment_action(UiAction::CancelComment);
    }

    pub(super) fn comment_like_failed(&mut self, epoch: u64, id: &str, error: &str) {
        self.status = Some(format!("The like was not saved: {error}"));
        if epoch == self.comments.epoch {
            if let Some(entry) = self.comments.entry(id) {
                entry.data.liked = !entry.data.liked;
            }
            self.comments.rebuild(&mut self.artwork);
        }
    }

    pub(super) fn related_loaded(&mut self, epoch: u64, result: Result<RelatedPage, String>) {
        if epoch != self.related.epoch {
            return;
        }
        let page = match result {
            Ok(page) => page,
            Err(error) => {
                diagnostics::record(format_args!("Related music failed: {error}"));
                self.related.ui.status = PanelStatus::Failed;
                return;
            }
        };
        for track in &page.songs {
            self.index_track(track);
        }
        let songs = page
            .songs
            .iter()
            .filter(|track| {
                !self.prefs.is_disliked(&track.video_id) && !self.prefs.is_hidden(&track.video_id)
            })
            .map(|track| track_to_ui(track, &mut self.artwork))
            .collect();
        let hide_albums = self.prefs.hide_recommended_albums;
        let items = page
            .artists
            .into_iter()
            .map(CatalogItem::Artist)
            .chain(
                page.albums
                    .into_iter()
                    .filter(|_| !hide_albums)
                    .map(CatalogItem::Album),
            )
            .chain(page.playlists.into_iter().map(CatalogItem::Playlist));
        self.related.ui.cards = items
            .map(|item| catalog_item_to_card(&item, &mut self.artwork))
            .collect();
        self.related.ui.tracks = songs;
        self.related.ui.status =
            if self.related.ui.tracks.is_empty() && self.related.ui.cards.is_empty() {
                PanelStatus::Unavailable
            } else {
                PanelStatus::Ready
            };
    }

    pub(super) fn set_sleep(&mut self, choice: SleepChoice) {
        self.sleep = match choice {
            SleepChoice::Off => Sleep::Off,
            SleepChoice::Minutes(minutes) => {
                self.sleep_minutes = minutes;
                Sleep::At(Instant::now() + Duration::from_secs(u64::from(minutes) * 60))
            }
            SleepChoice::EndOfSong => Sleep::EndOfTrack,
        };
        self.audio.volume(self.prefs.volume);
        self.status = Some(match choice {
            SleepChoice::Off => String::from("Sleep timer off"),
            SleepChoice::Minutes(minutes) => format!("Music stops in {minutes} minutes"),
            SleepChoice::EndOfSong => String::from("Music stops after this song"),
        });
    }

    pub(super) fn sleep_choice(&self) -> SleepChoice {
        match self.sleep {
            Sleep::Off => SleepChoice::Off,
            Sleep::At(_) => SleepChoice::Minutes(self.sleep_minutes),
            Sleep::EndOfTrack => SleepChoice::EndOfSong,
        }
    }

    pub(super) fn lyrics_offset(&self) -> i32 {
        self.play_queue
            .current_item()
            .and_then(|item| self.prefs.lyrics_offsets.get(&item.id).copied())
            .unwrap_or(0)
    }

    pub(super) fn show_lyrics(&mut self) {
        let offset = i64::from(self.lyrics_offset());
        let shift = |at: u64| at.saturating_add_signed(offset);
        self.lyrics_ui = lyrics_to_ui(&self.lyrics);
        for line in &mut self.lyrics_ui {
            line.at_ms = line.at_ms.map(shift);
            for word in &mut line.words {
                word.at_ms = shift(word.at_ms);
            }
        }
    }

    pub(super) fn nudge_lyrics(&mut self, change: i32) {
        let Some(id) = self.play_queue.current_item().map(|item| item.id.clone()) else {
            return;
        };
        let offset = if change == 0 {
            0
        } else {
            (self.lyrics_offset() + change).clamp(-MAX_LYRICS_OFFSET, MAX_LYRICS_OFFSET)
        };
        if offset == 0 {
            self.prefs.lyrics_offsets.remove(&id);
        } else {
            self.prefs.lyrics_offsets.insert(id, offset);
        }
        self.show_lyrics();
        self.checkpoint();
    }

    pub(super) fn copy_link(&mut self, kind: UiItemKind, id: &str) {
        let url = music_link(kind, id);
        self.status = Some(match clipboard::write_text(&url) {
            Ok(()) => String::from("Link copied"),
            Err(error) => error,
        });
    }

    pub(super) fn toggle_fullscreen(&self) {
        if let Some(window) = &self.window {
            window.set_fullscreen(
                window
                    .fullscreen()
                    .is_none()
                    .then_some(winit::window::Fullscreen::Borderless(None)),
            );
        }
    }
}

fn music_link(kind: UiItemKind, id: &str) -> String {
    match kind {
        UiItemKind::Song | UiItemKind::Radio => format!("https://music.youtube.com/watch?v={id}"),
        UiItemKind::Artist => format!("https://music.youtube.com/channel/{id}"),
        UiItemKind::Album => format!("https://music.youtube.com/browse/{id}"),
        UiItemKind::Playlist => format!(
            "https://music.youtube.com/playlist?list={}",
            id.strip_prefix("VL").unwrap_or(id)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_the_right_page() {
        assert_eq!(
            music_link(UiItemKind::Playlist, "VLPL123"),
            "https://music.youtube.com/playlist?list=PL123"
        );
        assert_eq!(
            music_link(UiItemKind::Song, "abc"),
            "https://music.youtube.com/watch?v=abc"
        );
    }

    #[test]
    fn typing_respects_the_limit_and_shortcuts() {
        let mut text = String::from("ab");
        let none = Modifiers::default();
        let key = Key::Character("c".into());
        assert!(edit_text(&mut text, &key, Some("c"), &none, 3));
        assert!(!edit_text(&mut text, &key, Some("c"), &none, 3));
        assert_eq!(text, "abc");
        let control = Modifiers::from(winit::keyboard::ModifiersState::CONTROL);
        assert!(!edit_text(&mut text, &key, Some("c"), &control, 9));
        let backspace = Key::Named(NamedKey::Backspace);
        assert!(edit_text(&mut text, &backspace, None, &none, 9));
        assert_eq!(text, "ab");
    }
}
