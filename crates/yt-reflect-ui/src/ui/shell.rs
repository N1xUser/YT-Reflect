use super::*;

pub(super) fn panel_glass(bounds: Rect, radius: f32, tint: Color, side: bool) -> Glass {
    Glass {
        bounds,
        radius,
        tint,
        lens: 5.0,
        rim: 0.05,
        saturation: 1.35,
        aberration: 0.01,
        shadow: 0.0,
        is_side_panel: side,
    }
}

pub(super) fn compose_top_header(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    state: &UiViewState,
    pal: &Palette,
) {
    if state.glass_config.glass_nav_bar {
        scene.glass_styled(panel_glass(
            rect,
            0.0,
            color(state.glass_config.surface_tint, 0.52),
            false,
        ));
    } else {
        scene.solid(rect, 0.0, color(0x06080D, 0.94));
    }

    let cy = rect.y + (rect.h - 34.0) * 0.5;
    let mut x = rect.x + 16.0;
    for (icon, action, enabled) in [
        (Icon::Back, UiAction::Back, state.can_go_back),
        (Icon::ChevronRight, UiAction::Forward, state.can_go_forward),
        (Icon::Refresh, UiAction::RefreshHome, true),
    ] {
        glass_circle_button_dim(
            scene,
            hits,
            Rect::new(x, cy, 34.0, 34.0),
            icon,
            action,
            enabled,
            &state.hover,
            pal,
        );
        x += 40.0;
    }

    let search_x = x + 8.0;
    let right = rect.x + rect.w - 100.0;
    let search = Rect::new(
        search_x,
        rect.y + (rect.h - 38.0) * 0.5,
        (right - search_x).clamp(55.0, 440.0),
        38.0,
    );
    compose_search_field(scene, hits, search, state, pal);

    let profile = Rect::new(rect.x + rect.w - 92.0, cy, 34.0, 34.0);
    if state.account.signed_in && state.account.avatar.is_some() {
        scene.image(profile, 17.0, state.account.avatar);
        hits.push(Hit {
            bounds: profile,
            action: UiAction::OpenAccountSettings,
        });
    } else {
        glass_circle_button(
            scene,
            hits,
            profile,
            Icon::User,
            UiAction::OpenAccountSettings,
            state.route == Route::Settings && state.settings_tab == SettingsTab::Account,
            &state.hover,
            pal,
        );
    }
    glass_circle_button(
        scene,
        hits,
        Rect::new(rect.x + rect.w - 50.0, cy, 34.0, 34.0),
        Icon::Settings,
        UiAction::OpenSettings,
        state.route == Route::Settings && state.settings_tab != SettingsTab::Account,
        &state.hover,
        pal,
    );
}

fn compose_search_field(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    state: &UiViewState,
    pal: &Palette,
) {
    scene.glass_styled(Glass {
        bounds: rect,
        radius: 19.0,
        tint: if state.search_focused {
            color(0x1C202E, 0.56)
        } else {
            color(state.glass_config.surface_tint, 0.42)
        },
        lens: 14.0,
        rim: if state.search_focused { 0.34 } else { 0.16 },
        saturation: 1.50,
        aberration: 0.04,
        shadow: 0.22,
        is_side_panel: false,
    });
    scene.icon(
        Rect::new(rect.x + 14.0, rect.y + 10.0, 18.0, 18.0),
        Icon::Search,
        if state.search_focused {
            pal.text_primary
        } else {
            pal.text_secondary
        },
    );
    let empty = state.search_query.is_empty();
    let query = if empty && !state.search_focused {
        "Search songs, albums, artists, playlists".to_owned()
    } else if state.search_focused {
        format!("{}|", state.search_query)
    } else {
        state.search_query.clone()
    };
    scene.text_styled(
        Rect::new(rect.x + 40.0, rect.y + 10.0, rect.w - 78.0, 18.0),
        14.0,
        if empty {
            TextWeight::Regular
        } else {
            TextWeight::Bold
        },
        TextAlign::Left,
        if empty && !state.search_focused {
            pal.text_dim
        } else {
            pal.text_primary
        },
        query,
    );
    hits.push(Hit {
        bounds: rect,
        action: UiAction::FocusSearch,
    });
    if empty {
        scene.icon(
            Rect::new(rect.x + rect.w - 30.0, rect.y + 10.0, 18.0, 18.0),
            Icon::Mic,
            pal.text_secondary,
        );
    } else {
        let clear = Rect::new(rect.x + rect.w - 34.0, rect.y + 5.0, 28.0, 28.0);
        scene.icon(clear.inset(6.0), Icon::Close, pal.text_primary);
        hits.push(Hit {
            bounds: clear,
            action: UiAction::ClearSearch,
        });
    }
}

