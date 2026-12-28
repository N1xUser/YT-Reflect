use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use super::shell::{segment_button, segment_width};
use super::*;

const LINE_H: f32 = 20.0;
const TEXT_SIZE: f32 = 14.0;
const CLOSED_LINES: usize = 6;
const INDENT: f32 = 40.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelStatus {
    #[default]
    Idle,
    Loading,
    Ready,
    Unavailable,
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepliesState {
    #[default]
    None,
    Closed,
    Loading,
    Open,
}

#[derive(Clone, Debug, Default)]
pub struct UiComment {
    pub id: String,
    pub author: String,
    pub avatar: Option<TextureId>,
    pub published: String,
    pub text: String,
    pub likes: String,
    pub liked: bool,
    pub by_creator: bool,
    pub hearted: bool,
    pub depth: u8,
    pub replies: String,
    pub replies_state: RepliesState,
    pub expanded: bool,
    pub more_replies_of: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UiComments {
    pub status: PanelStatus,
    pub count: String,
    pub newest: bool,
    pub can_sort: bool,
    pub items: Vec<UiComment>,
    pub has_more: bool,
    pub loading_more: bool,
    pub focused: bool,
    pub replying_to: Option<String>,
    pub draft: String,
    pub sending: bool,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UiRelated {
    pub status: PanelStatus,
    pub tracks: Vec<UiTrack>,
    pub cards: Vec<UiCard>,
}

pub(super) fn wrap_text(text: &str, size: f32, weight: TextWeight, width: f32) -> Rc<Vec<String>> {
    thread_local! {
        static WRAPPED: RefCell<HashMap<u64, Rc<Vec<String>>>> = RefCell::default();
    }
    let mut hasher = DefaultHasher::new();
    (
        text,
        size.to_bits(),
        weight == TextWeight::Bold,
        width.round() as u32,
    )
        .hash(&mut hasher);
    let key = hasher.finish();
    WRAPPED.with_borrow_mut(|cache| {
        if cache.len() > 1024 {
            cache.clear();
        }
        Rc::clone(
            cache
                .entry(key)
                .or_insert_with(|| Rc::new(wrap_lines(text, size, weight, width * 0.96))),
        )
    })
}

fn wrap_lines(text: &str, size: f32, weight: TextWeight, width: f32) -> Vec<String> {
    let measure = |part: &str| crate::text::text_width(part, size, weight);
    let space = measure(" ");
    let mut lines = Vec::new();
    for paragraph in text.trim().split('\n') {
        let mut line = String::new();
        let mut used = 0.0;
        for word in paragraph.split_whitespace() {
            let word_w = measure(word);
            if !line.is_empty() && used + space + word_w <= width {
                line.push(' ');
                line.push_str(word);
                used += space + word_w;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            if word_w <= width {
                line.push_str(word);
                used = word_w;
                continue;
            }
            used = 0.0;
            for ch in word.chars() {
                let ch_w = measure(ch.encode_utf8(&mut [0; 4]));
                if !line.is_empty() && used + ch_w > width {
                    lines.push(std::mem::take(&mut line));
                    used = 0.0;
                }
                line.push(ch);
                used += ch_w;
            }
        }
        if !line.is_empty() || lines.last().is_none_or(|last: &String| !last.is_empty()) {
            lines.push(line);
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

fn compose_message(scene: &mut Scene, body: Rect, message: &str, pal: &Palette) {
    for (index, line) in wrap_text(message, 14.0, TextWeight::Regular, body.w)
        .iter()
        .enumerate()
    {
        scene.text_styled(
            Rect::new(
                body.x,
                body.y + 12.0 + index as f32 * LINE_H,
                body.w,
                LINE_H,
            ),
            14.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            line,
        );
    }
}

fn avatar(scene: &mut Scene, rect: Rect, image: Option<TextureId>, pal: &Palette) {
    scene.solid(rect, rect.w * 0.5, color(0x232836, 1.0));
    if image.is_some() {
        scene.image(rect, rect.w * 0.5, image);
    } else {
        scene.icon(rect.inset(rect.w * 0.22), Icon::User, pal.text_primary);
    }
}

pub(super) fn compose_comments(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    body: Rect,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let Some(comments) = state.comments else {
        compose_message(scene, body, "Play a song to read its comments.", pal);
        return 0.0;
    };
    match comments.status {
        PanelStatus::Idle => {
            compose_message(scene, body, "Play a song to read its comments.", pal);
            return 0.0;
        }
        PanelStatus::Loading => {
            compose_message(scene, body, "Loading comments...", pal);
            return 0.0;
        }
        PanelStatus::Unavailable => {
            compose_message(scene, body, "Comments are turned off for this song.", pal);
            return 0.0;
        }
        PanelStatus::Failed => {
            compose_message(scene, body, "Could not load the comments.", pal);
            segment_button(
                scene,
                hits,
                Rect::new(body.x, body.y + 44.0, 92.0, 32.0),
                None,
                "Try again",
                false,
                UiAction::ReloadComments,
                state,
                pal,
            );
            return 0.0;
        }
        PanelStatus::Ready => {}
    }

    let mut right = body.x + body.w;
    if comments.can_sort {
        for (label, newest) in [("Newest", true), ("Top", false)] {
            let w = segment_width(label);
            right -= w;
            segment_button(
                scene,
                hits,
                Rect::new(right, body.y, w, 32.0),
                None,
                label,
                comments.newest == newest,
                UiAction::SortComments { newest },
                state,
                pal,
            );
            right -= 6.0;
        }
    }
    scene.text_styled(
        Rect::new(body.x, body.y + 7.0, (right - body.x - 8.0).max(40.0), 18.0),
        15.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        if comments.count.is_empty() {
            "Comments"
        } else {
            &comments.count
        },
    );

    let list_y = compose_composer(
        scene,
        hits,
        [body.x, body.y + 42.0, body.w],
        comments,
        state,
        pal,
    );
    let list = Rect::new(body.x, list_y, body.w, (body.y + body.h - list_y).max(20.0));
    let total = clipped(scene, hits, list, |scene, hits| {
        let top = list.y - state.drawer_scroll_y;
        let mut y = top + 4.0;
        for comment in &comments.items {
            y = compose_comment(scene, hits, list, y, comment, state, pal);
        }
        if comments.items.is_empty() {
            compose_message(
                scene,
                Rect::new(list.x, y, list.w, 40.0),
                "Nobody has commented yet.",
                pal,
            );
            y += 40.0;
        }
        if comments.has_more || comments.loading_more {
            segment_button(
                scene,
                hits,
                Rect::new(list.x, y + 4.0, 128.0, 32.0),
                None,
                if comments.loading_more {
                    "Loading..."
                } else {
                    "Show more"
                },
                false,
                UiAction::LoadMoreComments,
                state,
                pal,
            );
            y += 44.0;
        }
        y + 8.0 - top
    });
    (total - list.h).max(0.0)
}

fn compose_composer(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [x, mut y, w]: [f32; 3],
    comments: &UiComments,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    avatar(
        scene,
        Rect::new(x, y + 2.0, 32.0, 32.0),
        state.account.avatar.filter(|_| state.account.signed_in),
        pal,
    );
    let field_x = x + 42.0;
    if !state.account.signed_in {
        let sign_w = segment_width("Sign in");
        scene.text_styled(
            Rect::new(field_x, y + 10.0, w - 52.0 - sign_w, 18.0),
            13.5,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            "Sign in to comment",
        );
        segment_button(
            scene,
            hits,
            Rect::new(x + w - sign_w, y + 2.0, sign_w, 32.0),
            None,
            "Sign in",
            false,
            UiAction::OpenAccountSettings,
            state,
            pal,
        );
        return y + 46.0;
    }

    let field_w = w - 42.0;
    let shown = if comments.draft.is_empty() && !comments.focused {
        String::from("Add a comment...")
    } else if comments.focused {
        format!("{}|", comments.draft)
    } else {
        comments.draft.clone()
    };
    let lines = wrap_text(&shown, 13.5, TextWeight::Regular, field_w - 24.0);
    let first = lines.len().saturating_sub(4);
    let shown_lines = lines.len().clamp(1, 4) as f32;
    let field = Rect::new(field_x, y, field_w, 17.0 + shown_lines * 19.0);
    scene.solid(
        field,
        SEGMENT_RADIUS,
        color(0xFFFFFF, if comments.focused { 0.14 } else { 0.08 }),
    );
    if comments.focused {
        scene.border(field, SEGMENT_RADIUS, 1.0, color(0xFFFFFF, 0.30));
    }
    for (index, line) in lines[first..].iter().enumerate() {
        scene.text_styled(
            Rect::new(
                field.x + 12.0,
                field.y + 9.0 + index as f32 * 19.0,
                field.w - 24.0,
                18.0,
            ),
            13.5,
            TextWeight::Regular,
            TextAlign::Left,
            if comments.draft.is_empty() && !comments.focused {
                pal.text_secondary
            } else {
                pal.text_primary
            },
            line,
        );
    }
    hits.push(Hit {
        bounds: field,
        action: UiAction::FocusComment,
    });
    y += field.h + 8.0;

    if comments.focused || !comments.draft.is_empty() {
        let mut right = x + w;
        for (label, action, active) in [
            (
                if comments.sending {
                    "Sending..."
                } else if comments.replying_to.is_some() {
                    "Reply"
                } else {
                    "Comment"
                },
                UiAction::SubmitComment,
                !comments.draft.trim().is_empty(),
            ),
            ("Cancel", UiAction::CancelComment, false),
        ] {
            let button_w = segment_width(label);
            right -= button_w;
            segment_button(
                scene,
                hits,
                Rect::new(right, y, button_w, 30.0),
                None,
                label,
                active,
                action,
                state,
                pal,
            );
            right -= 6.0;
        }
        if let Some(author) = &comments.replying_to {
            scene.text_styled(
                Rect::new(field_x, y + 7.0, (right - field_x).max(20.0), 16.0),
                12.5,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_secondary,
                format!("To {author}"),
            );
        }
        y += 38.0;
    }
    if let Some(note) = &comments.note {
        scene.text_styled(
            Rect::new(field_x, y, field_w, 16.0),
            12.5,
            TextWeight::Regular,
            TextAlign::Left,
            pal.accent,
            note,
        );
        y += 24.0;
    }
    y + 4.0
}

fn compose_comment(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    list: Rect,
    y: f32,
    comment: &UiComment,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let face = if comment.depth == 0 { 32.0 } else { 24.0 };
    let x = list.x + f32::from(comment.depth.min(2)) * INDENT;
    let text_x = x + face + 10.0;
    let text_w = (list.x + list.w - text_x).max(80.0);
    let lines = wrap_text(&comment.text, TEXT_SIZE, TextWeight::Regular, text_w);
    let long = lines.len() > CLOSED_LINES;
    let shown = if long && !comment.expanded {
        CLOSED_LINES
    } else {
        lines.len()
    };
    let mut h = 22.0 + shown as f32 * LINE_H;
    let expand_y = y + h;
    if long {
        h += 22.0;
    }
    let actions_y = y + h + 2.0;
    h += 32.0;
    let has_replies = comment.replies_state != RepliesState::None;
    let replies_y = y + h;
    if has_replies {
        h += 34.0;
    }
    let more_y = y + h;
    if comment.more_replies_of.is_some() {
        h += 36.0;
    }
    h += 8.0;
    if y + h < list.y || y > list.y + list.h {
        return y + h;
    }

    avatar(
        scene,
        Rect::new(x, y + 1.0, face, face),
        comment.avatar,
        pal,
    );
    let name_w =
        (crate::text::text_width(&comment.author, 13.0, TextWeight::Bold) + 4.0).min(text_w * 0.70);
    if comment.by_creator {
        scene.solid(
            Rect::new(text_x - 6.0, y - 1.0, name_w + 12.0, 20.0),
            7.0,
            color(0xFFFFFF, 0.16),
        );
    }
    scene.text_styled(
        Rect::new(text_x, y + 1.0, name_w, 16.0),
        13.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        &comment.author,
    );
    scene.text_styled(
        Rect::new(
            text_x + name_w + 10.0,
            y + 2.0,
            (text_w - name_w - 10.0).max(20.0),
            15.0,
        ),
        12.0,
        TextWeight::Regular,
        TextAlign::Left,
        pal.text_secondary,
        &comment.published,
    );
    for (index, line) in lines[..shown].iter().enumerate() {
        scene.text_styled(
            Rect::new(text_x, y + 21.0 + index as f32 * LINE_H, text_w, LINE_H),
            TEXT_SIZE,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_primary,
            line,
        );
    }
    if long {
        let action = UiAction::ExpandComment(comment.id.clone());
        let bounds = Rect::new(text_x, expand_y, 84.0, 20.0);
        scene.text_styled(
            Rect::new(bounds.x, bounds.y + 2.0, bounds.w, 16.0),
            12.5,
            TextWeight::Bold,
            TextAlign::Left,
            if is_hovered(&state.hover, &action) {
                pal.white
            } else {
                pal.text_secondary
            },
            if comment.expanded {
                "Show less"
            } else {
                "Read more"
            },
        );
        hits.push(Hit { bounds, action });
    }

    let like = UiAction::LikeComment(comment.id.clone());
    let likes_w = crate::text::text_width(&comment.likes, 12.5, TextWeight::Regular);
    let like_r = Rect::new(text_x - 6.0, actions_y, 32.0 + likes_w, 26.0);
    if is_hovered(&state.hover, &like) {
        scene.solid(like_r, 7.0, color(0xFFFFFF, 0.12));
    }
    scene.icon(
        Rect::new(like_r.x + 5.0, like_r.y + 5.0, 16.0, 16.0),
        Icon::Like,
        if comment.liked {
            pal.accent
        } else {
            pal.text_secondary
        },
    );
    scene.text_styled(
        Rect::new(like_r.x + 26.0, like_r.y + 5.0, likes_w + 6.0, 16.0),
        12.5,
        TextWeight::Regular,
        TextAlign::Left,
        pal.text_secondary,
        &comment.likes,
    );
    hits.push(Hit {
        bounds: like_r,
        action: like,
    });
    let mut x_action = like_r.x + like_r.w + 10.0;
    if comment.hearted {
        scene.icon(
            Rect::new(x_action, actions_y + 5.0, 16.0, 16.0),
            Icon::HeartFilled,
            pal.accent,
        );
        x_action += 26.0;
    }
    let reply = UiAction::ReplyToComment(comment.id.clone());
    let reply_r = Rect::new(x_action, actions_y, 50.0, 26.0);
    if is_hovered(&state.hover, &reply) {
        scene.solid(reply_r, 7.0, color(0xFFFFFF, 0.12));
    }
    scene.text_styled(
        Rect::new(reply_r.x, reply_r.y + 5.0, reply_r.w, 16.0),
        12.5,
        TextWeight::Bold,
        TextAlign::Center,
        pal.text_secondary,
        "Reply",
    );
    hits.push(Hit {
        bounds: reply_r,
        action: reply,
    });

    if has_replies {
        let open = comment.replies_state == RepliesState::Open;
        let label = match comment.replies_state {
            RepliesState::Loading => String::from("Loading replies..."),
            RepliesState::Open => String::from("Hide replies"),
            _ if comment.replies.is_empty() => String::from("Replies"),
            _ => format!("Replies ({})", comment.replies),
        };
        segment_button(
            scene,
            hits,
            Rect::new(text_x - 6.0, replies_y, segment_width(&label) + 18.0, 28.0),
            Some(if open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            }),
            &label,
            false,
            UiAction::ToggleReplies(comment.id.clone()),
            state,
            pal,
        );
    }
    if let Some(parent) = &comment.more_replies_of {
        segment_button(
            scene,
            hits,
            Rect::new(text_x - 6.0, more_y, 150.0, 28.0),
            None,
            "Show more replies",
            false,
            UiAction::LoadMoreReplies(parent.clone()),
            state,
            pal,
        );
    }
    y + h
}

pub(super) fn compose_related(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    body: Rect,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let message = match state.related.map(|related| related.status) {
        None | Some(PanelStatus::Idle) => "Play a song to see what goes with it.",
        Some(PanelStatus::Loading) => "Looking for related music...",
        Some(PanelStatus::Unavailable) => "Nothing related to this song.",
        Some(PanelStatus::Failed) => "Could not load related music.",
        Some(PanelStatus::Ready) => "",
    };
    let Some(related) = state.related.filter(|_| message.is_empty()) else {
        compose_message(scene, body, message, pal);
        return 0.0;
    };
    let total = clipped(scene, hits, body, |scene, hits| {
        let top = body.y - state.drawer_scroll_y;
        let mut y = top;
        let visible = |y: f32, h: f32| y + h >= body.y && y <= body.y + body.h;
        if !related.tracks.is_empty() {
            settings::compose_heading(scene, body.x, y + 6.0, body.w, "You might also like", pal);
            y += 36.0;
        }
        for track in &related.tracks {
            if visible(y, 54.0) {
                compose_track_row(
                    scene,
                    hits,
                    Rect::new(body.x, y, body.w, 54.0),
                    track,
                    is_current(state, track),
                    UiAction::PlayCard {
                        kind: UiItemKind::Song,
                        id: track.id.clone(),
                    },
                    state,
                    pal,
                );
            }
            y += 58.0;
        }
        if !related.cards.is_empty() {
            settings::compose_heading(
                scene,
                body.x,
                y + 12.0,
                body.w,
                "Artists, albums and playlists",
                pal,
            );
            y += 42.0;
        }
        for card in &related.cards {
            if visible(y, 56.0) {
                compose_related_card(
                    scene,
                    hits,
                    Rect::new(body.x, y, body.w, 56.0),
                    card,
                    state,
                    pal,
                );
            }
            y += 60.0;
        }
        y + 8.0 - top
    });
    (total - body.h).max(0.0)
}

fn compose_related_card(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    card: &UiCard,
    state: &UiViewState,
    pal: &Palette,
) {
    let action = UiAction::OpenCard {
        kind: card.kind,
        id: card.id.clone(),
    };
    if is_hovered(&state.hover, &action) {
        scene.solid(rect, 12.0, color(0xFFFFFF, 0.08));
    }
    let radius = if card.kind == UiItemKind::Artist {
        22.0
    } else {
        8.0
    };
    scene.image(
        Rect::new(rect.x + 8.0, rect.y + 6.0, 44.0, 44.0),
        radius,
        card.image,
    );
    for (dy, size, weight, ink, text) in [
        (11.0, 14.0, TextWeight::Bold, pal.text_primary, &card.title),
        (
            31.0,
            12.0,
            TextWeight::Regular,
            pal.text_secondary,
            &card.subtitle,
        ),
    ] {
        scene.text_styled(
            Rect::new(rect.x + 64.0, rect.y + dy, rect.w - 76.0, size + 4.0),
            size,
            weight,
            TextAlign::Left,
            ink,
            text,
        );
    }
    hits.push(Hit {
        bounds: rect,
        action,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_lines_keep_every_word_and_fit() {
        let text = "First line with several words that need more than one row\n\nSecond paragraph and averyveryveryveryveryveryveryverylongwordwithoutspaces";
        let lines = wrap_text(text, 14.0, TextWeight::Regular, 160.0);
        assert!(lines.len() > 4);
        assert!(
            lines
                .iter()
                .all(|line| crate::text::text_width(line, 14.0, TextWeight::Regular) <= 160.0)
        );
        let joined: String = lines
            .iter()
            .flat_map(|line| line.split_whitespace())
            .collect();
        let original: String = text.split_whitespace().collect();
        assert_eq!(joined, original);
    }
}
