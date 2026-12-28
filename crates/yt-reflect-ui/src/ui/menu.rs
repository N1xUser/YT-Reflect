use super::shell::segment_button;
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuPage {
    #[default]
    Main,
    Sleep,
    Lyrics,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SleepChoice {
    #[default]
    Off,
    Minutes(u16),
    EndOfSong,
}

impl SleepChoice {
    pub const ALL: [Self; 9] = [
        Self::Off,
        Self::Minutes(5),
        Self::Minutes(10),
        Self::Minutes(15),
        Self::Minutes(30),
        Self::Minutes(45),
        Self::Minutes(60),
        Self::Minutes(90),
        Self::EndOfSong,
    ];

    pub fn label(self) -> String {
        match self {
            Self::Off => String::from("Off"),
            Self::Minutes(60) => String::from("1 hour"),
            Self::Minutes(minutes) => format!("{minutes} minutes"),
            Self::EndOfSong => String::from("End of song"),
        }
    }
}

pub(super) fn context_menu_items(
    menu: &UiContextMenu,
    signed_in: bool,
) -> Vec<(Icon, &'static str, UiAction)> {
    let id = || menu.track_id.clone();
    let link = || UiAction::CopyLink {
        kind: menu.kind,
        id: menu.track_id.clone(),
    };
    let mut items = Vec::new();
    match menu.kind {
        UiItemKind::Album | UiItemKind::Playlist => {
            let whole = |verb| UiAction::Collection {
                kind: menu.kind,
                id: id(),
                verb,
            };
            items.push((Icon::Play, "Play", whole(CollectionVerb::Play)));
            items.push((
                Icon::Shuffle,
                "Shuffle play",
                whole(CollectionVerb::Shuffle),
            ));
            items.push((Icon::Queue, "Play next", whole(CollectionVerb::PlayNext)));
            items.push((Icon::Plus, "Add to queue", whole(CollectionVerb::Enqueue)));
            items.push((Icon::Download, "Download", whole(CollectionVerb::Download)));
            items.push((Icon::Link, "Copy link", link()));
            if menu.kind == UiItemKind::Playlist && signed_in {
                items.push((Icon::Heart, "Save to library", whole(CollectionVerb::Save)));
            }
        }
        UiItemKind::Artist => {
            let kind = menu.kind;
            items.push((
                Icon::Mic,
                "Go to artist",
                UiAction::OpenCard { kind, id: id() },
            ));
            items.push((Icon::Link, "Copy link", link()));
        }
        UiItemKind::Song | UiItemKind::Radio => {
            let local = menu.track_id.starts_with("local:");
            items.push((Icon::Queue, "Play next", UiAction::ContextPlayNext(id())));
            items.push((
                Icon::Plus,
                "Add to queue",
                UiAction::ContextAddToQueue(id()),
            ));
            if !local {
                items.push((
                    Icon::Radio,
                    "Start radio",
                    UiAction::ContextStartRadio(id()),
                ));
            }
            items.push(if menu.liked {
                (
                    Icon::HeartFilled,
                    "Remove from Liked Songs",
                    UiAction::ContextToggleLike(id()),
                )
            } else {
                (
                    Icon::Heart,
                    "Add to Liked Songs",
                    UiAction::ContextToggleLike(id()),
                )
            });
            if !local {
                items.push((
                    Icon::Dislike,
                    if menu.disliked {
                        "Remove dislike"
                    } else {
                        "Dislike"
                    },
                    UiAction::ContextToggleDislike(id()),
                ));
                items.push((
                    Icon::Folder,
                    "Add to playlist",
                    UiAction::OpenPlaylistPicker(id()),
                ));
                items.push((Icon::Link, "Copy link", link()));
            }
            if menu.in_playlist {
                items.push((
                    Icon::Trash,
                    "Remove from this playlist",
                    UiAction::ContextRemoveFromPlaylist(id()),
                ));
            }
            if let Some(index) = menu.queue_index {
                items.push((
                    Icon::Close,
                    "Remove from queue",
                    UiAction::ContextRemoveFromQueue(index),
                ));
            }
            if !local {
                items.push(match menu.download {
                    UiDownload::None => {
                        (Icon::Download, "Download", UiAction::ContextDownload(id()))
                    }
                    UiDownload::Done => (
                        Icon::Trash,
                        "Remove download",
                        UiAction::ContextRemoveDownload(id()),
                    ),
                    _ => (
                        Icon::Close,
                        "Cancel download",
                        UiAction::ContextRemoveDownload(id()),
                    ),
                });
            }
            if let Some(artist) = &menu.artist_id {
                items.push((
                    Icon::Mic,
                    "Go to artist",
                    UiAction::ContextGoToArtist(artist.clone()),
                ));
            }
            if let Some(album) = &menu.album_id {
                items.push((
                    Icon::Library,
                    "Go to album",
                    UiAction::ContextGoToAlbum(album.clone()),
                ));
            }
        }
    }
    if menu.playing {
        items.push((
            Icon::Timer,
            "Sleep timer",
            UiAction::OpenMenuPage(MenuPage::Sleep),
        ));
        items.push((
            Icon::Lyrics,
            "Lyrics",
            UiAction::OpenMenuPage(MenuPage::Lyrics),
        ));
        items.push((
            Icon::Comment,
            "Comments",
            UiAction::SetDrawer(DrawerTab::Comments),
        ));
        items.push((
            Icon::Equalizer,
            "Equalizer",
            UiAction::SetDrawer(DrawerTab::Equalizer),
        ));
        items.push((Icon::Share, "Open in browser", UiAction::Share));
    }
    if menu.recommended {
        items.push((
            Icon::Hide,
            "Do not recommend this",
            UiAction::ContextHide {
                id: id(),
                title: menu.title.clone(),
            },
        ));
    }
    items
}

fn quick_label(action: &UiAction, menu: &UiContextMenu) -> Option<&'static str> {
    if !matches!(menu.kind, UiItemKind::Song | UiItemKind::Radio) {
        return None;
    }
    Some(match action {
        UiAction::ContextToggleLike(_) if menu.liked => "Liked",
        UiAction::ContextToggleLike(_) => "Like",
        UiAction::ContextToggleDislike(_) => "Dislike",
        UiAction::OpenPlaylistPicker(_) => "Playlist",
        UiAction::CopyLink { .. } => "Copy link",
        UiAction::ContextDownload(_) => "Download",
        UiAction::ContextRemoveDownload(_) if menu.download == UiDownload::Done => "Remove",
        UiAction::ContextRemoveDownload(_) => "Cancel",
        _ => return None,
    })
}