fn sidebar_heading(scene: &mut Scene, rect: Rect, label: &str, pal: &Palette) {
    scene.text_styled(
        Rect::new(rect.x + 20.0, rect.y, rect.w - 60.0, 16.0),
        12.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_dim,
        label,
    );
}

fn sidebar_divider(scene: &mut Scene, rect: Rect, y: f32) {
    scene.solid(
        Rect::new(rect.x + 14.0, y, rect.w - 28.0, 1.0),
        0.5,
        color(0xFFFFFF, 0.08),
    );
}

pub(super) fn compose_sidebar(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    collapsed: bool,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let tint = if state.glass_config.side_panel.enabled {
        color(state.glass_config.side_panel.surface_tint, 0.50)
    } else {
        color(state.glass_config.surface_tint, 0.52)
    };
    if state.glass_config.glass_side_panel {
        scene.glass_styled(panel_glass(rect, 0.0, tint, true));
    } else {
        scene.solid(rect, 0.0, color(0x06080D, 0.94));
    }
    scene.solid(
        Rect::new(rect.x + rect.w - 1.0, rect.y, 1.0, rect.h),
        0.0,
        color(0xFFFFFF, 0.08),
    );

    let menu = Rect::new(
        if collapsed {
            rect.x + (rect.w - 34.0) * 0.5
        } else {
            rect.x + 14.0
        },
        rect.y + (HEADER_H - 34.0) * 0.5,
        34.0,
        34.0,
    );
    glass_circle_button(
        scene,
        hits,
        menu,
        Icon::Menu,
        UiAction::ToggleSidebar,
        false,
        &state.hover,
        pal,
    );
    if !collapsed {
        scene.logo(Rect::new(rect.x + 60.0, rect.y + 14.0, 28.0, 28.0));
        scene.text_styled(
            Rect::new(rect.x + 98.0, rect.y + 17.0, rect.w - 106.0, 22.0),
            17.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            "Reflect",
        );
    }

    let footer_h = 98.0;
    let footer_y = rect.y + rect.h - footer_h;
    let list = Rect::new(
        rect.x,
        rect.y + HEADER_H,
        rect.w,
        (footer_y - rect.y - HEADER_H).max(0.0),
    );
    let content_h = clipped(scene, hits, list, |scene, hits| {
        compose_sidebar_list(scene, hits, list, collapsed, state, pal)
    });

    sidebar_divider(scene, rect, footer_y);
    compose_sidebar_footer(
        scene,
        hits,
        Rect::new(rect.x, footer_y, rect.w, footer_h),
        collapsed,
        state,
        pal,
    );
    (content_h - list.h).max(0.0)
}

