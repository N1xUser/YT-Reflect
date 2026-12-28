use super::shell::segment_button;
use super::*;

const NAV_W: f32 = 236.0;
const CONTENT_W: f32 = 760.0;

pub(super) enum Control<'a> {
    Switch {
        enabled: bool,
        action: UiAction,
    },
    Button {
        label: &'a str,
        action: UiAction,
        active: bool,
    },
    Value(&'a str),
}

pub(super) struct SettingRow<'a> {
    pub label: &'a str,
    pub detail: &'a str,
    pub control: Control<'a>,
}

impl<'a> SettingRow<'a> {
    pub fn switch(label: &'a str, detail: &'a str, enabled: bool, action: UiAction) -> Self {
        Self {
            label,
            detail,
            control: Control::Switch { enabled, action },
        }
    }

    pub fn button(label: &'a str, detail: &'a str, button: &'a str, action: UiAction) -> Self {
        Self {
            label,
            detail,
            control: Control::Button {
                label: button,
                action,
                active: false,
            },
        }
    }

    pub fn value(label: &'a str, value: &'a str) -> Self {
        Self {
            label,
            detail: "",
            control: Control::Value(value),
        }
    }
}

pub(super) fn compose_heading(
    scene: &mut Scene,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    pal: &Palette,
) {
    scene.text_styled(
        Rect::new(x, y, w, 20.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_secondary,
        label,
    );
}

pub(super) fn compose_section(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [x, mut y, w]: [f32; 3],
    title: &str,
    rows: &[SettingRow<'_>],
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    if !title.is_empty() {
        compose_heading(scene, x, y, w, title, pal);
        y += 28.0;
    }
    let height = |row: &SettingRow<'_>| if row.detail.is_empty() { 46.0 } else { 60.0 };
    let total: f32 = rows.iter().map(height).sum();
    scene.solid(Rect::new(x, y, w, total), 14.0, pal.surface);
    scene.border(Rect::new(x, y, w, total), 14.0, 1.0, color(0xFFFFFF, 0.06));
    for (index, row) in rows.iter().enumerate() {
        let h = height(row);
        let rect = Rect::new(x, y, w, h);
        if index > 0 {
            scene.solid(
                Rect::new(x + 14.0, y, w - 28.0, 1.0),
                0.0,
                color(0xFFFFFF, 0.06),
            );
        }
        compose_setting_row(scene, hits, rect, row, state, pal);
        y += h;
    }
    y + 22.0
}

fn compose_setting_row(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    row: &SettingRow<'_>,
    state: &UiViewState,
    pal: &Palette,
) {
    let control_w = match &row.control {
        Control::Switch { .. } => 64.0,
        Control::Button { label, .. } => shell::segment_width(label),
        Control::Value(value) => {
            (crate::text::text_width(value, 13.0, TextWeight::Bold) + 4.0).min(rect.w * 0.5)
        }
    };
    let text_w = (rect.w - control_w - 44.0).max(60.0);
    let label_y = if row.detail.is_empty() {
        rect.y + (rect.h - 18.0) * 0.5
    } else {
        rect.y + 11.0
    };
    match &row.control {
        Control::Switch { enabled, action } => {
            if is_hovered(&state.hover, action) {
                scene.solid(rect.inset(2.0), 12.0, color(0xFFFFFF, 0.04));
            }
            compose_switch(
                scene,
                Rect::new(
                    rect.x + rect.w - 64.0,
                    rect.y + (rect.h - 24.0) * 0.5,
                    50.0,
                    24.0,
                ),
                *enabled,
                action,
                state,
                pal,
            );
            hits.push(Hit {
                bounds: rect,
                action: action.clone(),
            });
        }
        Control::Button {
            label,
            action,
            active,
        } => segment_button(
            scene,
            hits,
            Rect::new(
                rect.x + rect.w - control_w - 14.0,
                rect.y + (rect.h - 32.0) * 0.5,
                control_w,
                32.0,
            ),
            None,
            label,
            *active,
            action.clone(),
            state,
            pal,
        ),
        Control::Value(value) => scene.text_styled(
            Rect::new(
                rect.x + rect.w - control_w - 14.0,
                rect.y + (rect.h - 16.0) * 0.5,
                control_w,
                16.0,
            ),
            13.0,
            TextWeight::Bold,
            TextAlign::Right,
            pal.text_secondary,
            *value,
        ),
    }
    scene.text_styled(
        Rect::new(rect.x + 16.0, label_y, text_w, 18.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        row.label,
    );
    if !row.detail.is_empty() {
        scene.text_styled(
            Rect::new(rect.x + 16.0, rect.y + 32.0, text_w, 16.0),
            12.5,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            row.detail,
        );
    }
}

fn matches_search(tab: SettingsTab, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.split_whitespace().all(|word| {
        tab.label().to_lowercase().contains(word)
            || tab.detail().to_lowercase().contains(word)
            || tab.keywords().contains(word)
    })
}

pub(super) fn settings_sheet_rect(width: f32, height: f32, bottom: f32) -> Rect {
    let side = if width < 900.0 { 14.0 } else { 32.0 };
    let w = (width - side * 2.0).min(1180.0);
    let bottom = if bottom < height {
        bottom - 14.0
    } else {
        height - 20.0
    };
    let h = (bottom - 20.0).clamp(220.0, 980.0);
    Rect::new(
        (width - w) * 0.5,
        (20.0 + (bottom - 20.0 - h) * 0.5).max(20.0),
        w,
        h,
    )
}

pub(super) struct SheetScroll {
    pub content: f32,
    pub nav: f32,
    pub nav_rect: Rect,
}

pub(super) fn compose_settings_sheet(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    width: f32,
    height: f32,
    state: &UiViewState,
    pal: &Palette,
) -> SheetScroll {
    let full = Rect::new(0.0, 0.0, width, height);
    scene.set_layer(Layer::Base);
    scene.solid(full, 0.0, color(0x030407, 0.80));
    hits.push(Hit {
        bounds: full,
        action: UiAction::CloseSettings,
    });

    let sheet = settings_sheet_rect(width, height, pal.dock_top);
    let pop = (1.0 - state.anim.route_pop.value) * 10.0;
    let sheet = Rect::new(sheet.x, sheet.y + pop, sheet.w, sheet.h);
    hits.push(Hit {
        bounds: sheet,
        action: UiAction::Block,
    });
    scene.shadow(
        Rect::new(sheet.x, sheet.y + 10.0, sheet.w, sheet.h),
        26.0,
        34.0,
        0.60,
    );
    scene.solid(sheet, 26.0, color(0x0C0E15, 1.0));
    if state.playback.has_track {
        scene.with_opacity(0.05, |scene| {
            scene.artwork_or_image(sheet, 26.0, state.playback.image);
        });
    }
    scene.border(sheet, 26.0, 1.0, color(0xFFFFFF, 0.12));

    let compact = sheet.w < 860.0;
    let nav_w = if compact { 56.0 } else { NAV_W };
    let nav = Rect::new(sheet.x + 10.0, sheet.y + 10.0, nav_w, sheet.h - 20.0);
    let header = Rect::new(
        nav.x + nav.w + 10.0,
        nav.y,
        sheet.x + sheet.w - nav.x - nav.w - 20.0,
        50.0,
    );
    let nav_tint = if state.glass_config.side_panel.enabled {
        color(state.glass_config.side_panel.surface_tint, 0.50)
    } else {
        color(state.glass_config.surface_tint, 0.46)
    };
    let body = Rect::new(
        header.x,
        header.y + header.h + 8.0,
        header.w,
        (sheet.y + sheet.h - 12.0 - header.y - header.h - 8.0).max(40.0),
    );
    let content_w = (body.w - 32.0).min(CONTENT_W);
    let x0 = body.x + (body.w - content_w) * 0.5;
    let inner = Palette {
        clip_top: body.y,
        dock_top: height * 2.0,
        ..*pal
    };
    let under_header = Rect::new(header.x, header.y, header.w, body.y + body.h - header.y);
    let first_hit = hits.len();
    let page_start = scene.base_elements.len();
    let content_h = scene.with_clip(under_header, |scene| {
        let top = body.y + 10.0 - state.scroll_y;
        let tab = state.settings_tab;
        scene.text_styled(
            Rect::new(x0, top, content_w, 32.0),
            26.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            tab.label(),
        );
        scene.text_styled(
            Rect::new(x0, top + 34.0, content_w, 18.0),
            13.5,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            tab.detail(),
        );
        let bottom = compose_settings_page(
            scene,
            hits,
            [x0, top + 70.0, content_w],
            body.y + body.h,
            state,
            &inner,
        );
        bottom - top
    });
    clip_hits(hits, first_hit, body);

    let strength = state.glass_config.edge_blur_strength;
    let fade = state.glass_config.edge_blur_height.clamp(24.0, 140.0);
    if state.glass_config.edge_blur_top && strength > 0.01 {
        scene.edge_blur(
            Rect::new(header.x, header.y, header.w, header.h + fade),
            1.0,
            strength,
        );
    }
    if state.glass_config.edge_blur_bottom && strength > 0.01 {
        scene.edge_blur(
            Rect::new(body.x, body.y + body.h - fade, body.w, fade),
            -1.0,
            strength,
        );
    }

    for (bounds, tint, side) in [
        (nav, nav_tint, true),
        (header, color(state.glass_config.surface_tint, 0.46), false),
    ] {
        scene.glass_styled(Glass {
            bounds,
            radius: 18.0,
            tint,
            lens: 16.0,
            rim: 0.20,
            saturation: 1.50,
            aberration: 0.04,
            shadow: 0.24,
            is_side_panel: side,
        });
    }

    scene.set_layer(Layer::Overlay);
    let mut x = header.x + 18.0;
    for (label, ink) in [
        ("Settings", pal.text_secondary),
        (">", pal.text_dim),
        (state.settings_tab.label(), pal.text_primary),
    ] {
        let w = crate::text::text_width(label, 14.5, TextWeight::Bold) + 12.0;
        scene.text_styled(
            Rect::new(x, header.y + 16.0, w, 18.0),
            14.5,
            TextWeight::Bold,
            TextAlign::Left,
            ink,
            label,
        );
        x += w;
    }
    let close = Rect::new(header.x + header.w - 42.0, header.y + 8.0, 34.0, 34.0);
    segment_button(
        scene,
        hits,
        close,
        Some(Icon::Close),
        "",
        false,
        UiAction::CloseSettings,
        state,
        pal,
    );
    let reset_w = shell::segment_width("Reset Glass");
    if state.settings_tab == SettingsTab::LiquidGlass && header.w > 380.0 {
        segment_button(
            scene,
            hits,
            Rect::new(close.x - reset_w - 8.0, close.y, reset_w, 34.0),
            None,
            "Reset Glass",
            false,
            UiAction::ResetGlassConfig,
            state,
            pal,
        );
    }
    let nav_h = compose_settings_nav(scene, hits, nav, compact, state, pal);
    if let Some((lens, _)) = hover_lens(state) {
        let (area, content) = if lens.x + lens.w * 0.5 < nav.x + nav.w {
            (nav, None)
        } else {
            (body, Some(page_start))
        };
        compose_hover_glass(scene, state, area, content);
    }
    SheetScroll {
        content: (content_h + 34.0 - body.h).max(0.0),
        nav: nav_h,
        nav_rect: nav,
    }
}

fn compose_settings_nav(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    nav: Rect,
    compact: bool,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let search = Rect::new(nav.x + 10.0, nav.y + 10.0, nav.w - 20.0, 34.0);
    let focused = state.settings_search_focused;
    scene.solid(
        search,
        SEGMENT_RADIUS,
        color(0xFFFFFF, if focused { 0.16 } else { 0.09 }),
    );
    if focused {
        scene.border(search, SEGMENT_RADIUS, 1.0, color(0xFFFFFF, 0.30));
    }
    scene.icon(
        Rect::new(search.x + 10.0, search.y + 9.0, 16.0, 16.0),
        Icon::Search,
        pal.text_secondary,
    );
    hits.push(Hit {
        bounds: search,
        action: UiAction::FocusSettingsSearch,
    });
    let empty = state.settings_query.is_empty();
    if !compact {
        scene.text_styled(
            Rect::new(search.x + 34.0, search.y + 9.0, search.w - 62.0, 16.0),
            13.0,
            TextWeight::Regular,
            TextAlign::Left,
            if empty && !focused {
                pal.text_dim
            } else {
                pal.text_primary
            },
            if focused {
                format!("{}|", state.settings_query)
            } else if empty {
                String::from("Search settings")
            } else {
                state.settings_query.clone()
            },
        );
        if !empty {
            let clear = Rect::new(search.x + search.w - 30.0, search.y + 4.0, 26.0, 26.0);
            scene.icon(clear.inset(6.0), Icon::Close, pal.text_secondary);
            hits.push(Hit {
                bounds: clear,
                action: UiAction::ClearSettingsSearch,
            });
        }
    }

    let list = Rect::new(nav.x, nav.y + 52.0, nav.w, (nav.h - 60.0).max(20.0));
    let total = clipped(scene, hits, list, |scene, hits| {
        let top = list.y - state.settings_nav_scroll_y;
        let mut y = top + 2.0;
        let mut found = false;
        for (group, tabs) in SettingsTab::GROUPS {
            let shown: Vec<_> = tabs
                .iter()
                .copied()
                .filter(|tab| matches_search(*tab, &state.settings_query))
                .collect();
            if shown.is_empty() {
                continue;
            }
            found = true;
            if compact {
                y += 8.0;
            } else {
                scene.text_styled(
                    Rect::new(nav.x + 20.0, y + 7.0, nav.w - 40.0, 14.0),
                    11.5,
                    TextWeight::Bold,
                    TextAlign::Left,
                    pal.text_dim,
                    group,
                );
                y += 27.0;
            }
            for tab in shown {
                sidebar_row(
                    scene,
                    hits,
                    Rect::new(nav.x + 10.0, y, nav.w - 20.0, 34.0),
                    tab.icon(),
                    tab.label(),
                    compact,
                    state.settings_tab == tab,
                    UiAction::SelectSettingsTab(tab),
                    state,
                    pal,
                );
                y += 36.0;
            }
        }
        if !found {
            scene.text_styled(
                Rect::new(nav.x + 20.0, y + 10.0, nav.w - 40.0, 18.0),
                13.0,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_secondary,
                "No settings found",
            );
        }
        y - top
    });
    (total - list.h).max(0.0)
}

fn compose_settings_page(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [x0, y, w]: [f32; 3],
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    match state.settings_tab {
        SettingsTab::General => compose_general(scene, hits, [x0, y, w], state, pal),
        SettingsTab::Downloads => compose_downloads(scene, hits, [x0, y, w], state, pal),
        SettingsTab::Shortcuts => compose_shortcuts(scene, hits, [x0, y, w], state, pal),
        SettingsTab::Playback => compose_playback(scene, hits, [x0, y, w], state, pal),
        SettingsTab::About => compose_about(scene, hits, [x0, y, w], state, pal),
        SettingsTab::Account => {
            compose_settings_account(scene, hits, x0, y, w, state, pal);
            y + 300.0
        }
        SettingsTab::LiquidGlass => {
            compose_settings_glass(scene, hits, x0, y, w, viewport_h, state, pal)
        }
        SettingsTab::Graphics => compose_settings_graphics(scene, hits, x0, y, w, state, pal),
        SettingsTab::Debug => {
            let (button, action) = if state.debug_terminal_open {
                ("Close debug terminal", UiAction::CloseDebugTerminal)
            } else {
                ("Open debug terminal", UiAction::OpenDebugTerminal)
            };
            compose_section(
                scene,
                hits,
                [x0, y, w],
                "Diagnostics",
                &[SettingRow::button(
                    "Debug terminal",
                    "Playback, network and renderer events with live FPS.",
                    button,
                    action,
                )],
                state,
                pal,
            )
        }
        SettingsTab::Background => compose_settings_background(scene, hits, x0, y, w, state, pal),
        SettingsTab::PlayerLyrics => {
            compose_settings_player_lyrics(scene, hits, x0, y, w, state, pal)
        }
        SettingsTab::Equalizer => {
            compose_settings_equalizer(scene, hits, x0, y, w, viewport_h, state, pal)
        }
        SettingsTab::Discord => {
            compose_settings_discord(scene, hits, [x0, y], w, viewport_h, state, pal)
        }
    }
}

fn compose_general(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [x0, mut y, w]: [f32; 3],
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let hidden = format!("{} hidden", state.hidden_count);
    let mut rows = vec![SettingRow::switch(
        "Hide albums from recommendations",
        "Home and Explore show songs, mixes and artists only.",
        state.hide_recommended_albums,
        UiAction::ToggleRecommendedAlbums,
    )];
    if state.hidden_count > 0 {
        rows.push(SettingRow::button(
            "Hidden recommendations",
            &hidden,
            "Show again",
            UiAction::RestoreHidden,
        ));
    }
    y = compose_section(
        scene,
        hits,
        [x0, y, w],
        "Recommendations",
        &rows,
        state,
        pal,
    );
    compose_section(
        scene,
        hits,
        [x0, y, w],
        "Window",
        &[
            SettingRow::switch(
                "Collapse the sidebar",
                "Only icons, to leave more room for music.",
                state.sidebar_collapsed,
                UiAction::ToggleSidebar,
            ),
            SettingRow::button(
                "Full screen",
                "F11 does the same from anywhere.",
                "Toggle",
                UiAction::ToggleFullscreen,
            ),
            SettingRow::button(
                "Refresh Home",
                "Ask YouTube Music for new recommendations.",
                "Refresh",
                UiAction::RefreshHome,
            ),
        ],
        state,
        pal,
    )
}

fn compose_downloads(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [x0, mut y, w]: [f32; 3],
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let count = match state.downloaded_count {
        0 => String::from("Nothing here yet. Use the menu of a song to download it."),
        1 => String::from("1 song plays without a connection."),
        count => format!("{count} songs play without a connection."),
    };
    y = compose_section(
        scene,
        hits,
        [x0, y, w],
        "Offline songs",
        &[
            SettingRow::button(
                "Downloaded",
                &count,
                "Show",
                UiAction::OpenLibrarySection(LibraryFilter::Downloaded),
            ),
            SettingRow::button(
                "Downloads folder",
                "Where the audio files are kept.",
                "Open folder",
                UiAction::OpenDownloadsFolder,
            ),
        ],
        state,
        pal,
    );
    compose_section(
        scene,
        hits,
        [x0, y, w],
        "Your own music",
        &[
            SettingRow::button(
                "Audio files",
                "Add songs that are already on this computer.",
                "Choose files",
                UiAction::OpenLocalFiles,
            ),
            SettingRow::button(
                "Music folder",
                "Add everything inside a folder.",
                "Choose folder",
                UiAction::OpenLocalFolder,
            ),
        ],
        state,
        pal,
    )
}

fn compose_shortcuts(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [x0, mut y, w]: [f32; 3],
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    y = compose_section(
        scene,
        hits,
        [x0, y, w],
        "",
        &[SettingRow::switch(
            "Enable keyboard shortcuts",
            "Media keys keep working either way.",
            state.keyboard_shortcuts_enabled,
            UiAction::ToggleKeyboardShortcuts,
        )],
        state,
        pal,
    );
    for (title, keys) in [
        (
            "Playback",
            &[
                ("Play or pause", "Space"),
                ("Next and previous song", "Ctrl + Right / Left"),
                ("Seek 5 seconds", "Right / Left"),
                ("Volume", "Up / Down"),
                ("Mute", "M"),
                ("Shuffle", "S"),
                ("Repeat", "R"),
                ("Like", "F"),
                ("Dislike", "D"),
                ("Next sleep timer option", "T"),
            ][..],
        ),
        (
            "Views",
            &[
                ("Now Playing", "N"),
                ("Lyrics", "L"),
                ("Up next", "Q"),
                ("Comments", "C"),
                ("Equalizer", "E"),
                ("Home, Radio, Library, Explore, Search", "1 - 5"),
                ("Search", "/ or Ctrl + L"),
                ("Collapse the sidebar", "Ctrl + B"),
                ("Settings", "Ctrl + ,"),
                ("Back and forward", "Alt + Left / Right"),
                ("Full screen", "F11"),
                ("Close what is open", "Esc"),
            ][..],
        ),
        (
            "Files",
            &[
                ("Open audio files", "Ctrl + O"),
                ("Open a folder", "Ctrl + Shift + O"),
            ][..],
        ),
    ] {
        let rows: Vec<_> = keys
            .iter()
            .map(|(label, key)| SettingRow::value(label, key))
            .collect();
        y = compose_section(scene, hits, [x0, y, w], title, &rows, state, pal);
    }
    y
}

pub(super) fn choice_pills(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [x0, mut y, w]: [f32; 3],
    choices: impl IntoIterator<Item = (String, UiAction, bool)>,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let mut x = x0;
    for (label, action, active) in choices {
        let pill_w = shell::segment_width(&label).max(64.0);
        if x > x0 && x + pill_w > x0 + w {
            x = x0;
            y += 42.0;
        }
        pill_button_base(
            scene,
            hits,
            Rect::new(x, y, pill_w, 34.0),
            &label,
            action,
            active,
            &state.hover,
            pal,
        );
        x += pill_w + 8.0;
    }
    y + 56.0
}

fn compose_playback(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [x0, mut y, w]: [f32; 3],
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    compose_heading(scene, x0, y, w, "Audio streaming quality", pal);
    y = choice_pills(
        scene,
        hits,
        [x0, y + 28.0, w],
        AudioQualityPref::ALL.into_iter().map(|quality| {
            (
                format!("{} - {}", quality.label(), quality.detail()),
                UiAction::SetAudioQuality(quality),
                state.audio_quality == quality,
            )
        }),
        state,
        pal,
    );
    let crossfade = if state.eq.crossfade_ms == 0 {
        String::from("Off")
    } else {
        format!("{} s", state.eq.crossfade_ms / 1000)
    };
    let repeat = ["Off", "All", "One"][usize::from(state.playback.repeat_mode.min(2))];
    y = compose_section(
        scene,
        hits,
        [x0, y, w],
        "Between songs",
        &[
            SettingRow::switch(
                "Autoplay similar songs",
                "Keeps the music going when the queue ends.",
                state.autoplay,
                UiAction::ToggleAutoplay,
            ),
            SettingRow {
                label: "Crossfade",
                detail: "The end of a song blends into the next one.",
                control: Control::Button {
                    label: &crossfade,
                    action: UiAction::ToggleCrossfade,
                    active: state.eq.crossfade_ms > 0,
                },
            },
            SettingRow::switch(
                "Shuffle",
                "Plays the queue in a random order.",
                state.shuffle,
                UiAction::ToggleShuffle,
            ),
            SettingRow {
                label: "Repeat",
                detail: "The whole queue or only this song.",
                control: Control::Button {
                    label: repeat,
                    action: UiAction::ToggleRepeat,
                    active: state.playback.repeat_mode > 0,
                },
            },
        ],
        state,
        pal,
    );
    let title = match &state.sleep_label {
        Some(left) => format!("Sleep timer: {left}"),
        None => String::from("Sleep timer"),
    };
    compose_heading(scene, x0, y, w, &title, pal);
    choice_pills(
        scene,
        hits,
        [x0, y + 28.0, w],
        SleepChoice::ALL.into_iter().map(|choice| {
            (
                choice.label(),
                UiAction::SetSleep(choice),
                state.sleep == choice,
            )
        }),
        state,
        pal,
    )
}

fn compose_about(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    [x0, mut y, w]: [f32; 3],
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let card = Rect::new(x0, y, w, 104.0);
    scene.solid(card, 14.0, pal.surface);
    scene.logo(Rect::new(card.x + 20.0, card.y + 20.0, 64.0, 64.0));
    scene.text_styled(
        Rect::new(card.x + 104.0, card.y + 26.0, card.w - 120.0, 28.0),
        22.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        crate::APP_NAME,
    );
    scene.text_styled(
        Rect::new(card.x + 104.0, card.y + 56.0, card.w - 120.0, 18.0),
        13.5,
        TextWeight::Regular,
        TextAlign::Left,
        pal.text_secondary,
        format!("Version {}", crate::APP_VERSION),
    );
    y += 126.0;
    compose_section(
        scene,
        hits,
        [x0, y, w],
        "Project",
        &[
            SettingRow::button(
                "Source code",
                "Report a problem or see how it is made.",
                "Open GitHub",
                UiAction::OpenProjectPage,
            ),
            SettingRow::value("License", "GPL-3.0-only"),
        ],
        state,
        pal,
    )
}