fn panel(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [width, height]: [f32; 2],
    menu: &UiContextMenu,
    [w, h]: [f32; 2],
    state: &UiViewState,
    pal: &Palette,
) -> Rect {
    let pop = (0.84 + 0.16 * state.anim.context_pop.value).clamp(0.78, 1.06);
    let limit = if state.route != Route::NowPlaying && menu.y <= pal.dock_top {
        pal.dock_top - 6.0
    } else {
        height - 12.0
    };
    let rect = Rect::new(
        menu.x.clamp(16.0, (width - w - 16.0).max(16.0)),
        menu.y.clamp(12.0, (limit - h).max(12.0)) + (1.0 - pop) * 24.0,
        w,
        h,
    );
    scene.glass_styled(Glass {
        bounds: rect,
        radius: 18.0,
        tint: color(state.glass_config.surface_tint, 0.62),
        lens: 20.0,
        rim: 0.24,
        saturation: 1.55,
        aberration: 0.055,
        shadow: 0.48,
        is_side_panel: false,
    });
    scene.solid(rect.inset(1.0), 17.0, color(0x0D1018, 0.95));
    hits.push(Hit {
        bounds: rect,
        action: UiAction::Block,
    });
    rect
}

struct MenuRow<'a> {
    icon: Option<Icon>,
    label: &'a str,
    value: &'a str,
    opens: bool,
    action: UiAction,
}