fn compose_sidebar_list(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    collapsed: bool,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let top = rect.y - state.sidebar_scroll_y;
    let mut y = top + 8.0;
    let row = |y: f32, h: f32| Rect::new(rect.x + 10.0, y, rect.w - 20.0, h);
    for tab in [
        NavTab::Home,
        NavTab::Explore,
        NavTab::Radio,
        NavTab::Library,
        NavTab::Search,
    ] {
        sidebar_row(
            scene,
            hits,
            row(y, 40.0),
            tab.icon(),
            tab.label(),
            collapsed,
            state.route == Route::Tab(tab),
            UiAction::SelectTab(tab),
            state,
            pal,
        );
        y += 42.0;
    }

    y += 8.0;
    sidebar_divider(scene, rect, y);
    y += 12.0;
    if !collapsed {
        sidebar_heading(scene, Rect::new(rect.x, y, rect.w, 16.0), "Library", pal);
        y += 24.0;
    }
    for (filter, label, icon) in [
        (
            LibraryFilter::RecentlyPlayed,
            "Recently Played",
            Icon::Timer,
        ),
        (LibraryFilter::Artists, "Artists", Icon::Mic),
        (LibraryFilter::Albums, "Albums", Icon::Library),
        (LibraryFilter::LikedSongs, "Liked Songs", Icon::HeartFilled),
        (LibraryFilter::Downloaded, "Downloaded", Icon::Download),
        (LibraryFilter::Stats, "Stats", Icon::Equalizer),
    ] {
        sidebar_row(
            scene,
            hits,
            row(y, 34.0),
            icon,
            label,
            collapsed,
            state.route == Route::LibrarySection(filter),
            UiAction::OpenLibrarySection(filter),
            state,
            pal,
        );
        y += 36.0;
    }

    y += 8.0;
    sidebar_divider(scene, rect, y);
    y += 12.0;
    if !collapsed {
        sidebar_heading(scene, Rect::new(rect.x, y, rect.w, 16.0), "Playlists", pal);
        let plus = Rect::new(rect.x + rect.w - 38.0, y - 4.0, 24.0, 24.0);
        if is_hovered(&state.hover, &UiAction::ToggleNewPlaylist) {
            scene.solid(plus, 8.0, color(0xFFFFFF, 0.12));
        }
        scene.icon(plus.inset(4.0), Icon::Plus, pal.text_secondary);
        hits.push(Hit {
            bounds: plus,
            action: UiAction::ToggleNewPlaylist,
        });
        y += 24.0;
    }
    sidebar_row(
        scene,
        hits,
        row(y, 34.0),
        Icon::Explore,
        "All Playlists",
        collapsed,
        matches!(
            state.route,
            Route::LibrarySection(LibraryFilter::Playlists | LibraryFilter::All)
        ),
        UiAction::OpenLibrarySection(LibraryFilter::All),
        state,
        pal,
    );
    y += 38.0;

    if state.playlists.is_empty() && !state.account.signed_in && !collapsed {
        scene.text_styled(
            Rect::new(rect.x + 20.0, y + 2.0, rect.w - 32.0, 18.0),
            13.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            "Sign in to see your playlists",
        );
        segment_button(
            scene,
            hits,
            Rect::new(rect.x + 20.0, y + 28.0, 96.0, 32.0),
            Some(Icon::User),
            "Sign in",
            false,
            UiAction::OpenAccountSettings,
            state,
            pal,
        );
        y += 68.0;
    }

    for playlist in state.playlists {
        let bounds = row(y, 38.0);
        y += 40.0;
        if bounds.y + bounds.h < rect.y || bounds.y > rect.y + rect.h {
            continue;
        }
        let action = UiAction::OpenPlaylist(playlist.id.clone());
        if is_card_hovered(state, bounds, &action) {
            scene.solid(bounds, 10.0, color(0xFFFFFF, 0.08));
        }
        let thumb_x = if collapsed {
            bounds.x + (bounds.w - 28.0) * 0.5
        } else {
            bounds.x + 9.0
        };
        scene.image(
            Rect::new(thumb_x, bounds.y + 5.0, 28.0, 28.0),
            7.0,
            playlist.image,
        );
        if !collapsed {
            scene.text_styled(
                Rect::new(thumb_x + 38.0, bounds.y + 11.0, bounds.w - 56.0, 16.0),
                13.0,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_secondary,
                &playlist.title,
            );
        }
        hits.push(Hit { bounds, action });
    }
    y + 8.0 - top
}