fn menu_row(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    row: MenuRow<'_>,
    state: &UiViewState,
    pal: &Palette,
) {
    if is_hovered(&state.hover, &row.action) {
        scene.solid(rect, SEGMENT_RADIUS, color(0xFFFFFF, 0.12));
    }
    let middle = rect.y + rect.h * 0.5;
    if let Some(icon) = row.icon {
        scene.icon(
            Rect::new(rect.x + 12.0, middle - 9.0, 18.0, 18.0),
            icon,
            pal.text_primary,
        );
    }
    let label_w = rect.w - 48.0 - if row.value.is_empty() { 0.0 } else { 84.0 };
    scene.text_styled(
        Rect::new(rect.x + 40.0, middle - 8.0, label_w, 16.0),
        13.5,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        row.label,
    );
    let chevron = if row.opens { 22.0 } else { 0.0 };
    if row.opens {
        scene.icon(
            Rect::new(rect.x + rect.w - 24.0, middle - 7.0, 14.0, 14.0),
            Icon::ChevronRight,
            pal.text_secondary,
        );
    }
    if !row.value.is_empty() {
        scene.text_styled(
            Rect::new(rect.x + rect.w - 98.0 - chevron, middle - 8.0, 90.0, 16.0),
            12.5,
            TextWeight::Regular,
            TextAlign::Right,
            pal.text_secondary,
            row.value,
        );
    }
    hits.push(Hit {
        bounds: rect,
        action: row.action,
    });
}

pub(super) fn compose_context_menu(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    width: f32,
    height: f32,
    menu: &UiContextMenu,
    state: &UiViewState,
    pal: &Palette,
) {
    hits.push(Hit {
        bounds: Rect::new(0.0, 0.0, width, height),
        action: UiAction::CloseContextMenu,
    });
    match menu.page {
        MenuPage::Main => compose_main(scene, hits, [width, height], menu, state, pal),
        MenuPage::Sleep => compose_sleep(scene, hits, [width, height], menu, state, pal),
        MenuPage::Lyrics => compose_lyrics_page(scene, hits, [width, height], menu, state, pal),
    }
}

fn compose_main(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [width, height]: [f32; 2],
    menu: &UiContextMenu,
    state: &UiViewState,
    pal: &Palette,
) {
    let (quick, rows): (Vec<_>, Vec<_>) = context_menu_items(menu, state.account.signed_in)
        .into_iter()
        .partition(|(_, _, action)| quick_label(action, menu).is_some());
    let quick_h = if quick.is_empty() { 0.0 } else { 66.0 };
    let row_h = ((height - 40.0 - quick_h) / rows.len().max(1) as f32).min(36.0);
    let rect = panel(
        scene,
        hits,
        [width, height],
        menu,
        [304.0, quick_h + rows.len() as f32 * row_h + 16.0],
        state,
        pal,
    );
    let mut y = rect.y + 8.0;
    if !quick.is_empty() {
        let step = (rect.w - 16.0) / quick.len() as f32;
        for (index, (icon, _, action)) in quick.into_iter().enumerate() {
            let cell = Rect::new(rect.x + 8.0 + index as f32 * step, y, step, 52.0);
            if is_hovered(&state.hover, &action) {
                scene.solid(cell, SEGMENT_RADIUS, color(0xFFFFFF, 0.12));
            }
            scene.icon(
                Rect::new(cell.x + (cell.w - 20.0) * 0.5, cell.y + 8.0, 20.0, 20.0),
                icon,
                if icon == Icon::HeartFilled {
                    pal.accent
                } else {
                    pal.text_primary
                },
            );
            scene.text_styled(
                Rect::new(cell.x + 1.0, cell.y + 33.0, cell.w - 2.0, 13.0),
                10.0,
                TextWeight::Regular,
                TextAlign::Center,
                pal.text_secondary,
                quick_label(&action, menu).unwrap_or_default(),
            );
            hits.push(Hit {
                bounds: cell,
                action,
            });
        }
        scene.solid(
            Rect::new(rect.x + 12.0, y + 58.0, rect.w - 24.0, 1.0),
            0.0,
            color(0xFFFFFF, 0.10),
        );
        y += quick_h;
    }
    let sleep = state.sleep_label.as_deref().unwrap_or("Off");
    for (icon, label, action) in rows {
        let (value, opens) = match action {
            UiAction::OpenMenuPage(MenuPage::Sleep) => (sleep, true),
            UiAction::OpenMenuPage(_) => ("", true),
            _ => ("", false),
        };
        menu_row(
            scene,
            hits,
            Rect::new(rect.x + 8.0, y, rect.w - 16.0, row_h),
            MenuRow {
                icon: Some(icon),
                label,
                value,
                opens,
                action,
            },
            state,
            pal,
        );
        y += row_h;
    }
}

fn page_title(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    title: &str,
    menu: &UiContextMenu,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let (icon, action) = if menu.track_id.is_empty() {
        (Icon::Close, UiAction::CloseContextMenu)
    } else {
        (Icon::Back, UiAction::OpenMenuPage(MenuPage::Main))
    };
    menu_row(
        scene,
        hits,
        Rect::new(rect.x + 8.0, rect.y + 8.0, rect.w - 16.0, 36.0),
        MenuRow {
            icon: Some(icon),
            label: title,
            value: "",
            opens: false,
            action,
        },
        state,
        pal,
    );
    scene.solid(
        Rect::new(rect.x + 12.0, rect.y + 48.0, rect.w - 24.0, 1.0),
        0.0,
        color(0xFFFFFF, 0.10),
    );
    rect.y + 54.0
}

fn compose_sleep(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    size: [f32; 2],
    menu: &UiContextMenu,
    state: &UiViewState,
    pal: &Palette,
) {
    let row_h = 34.0;
    let rect = panel(
        scene,
        hits,
        size,
        menu,
        [240.0, 62.0 + SleepChoice::ALL.len() as f32 * row_h],
        state,
        pal,
    );
    let mut y = page_title(scene, hits, rect, "Sleep timer", menu, state, pal);
    for choice in SleepChoice::ALL {
        let active = state.sleep == choice;
        menu_row(
            scene,
            hits,
            Rect::new(rect.x + 8.0, y, rect.w - 16.0, row_h),
            MenuRow {
                icon: active.then_some(Icon::Check),
                label: &choice.label(),
                value: match &state.sleep_label {
                    Some(left) if active && matches!(choice, SleepChoice::Minutes(_)) => left,
                    _ => "",
                },
                opens: false,
                action: UiAction::SetSleep(choice),
            },
            state,
            pal,
        );
        y += row_h;
    }
}

fn compose_lyrics_page(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    size: [f32; 2],
    menu: &UiContextMenu,
    state: &UiViewState,
    pal: &Palette,
) {
    let rect = panel(scene, hits, size, menu, [280.0, 212.0], state, pal);
    let y = page_title(scene, hits, rect, "Lyrics", menu, state, pal);
    let left = rect.x + 20.0;
    for (dy, label, value) in [
        (
            10.0,
            "Source",
            if state.lyrics.is_empty() {
                "None found"
            } else if state.lyrics_source.is_empty() {
                "Unknown"
            } else {
                state.lyrics_source.as_str()
            },
        ),
        (
            38.0,
            "Timing",
            &format!("{:+.1} s", state.lyrics_offset_ms as f32 / 1000.0),
        ),
    ] {
        scene.text_styled(
            Rect::new(left, y + dy, 90.0, 16.0),
            13.5,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            label,
        );
        scene.text_styled(
            Rect::new(left + 90.0, y + dy, rect.w - 130.0, 16.0),
            13.0,
            TextWeight::Regular,
            TextAlign::Right,
            pal.text_secondary,
            value,
        );
    }
    let button_w = (rect.w - 40.0 - 16.0) / 3.0;
    for (index, (label, action)) in [
        ("Earlier", UiAction::NudgeLyrics(-500)),
        ("Reset", UiAction::NudgeLyrics(0)),
        ("Later", UiAction::NudgeLyrics(500)),
    ]
    .into_iter()
    .enumerate()
    {
        segment_button(
            scene,
            hits,
            Rect::new(
                left + index as f32 * (button_w + 8.0),
                y + 66.0,
                button_w,
                32.0,
            ),
            None,
            label,
            false,
            action,
            state,
            pal,
        );
    }
    menu_row(
        scene,
        hits,
        Rect::new(rect.x + 8.0, y + 110.0, rect.w - 16.0, 36.0),
        MenuRow {
            icon: Some(Icon::Lyrics),
            label: "Show lyrics",
            value: "",
            opens: false,
            action: UiAction::SetDrawer(DrawerTab::Lyrics),
        },
        state,
        pal,
    );
}