fn compose_sidebar_footer(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    collapsed: bool,
    state: &UiViewState,
    pal: &Palette,
) {
    let in_settings = state.route == Route::Settings;
    let account_active = in_settings && state.settings_tab == SettingsTab::Account;
    let account = Rect::new(rect.x + 10.0, rect.y + 6.0, rect.w - 20.0, 46.0);
    if account_active || is_hovered(&state.hover, &UiAction::OpenAccountSettings) {
        scene.solid(account, 10.0, color(0xFFFFFF, 0.09));
    }
    let avatar = Rect::new(
        if collapsed {
            account.x + (account.w - 30.0) * 0.5
        } else {
            account.x + 6.0
        },
        account.y + 8.0,
        30.0,
        30.0,
    );
    if state.account.signed_in && state.account.avatar.is_some() {
        scene.image(avatar, 15.0, state.account.avatar);
    } else {
        scene.solid(avatar, 15.0, color(0x232836, 1.0));
        scene.icon(avatar.inset(6.0), Icon::User, pal.text_primary);
    }
    if !collapsed {
        let name = if state.account.signed_in && !state.account.name.is_empty() {
            state.account.name.as_str()
        } else {
            "Your profile"
        };
        let detail = if !state.account.signed_in {
            "Sign in with Google"
        } else if !state.account.handle.is_empty() {
            state.account.handle.as_str()
        } else if !state.account.email.is_empty() {
            state.account.email.as_str()
        } else {
            "YouTube Music connected"
        };
        scene.text_styled(
            Rect::new(account.x + 46.0, account.y + 7.0, account.w - 54.0, 16.0),
            13.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            name,
        );
        scene.text_styled(
            Rect::new(account.x + 46.0, account.y + 24.0, account.w - 54.0, 14.0),
            11.0,
            TextWeight::Regular,
            TextAlign::Left,
            if state.account.signed_in {
                pal.switch_green
            } else {
                pal.text_dim
            },
            detail,
        );
    }
    hits.push(Hit {
        bounds: account,
        action: UiAction::OpenAccountSettings,
    });
    sidebar_row(
        scene,
        hits,
        Rect::new(rect.x + 10.0, rect.y + 54.0, rect.w - 20.0, 38.0),
        Icon::Settings,
        "Settings",
        collapsed,
        in_settings && !account_active,
        UiAction::OpenSettings,
        state,
        pal,
    );
}

pub(super) fn segment_width(label: &str) -> f32 {
    (crate::text::text_width(label, 13.0, TextWeight::Bold) + 24.0).ceil()
}

#[expect(clippy::too_many_arguments)]
pub(super) fn segment_button(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    icon: Option<Icon>,
    label: &str,
    active: bool,
    action: UiAction,
    state: &UiViewState,
    pal: &Palette,
) {
    scene.solid(
        rect,
        SEGMENT_RADIUS,
        if active {
            pal.white
        } else if is_hovered(&state.hover, &action) {
            color(0xFFFFFF, 0.18)
        } else {
            color(0xFFFFFF, 0.10)
        },
    );
    let ink = if active {
        pal.dark_ink
    } else {
        pal.text_primary
    };
    let mut text = Rect::new(rect.x, rect.y + (rect.h - 16.0) * 0.5, rect.w, 16.0);
    let mut align = TextAlign::Center;
    if let Some(icon) = icon {
        let side = 16.0;
        let x = if label.is_empty() {
            rect.x + (rect.w - side) * 0.5
        } else {
            rect.x + 11.0
        };
        scene.icon(
            Rect::new(x, rect.y + (rect.h - side) * 0.5, side, side),
            icon,
            ink,
        );
        text.x = x + side + 8.0;
        text.w = rect.x + rect.w - text.x - 4.0;
        align = TextAlign::Left;
    }
    if !label.is_empty() {
        scene.text_styled(text, 13.0, TextWeight::Bold, align, ink, label);
    }
    hits.push(Hit {
        bounds: rect,
        action,
    });
}

const PANEL_TABS: [(DrawerTab, &str, Icon); 5] = [
    (DrawerTab::Lyrics, "Lyrics", Icon::Lyrics),
    (DrawerTab::Queue, "Up next", Icon::Queue),
    (DrawerTab::Comments, "Comments", Icon::Comment),
    (DrawerTab::Related, "Related", Icon::Sparkles),
    (DrawerTab::Equalizer, "EQ", Icon::Equalizer),
];

pub(super) fn panel_tabs_width(compact: bool, shown: DrawerTab) -> f32 {
    PANEL_TABS
        .iter()
        .map(|(tab, label, _)| {
            if compact && *tab != shown {
                36.0
            } else {
                segment_width(label)
            }
        })
        .sum::<f32>()
        + 4.0 * (PANEL_TABS.len() as f32 - 1.0)
}

pub(super) fn compose_panel_tabs(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [mut x, y]: [f32; 2],
    compact: bool,
    shown: DrawerTab,
    state: &UiViewState,
    pal: &Palette,
) {
    for (tab, label, icon) in PANEL_TABS {
        let icon_only = compact && tab != shown;
        let w = if icon_only {
            36.0
        } else {
            segment_width(label)
        };
        if tab == DrawerTab::Lyrics && tab != shown && state.lyrics_missing {
            let rect = Rect::new(x, y, w, 32.0);
            scene.solid(rect, SEGMENT_RADIUS, color(0xFF453A, 0.16));
            if icon_only {
                unavailable_icon(
                    scene,
                    Rect::new(rect.x + (rect.w - 16.0) * 0.5, rect.y + 8.0, 16.0, 16.0),
                    icon,
                    pal,
                );
            } else {
                scene.text_styled(
                    Rect::new(rect.x, rect.y + 8.0, rect.w, 16.0),
                    13.0,
                    TextWeight::Bold,
                    TextAlign::Center,
                    pal.unavailable,
                    label,
                );
            }
            hits.push(Hit {
                bounds: rect,
                action: UiAction::Block,
            });
            x += w + 4.0;
            continue;
        }
        segment_button(
            scene,
            hits,
            Rect::new(x, y, w, 32.0),
            icon_only.then_some(icon),
            if icon_only { "" } else { label },
            tab == shown,
            UiAction::SetDrawer(tab),
            state,
            pal,
        );
        x += w + 4.0;
    }
}

struct BarButton {
    icon: Icon,
    action: UiAction,
    active: bool,
}

fn bar_button(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    button: BarButton,
    state: &UiViewState,
    pal: &Palette,
) {
    let BarButton {
        icon,
        action,
        active,
    } = button;
    if is_hovered(&state.hover, &action) {
        scene.solid(rect, 9.0, color(0xFFFFFF, 0.12));
    }
    scene.icon(
        rect.inset((rect.w - 19.0) * 0.5),
        icon,
        if active { pal.accent } else { pal.white },
    );
    if active {
        scene.solid(
            Rect::new(rect.x + rect.w * 0.5 - 2.0, rect.y + rect.h + 1.0, 4.0, 4.0),
            2.0,
            pal.accent,
        );
    }
    hits.push(Hit {
        bounds: rect,
        action,
    });
}

pub(super) fn compose_player_bar(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    state: &UiViewState,
    pal: &Palette,
) {
    let pal = &pal.over_artwork();
    let radius = rect.h * 0.5;
    if state.glass_config.glass_mini_player {
        scene.glass_styled(Glass {
            bounds: rect,
            radius,
            tint: pal.glass_dark,
            lens: 20.0,
            rim: 0.22,
            saturation: 1.55,
            aberration: 0.06,
            shadow: 0.42,
            is_side_panel: false,
        });
    } else {
        scene.solid(rect, radius, color(0x11131A, 0.96));
    }
    hits.push(Hit {
        bounds: rect,
        action: UiAction::OpenNowPlaying,
    });

    let center = rect.x + rect.w * 0.5;
    let middle = rect.y + rect.h * 0.5;
    let upper = rect.y + 25.0;
    let seek_half = (rect.w * 0.16).clamp(118.0, 220.0);
    let timed = rect.w >= 900.0;
    let clear = seek_half + if timed { 52.0 } else { 10.0 };
    let button = |x: f32| Rect::new(x, middle - 16.0, 32.0, 32.0);
    let transport = |x: f32| Rect::new(x, upper - 16.0, 32.0, 32.0);

    let art = Rect::new(rect.x + 20.0, middle - 23.0, 46.0, 46.0);
    scene.artwork_or_image(art, 8.0, state.playback.image);
    let title = if state.playback.title.is_empty() {
        "Not Playing"
    } else {
        &state.playback.title
    };
    let artist = if state.playback.artist.is_empty() {
        "Select a song"
    } else {
        &state.playback.artist
    };
    let text_x = art.x + art.w + 12.0;
    let space = center - clear.max(112.0) - text_x;
    // Without room for the three buttons, the song keeps its name and the last ones leave.
    let kept = (((space - 78.0) / 32.0).floor().max(0.0) as usize).min(3);
    let room = (space - 8.0 - kept as f32 * 32.0).max(60.0);
    let used = crate::text::text_width(title, 14.0, TextWeight::Bold).max(crate::text::text_width(
        artist,
        12.5,
        TextWeight::Regular,
    ));
    let text_w = (used + 6.0).min(room);
    scene.text_styled(
        Rect::new(text_x, middle - 19.0, text_w, 18.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        title,
    );
    let artist_rect = Rect::new(text_x, middle + 2.0, text_w, 16.0);
    scene.text_styled(
        artist_rect,
        12.5,
        TextWeight::Regular,
        TextAlign::Left,
        pal.text_secondary,
        artist,
    );
    if state.playback.artist_id.is_some() {
        hits.push(Hit {
            bounds: artist_rect,
            action: UiAction::OpenCurrentArtist,
        });
    }
    let mut x = text_x + text_w + 6.0;
    let menu_at = |x: f32| UiAction::OpenContextMenu {
        track_id: state.playback.id.clone(),
        x,
        y: rect.y - 12.0,
    };
    for entry in [
        BarButton {
            icon: if state.playback.liked {
                Icon::HeartFilled
            } else {
                Icon::Heart
            },
            action: UiAction::ToggleLike,
            active: state.playback.liked,
        },
        BarButton {
            icon: Icon::Dislike,
            action: UiAction::ToggleDislike,
            active: state.playback.disliked,
        },
        BarButton {
            icon: Icon::More,
            action: if state.playback.id.is_empty() {
                UiAction::MoreMenu
            } else {
                menu_at(x + 64.0)
            },
            active: false,
        },
    ]
    .into_iter()
    .take(kept)
    {
        bar_button(scene, hits, button(x), entry, state, pal);
        x += 32.0;
    }

    for (offset, entry) in [
        (
            -108.0,
            BarButton {
                icon: Icon::Shuffle,
                action: UiAction::ToggleShuffle,
                active: state.shuffle,
            },
        ),
        (
            -64.0,
            BarButton {
                icon: Icon::Previous,
                action: UiAction::Previous,
                active: false,
            },
        ),
        (
            32.0,
            BarButton {
                icon: Icon::Next,
                action: UiAction::Next,
                active: false,
            },
        ),
        (
            76.0,
            BarButton {
                icon: if state.playback.repeat_mode == 2 {
                    Icon::RepeatOne
                } else {
                    Icon::Repeat
                },
                action: UiAction::ToggleRepeat,
                active: state.playback.repeat_mode > 0,
            },
        ),
    ] {
        bar_button(scene, hits, transport(center + offset), entry, state, pal);
    }
    let play = Rect::new(center - 18.0, upper - 18.0, 36.0, 36.0);
    let play = if is_hovered(&state.hover, &UiAction::TogglePlay) {
        play.inset(-1.5)
    } else {
        play
    };
    scene.solid(play, play.w * 0.5, pal.white);
    scene.icon(
        play.inset(play.w * 0.27),
        if state.playback.playing {
            Icon::Pause
        } else {
            Icon::Play
        },
        pal.dark_ink,
    );
    hits.push(Hit {
        bounds: play,
        action: UiAction::TogglePlay,
    });

    let right = rect.x + rect.w - 18.0;
    let avail = right - (center + clear);
    let drawer = |tab| {
        UiAction::SetDrawer(if state.drawer == tab {
            DrawerTab::None
        } else {
            tab
        })
    };
    let mut x = right;
    for (needs, entry) in [
        (
            0.0,
            BarButton {
                icon: Icon::ChevronUp,
                action: UiAction::OpenNowPlaying,
                active: false,
            },
        ),
        (
            0.0,
            BarButton {
                icon: Icon::Queue,
                action: drawer(DrawerTab::Queue),
                active: state.drawer == DrawerTab::Queue,
            },
        ),
        (
            0.0,
            BarButton {
                icon: Icon::Lyrics,
                action: drawer(DrawerTab::Lyrics),
                active: state.drawer == DrawerTab::Lyrics,
            },
        ),
        (
            256.0,
            BarButton {
                icon: Icon::Comment,
                action: drawer(DrawerTab::Comments),
                active: state.drawer == DrawerTab::Comments,
            },
        ),
        (
            288.0,
            BarButton {
                icon: Icon::Equalizer,
                action: drawer(DrawerTab::Equalizer),
                active: state.drawer == DrawerTab::Equalizer,
            },
        ),
        (
            320.0,
            BarButton {
                icon: Icon::Output,
                action: UiAction::AudioOutput,
                active: false,
            },
        ),
    ] {
        if avail < needs {
            continue;
        }
        x -= 32.0;
        if entry.icon == Icon::Lyrics && state.lyrics_missing && !entry.active {
            let rect = button(x);
            unavailable_icon(scene, rect.inset(6.5), Icon::Lyrics, pal);
            hits.push(Hit {
                bounds: rect,
                action: UiAction::Block,
            });
            continue;
        }
        bar_button(scene, hits, button(x), entry, state, pal);
    }
    if avail >= 352.0 {
        x -= 32.0;
        let action = UiAction::OpenSleepMenu {
            x: x - 100.0,
            y: rect.y - 12.0,
        };
        let active = state.sleep_label.is_some();
        bar_button(
            scene,
            hits,
            button(x),
            BarButton {
                icon: Icon::Timer,
                action,
                active,
            },
            state,
            pal,
        );
    }
    if avail >= 224.0 {
        x -= 90.0;
        compose_slider(
            scene,
            hits,
            Rect::new(x, middle - 10.0, 80.0, 20.0),
            if state.playback.muted {
                0.0
            } else {
                state.playback.volume
            },
            UiAction::Volume(0.0),
            true,
            pal.white,
        );
        x -= 38.0;
    } else {
        x -= 32.0;
    }
    if x > center + clear.max(112.0) {
        bar_button(
            scene,
            hits,
            button(x),
            BarButton {
                icon: if state.playback.muted || state.playback.volume <= 0.001 {
                    Icon::VolumeMute
                } else {
                    Icon::VolumeHigh
                },
                action: UiAction::ToggleMute,
                active: false,
            },
            state,
            pal,
        );
    }
    let duration = state.playback.duration_ns;
    let progress = state.preview_seek.unwrap_or(if duration > 0 {
        (state.playback.position_ns as f64 / duration as f64) as f32
    } else {
        0.0
    });
    let seek = Rect::new(center - seek_half, rect.y + 46.0, seek_half * 2.0, 14.0);
    if timed {
        for (x, align, time) in [
            (
                seek.x - 58.0,
                TextAlign::Right,
                format_time(shown_position(state)),
            ),
            (
                seek.x + seek.w + 8.0,
                TextAlign::Left,
                format_duration(&state.playback),
            ),
        ] {
            scene.text_styled(
                Rect::new(x, seek.y, 50.0, 14.0),
                11.0,
                TextWeight::Bold,
                align,
                pal.text_secondary,
                time,
            );
        }
    }
    compose_buffered(scene, seek, state);
    if state.player_config.wavy_seek_bar && duration > 0 {
        compose_wavy_slider(
            scene,
            hits,
            seek,
            progress,
            state.anim.wave_phase,
            UiAction::Seek(0.0),
            pal.white,
        );
    } else {
        compose_slider(
            scene,
            hits,
            seek,
            progress,
            UiAction::Seek(0.0),
            duration > 0,
            pal.white,
        );
    }
}

/// The buttons in the corner of Now Playing. The tabs live inside the panel they open.
pub(super) fn compose_now_playing_actions(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    area_w: f32,
    opens_panel: bool,
    state: &UiViewState,
    pal: &Palette,
) {
    let mut x = area_w - 22.0;
    let panel = opens_panel.then_some((Icon::Queue, UiAction::SetDrawer(DrawerTab::Queue), false));
    for (icon, action, active) in [
        (
            Icon::Layout,
            UiAction::ToggleLayoutMenu,
            state.layout_menu_open,
        ),
        (Icon::Fullscreen, UiAction::ToggleFullscreen, false),
    ]
    .into_iter()
    .chain(panel)
    {
        x -= 42.0;
        glass_circle_button(
            scene,
            hits,
            Rect::new(x, 18.0, 42.0, 42.0),
            icon,
            action,
            active,
            &state.hover,
            pal,
        );
        x -= 6.0;
    }
}
