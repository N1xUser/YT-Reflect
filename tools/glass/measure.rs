use std::{
    cell::{Cell, RefCell},
    hash::{Hash, Hasher},
    sync::OnceLock,
};
static QUERY: OnceLock<wgpu::QuerySet> = OnceLock::new();
static READ: OnceLock<Buffer> = OnceLock::new();
static RESOLVE: OnceLock<Buffer> = OnceLock::new();
static OUTPUT: OnceLock<Texture> = OnceLock::new();
thread_local! {
static DRAWS:Cell<u32>=const{Cell::new(0)};
static PASSES:RefCell<Vec<String>>=RefCell::default();
static NAMES:RefCell<HashMap<u64,String>>=RefCell::default();
}
fn key(t: &Texture) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    t.hash(&mut h);
    h.finish()
}
fn register(t: &Texture, label: &str) {
    NAMES.with_borrow_mut(|map| map.insert(key(t), label.to_string()));
}
fn timestamp(target: &TextureView) -> Option<wgpu::RenderPassTimestampWrites<'static>> {
    let label = NAMES.with_borrow(|map| map[&key(target.texture())].clone());
    let i = PASSES.with_borrow_mut(|p| {
        p.push(label);
        2 * p.len() as u32 - 2
    });
    QUERY.get().map(|q| wgpu::RenderPassTimestampWrites {
        query_set: q,
        beginning_of_pass_write_index: Some(i),
        end_of_pass_write_index: Some(i + 1),
    })
}
fn readback(device: &Device, b: &Buffer) -> Vec<u8> {
    b.slice(..)
        .map_async(wgpu::MapMode::Read, |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = b.slice(..).get_mapped_range().to_vec();
    b.unmap();
    data
}
fn capture(r: &Renderer, path: &str) {
    let t = OUTPUT.get().unwrap();
    let b = buffer(
        &r.device,
        "png",
        (t.width() * t.height() * 4) as u64,
        BufferUsages::MAP_READ,
    );
    let mut enc = r.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &b,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(t.width() * 4),
                rows_per_image: None,
            },
        },
        t.size(),
    );
    r.queue.submit([enc.finish()]);
    let mut bytes = readback(&r.device, &b);
    if matches!(
        t.format(),
        TextureFormat::Bgra8UnormSrgb | TextureFormat::Bgra8Unorm
    ) {
        for px in bytes.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
    }
    std::fs::write(format!("{path}.raw"), bytes).unwrap();
}
fn memory(r: &Renderer, name: &str) -> u64 {
    let mut textures = vec![
        &r.glyphs,
        &r.artwork,
        &r.wallpaper,
        &r.thumbs.texture,
        &r.logo,
        &r.empty,
        r.targets.scene.texture(),
    ];
    if let Some(scaled) = &r.targets.scaled {
        textures.push(scaled.color.texture());
    }
    textures.extend(r.targets.blur[..3].iter().map(TextureView::texture));
    if let Some(frame) = &r.targets.composition {
        textures.push(frame.view.texture());
    }
    if let Some(f) = &r.wallpaper_filter {
        textures.extend(f.views.iter().map(TextureView::texture));
    }
    textures
        .iter()
        .map(|t| {
            let bytes = t.width() as u64
                * t.height() as u64
                * t.depth_or_array_layers() as u64
                * if t.format() == TextureFormat::R8Unorm {
                    1
                } else {
                    4
                };
            eprintln!(
                "texture,{name},{},{},{},{},{bytes}",
                NAMES.with_borrow(|m| m[&key(t)].clone()),
                t.width(),
                t.height(),
                t.depth_or_array_layers()
            );
            bytes
        })
        .sum()
}
fn art(n: u32, size: u32) -> ArtworkPixels {
    ArtworkPixels {
        rgba: image::RgbaImage::from_fn(size, size, |x, y| {
            image::Rgba([
                ((x + n * 9) ^ y) as u8,
                (y + n * 41) as u8,
                ((x + y) / 3 + n * 17) as u8,
                255,
            ])
        }),
    }
}
#[allow(deprecated)]
pub fn measure() {
    use crate::{PlayerLayout, SettingsTab, ui::*};
    let out = std::env::args().nth(1).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    let event_loop = winit::event_loop::EventLoop::new().unwrap();
    let w = Arc::new(
        event_loop
            .create_window(
                Window::default_attributes()
                    .with_visible(false)
                    .with_inner_size(winit::dpi::PhysicalSize::new(1280, 820)),
            )
            .unwrap(),
    );
    let mut target = GraphicsInstance::default().capture(&w).unwrap();
    target.size = winit::dpi::PhysicalSize::new(1280, 820);
    let mut r = Renderer::new(w, target).unwrap();
    let device = &r.device;
    if device.features().contains(wgpu::Features::TIMESTAMP_QUERY)
        && (!r.config.usage.contains(TextureUsages::COPY_DST)
            || device
                .features()
                .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS))
    {
        QUERY
            .set(device.create_query_set(&wgpu::QuerySetDescriptor {
                label: None,
                ty: wgpu::QueryType::Timestamp,
                count: 64,
            }))
            .unwrap();
        READ.set(buffer(device, "read", 512, BufferUsages::MAP_READ))
            .unwrap();
        RESOLVE
            .set(buffer(
                device,
                "resolve",
                512,
                BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
            ))
            .unwrap();
    }
    OUTPUT
        .set(texture(
            device,
            "Final",
            1280,
            820,
            r.config.format,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
        ))
        .unwrap();
    eprintln!(
        "scale={} period={}",
        r.scale_factor(),
        r.queue.get_timestamp_period()
    );
    let mut tracks = vec![];
    let mut cards = vec![];
    for i in 1..=40 {
        let id = TextureId(i);
        r.upload_image(id, &art(i as u32, 254));
        let title = format!("Costa del sur {i}");
        tracks.push(UiTrack {
            id: i.to_string(),
            title: title.clone(),
            artist: "Luz".into(),
            image: Some(id),
            duration_text: "03:20".into(),
            ..Default::default()
        });
        cards.push(UiCard {
            id: i.to_string(),
            title,
            subtitle: "Luz".into(),
            image: Some(id),
            ..Default::default()
        });
    }
    r.artwork(Some(&art(3, 768)));
    r.artwork_fade_start = None;
    let shelves: Vec<_> = cards
        .chunks(8)
        .enumerate()
        .map(|(i, c)| UiShelf {
            title: format!("Selección {i}"),
            cards: c.to_vec(),
            ..Default::default()
        })
        .collect();
    let artist = UiArtistDetail {
        name: "Luz".into(),
        top_songs: tracks.clone(),
        hero_image: Some(TextureId(2)),
        sections: shelves.clone(),
        ..Default::default()
    };
    let collection = UiCollectionDetail {
        title: "Mar".into(),
        image: Some(TextureId(4)),
        tracks: tracks.clone(),
        ..Default::default()
    };
    let browse = UiBrowsePage {
        title: "Costa".into(),
        shelves: shelves.clone(),
        tracks: tracks.clone(),
        ..Default::default()
    };
    let lyrics: Vec<_> = (0..30)
        .map(|i| UiLyricLine {
            text: format!("Línea {i} de prueba para el desenfoque"),
            at_ms: Some(i * 4000),
            ..Default::default()
        })
        .collect();
    let levels: Vec<_> = (0..48).map(|i| i as f32 / 48.).collect();
    let pages = [UiSearchPage {
        tracks: tracks.clone(),
        cards: cards.clone(),
    }];
    let base = UiViewState {
        home_shelves: &shelves,
        speed_dial: &tracks[..6],
        radio_cards: &cards,
        explore_shelves: &shelves,
        library_tracks: tracks.clone(),
        library_artists: &cards,
        library_albums: &cards,
        search_query: "Costa".into(),
        search_pages: &pages,
        artist: Some(&artist),
        collection: Some(&collection),
        browse: Some(&browse),
        liked_tracks: &tracks,
        recently_played_tracks: &tracks,
        queue: tracks.clone(),
        lyrics: &lyrics,
        dock_opacity: 1.,
        levels: &levels,
        next_track: Some(tracks[1].clone()),
        playback: UiPlayback {
            id: "1".into(),
            has_track: true,
            playing: true,
            title: tracks[0].title.clone(),
            artist: "Luz".into(),
            duration_ns: 200_000_000_000,
            image: Some(TextureId(1)),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut cases = vec![];
    for tab in NavTab::ALL {
        cases.push((
            format!("{tab:?}"),
            UiViewState {
                route: Route::Tab(tab),
                active_tab: tab,
                ..base.clone()
            },
        ));
    }
    for route in [Route::Artist, Route::Album, Route::Playlist, Route::Browse] {
        cases.push((
            format!("{route:?}"),
            UiViewState {
                route,
                ..base.clone()
            },
        ));
    }
    use LibraryFilter::*;
    for f in [
        All,
        RecentlyPlayed,
        Artists,
        Albums,
        LikedSongs,
        Downloaded,
        Stats,
        Playlists,
    ] {
        cases.push((
            format!("Library-{f:?}"),
            UiViewState {
                route: Route::LibrarySection(f),
                library_filter: f,
                ..base.clone()
            },
        ));
    }
    for tab in SettingsTab::ALL {
        cases.push((
            format!("Settings-{tab:?}"),
            UiViewState {
                route: Route::Settings,
                settings_tab: tab,
                ..base.clone()
            },
        ));
    }
    for layout in PlayerLayout::ALL {
        for mode in [
            NowPlayingMode::Song,
            NowPlayingMode::Lyrics,
            NowPlayingMode::Video,
        ] {
            let mut s = base.clone();
            s.route = Route::NowPlaying;
            s.playback.mode = mode;
            s.player_config.set_layout(layout);
            s.player_config.video_enabled = true;
            cases.push((format!("{mode:?}-{layout:?}"), s));
        }
    }
    for (scale, aa) in [
        (100, crate::GlassAntialiasing::X16),
        (50, crate::GlassAntialiasing::Off),
        (75, crate::GlassAntialiasing::X4),
    ] {
        let mut s = base.clone();
        s.glass_config.render_scale_percent = scale;
        s.glass_config.antialiasing = aa;
        s.has_custom_background = true;
        s.background_config.mode = crate::AppBackgroundMode::CustomImage;
        s.background_config.blur = 0.4;
        cases.push((format!("Wallpaper-{scale}"), s));
    }
    let comment = |id: &str, depth, text: &str| UiComment {
        id: id.into(),
        author: format!("@listener{id}"),
        published: "2 years ago".into(),
        text: text.into(),
        likes: "1.2K".into(),
        depth,
        ..Default::default()
    };
    let comments = UiComments {
        status: PanelStatus::Ready,
        count: "2,464 Comments".into(),
        can_sort: true,
        items: vec![
            UiComment {
                replies: "12".into(),
                replies_state: RepliesState::Open,
                hearted: true,
                ..comment("1", 0, "The bridge still gives me chills every single time I hear it.")
            },
            UiComment {
                by_creator: true,
                liked: true,
                ..comment("2", 1, "Thank you for listening all these years.")
            },
            UiComment {
                more_replies_of: Some("1".into()),
                ..comment("3", 1, "Same here!")
            },
            UiComment {
                replies: "3".into(),
                replies_state: RepliesState::Closed,
                ..comment("4", 0, &"A long comment that needs quite a few lines to be read in full. ".repeat(9))
            },
            comment("5", 0, "Who is here tonight?"),
        ],
        has_more: true,
        ..Default::default()
    };
    let related = UiRelated {
        status: PanelStatus::Ready,
        tracks: tracks[..5].to_vec(),
        cards: cards[..6].to_vec(),
    };
    let playlists: Vec<_> = tracks[..14]
        .iter()
        .map(|t| UiPlaylistRef {
            id: t.id.clone(),
            title: t.title.clone(),
            image: t.image,
            ..Default::default()
        })
        .collect();
    let mut full = base.clone();
    full.comments = Some(&comments);
    full.related = Some(&related);
    full.playlists = &playlists;
    full.queue_index = Some(0);
    full.has_custom_background = false;
    for tab in [
        DrawerTab::Queue,
        DrawerTab::Lyrics,
        DrawerTab::Comments,
        DrawerTab::Related,
        DrawerTab::Equalizer,
    ] {
        for (place, route, mode) in [
            ("Home", Route::Tab(NavTab::Home), NowPlayingMode::Song),
            ("Playing", Route::NowPlaying, NowPlayingMode::Song),
            ("Cinema", Route::NowPlaying, NowPlayingMode::Lyrics),
        ] {
            let mut s = full.clone();
            s.route = route;
            s.playback.mode = mode;
            s.drawer = tab;
            s.drawer_visible = tab;
            s.anim.drawer_open.snap(1.0);
            s.account.signed_in = place == "Playing";
            s.eq.preset_labels = vec!["Flat".into(), "Bass".into(), "Vocal".into()];
            cases.push((format!("Panel-{place}-{tab:?}"), s));
        }
    }
    for page in [MenuPage::Main, MenuPage::Sleep, MenuPage::Lyrics] {
        let mut s = full.clone();
        s.context_menu = Some(UiContextMenu {
            track_id: "1".into(),
            x: 320.0,
            y: 700.0,
            playing: true,
            page,
            artist_id: Some("a".into()),
            album_id: Some("b".into()),
            ..Default::default()
        });
        s.lyrics_source = "LRCLIB".into();
        s.sleep = SleepChoice::Minutes(30);
        s.sleep_label = Some("29m".into());
        cases.push((format!("Menu-{page:?}"), s));
    }
    for (name, tab, scroll) in [
        ("Glass", SettingsTab::LiquidGlass, 260.0),
        ("Toggles", SettingsTab::LiquidGlass, 1100.0),
        ("Player", SettingsTab::PlayerLyrics, 420.0),
    ] {
        let mut s = full.clone();
        s.route = Route::Settings;
        s.settings_tab = tab;
        s.scroll_y = scroll;
        cases.push((format!("Settings-scrolled-{name}"), s));
    }
    let songs = Route::LibrarySection(LikedSongs);
    for (name, route, layout) in [
        ("Home", Route::Tab(NavTab::Home), PlayerLayout::Squared),
        ("Songs", songs, PlayerLayout::Squared),
        ("Hover", Route::Tab(NavTab::Home), PlayerLayout::Squared),
        ("Lyrics", Route::NowPlaying, PlayerLayout::Squared),
        ("Vinyl", Route::NowPlaying, PlayerLayout::Vinyl),
        ("Pulse", Route::NowPlaying, PlayerLayout::ReflectPulse),
        ("Glass", Route::NowPlaying, PlayerLayout::ReflectGlass),
        ("Video", Route::Tab(NavTab::Home), PlayerLayout::Squared),
    ] {
        let mut s = base.clone();
        s.route = route;
        s.player_config.set_layout(layout);
        if route == songs {
            s.library_filter = LikedSongs;
        }
        if name == "Lyrics" {
            s.playback.mode = NowPlayingMode::Lyrics;
        }
        if name == "Video" {
            s.has_custom_background = true;
            s.background_config.mode = crate::AppBackgroundMode::CustomImage;
        }
        cases.push((format!("Motion-{name}"), s));
    }
    let mut scene = Scene::default();
    let mut hits = vec![];
    let scale = r.scale_factor();
    let walls = [art(2, 512), art(7, 512)];
    let video = [art(2, 1024), art(7, 1024)];
    let beats: Vec<Vec<f32>> = (0..45)
        .map(|i| {
            (0..48)
                .map(|n| 0.5 + 0.5 * (i as f32 * 0.21 + n as f32 * 0.4).sin())
                .collect()
        })
        .collect();
    let only = std::env::var("GLASS_ONLY").unwrap_or_default();
    println!("scene,frame,draws,bytes,us,cpu,passes");
    for (name, mut s) in cases {
        if !name.starts_with(&only) {
            continue;
        }
        let motion = name.starts_with("Motion");
        let timed = motion
            || matches!(
                name.as_str(),
                "Home"
                    | "Settings-LiquidGlass"
                    | "Song-Squared"
                    | "Lyrics-Squared"
                    | "Wallpaper-75"
            );
        let quick = std::env::var_os("GLASS_QUICK").is_some();
        if quick && !timed {
            continue;
        }
        let count = if quick {
            3
        } else if timed {
            45
        } else {
            2
        };
        for i in 0..count {
            if name == "Motion-Video" {
                if i % 2 == 0 {
                    r.set_background_image(Some(&video[i / 2 % 2]));
                }
            } else if s.has_custom_background {
                r.set_background_image(Some(&walls[i % 2]));
            } else if motion && i == 0 {
                r.set_background_image(None);
            }
            s.playback.position_ns = 13_000_000_000 + i as u64 * 16_666_667;
            s.anim.wave_phase = i as f32 * 0.075;
            s.anim.vinyl_angle = i as f32 * 0.7 / 60.;
            match name.as_str() {
                "Motion-Home" | "Motion-Songs" => s.scroll_y = i as f32 * 7.0,
                "Motion-Hover" => {
                    s.anim.hover_x.value = 240.0 + i as f32 * 9.0;
                    s.anim.hover_y.value = 240.0 + i as f32 * 3.0;
                    s.anim.hover_w.value = 170.0;
                    s.anim.hover_h.value = 210.0;
                    s.anim.hover_alpha.value = (i as f32 * 0.1).min(1.0);
                }
                "Motion-Lyrics" => {
                    s.playback.position_ns = 13_000_000_000 + i as u64 * 100_000_000;
                    s.anim.lyrics_scroll.value = i as f32 * 4.0;
                }
                "Motion-Pulse" | "Motion-Glass" => s.levels = &beats[i],
                _ => {}
            }
            crate::ui::compose_ui(&mut scene, &mut hits, 1280. / scale, 820. / scale, &s);
            let start = std::time::Instant::now();
            assert!(matches!(r.draw(&scene), DrawResult::Presented));
            let cpu = start.elapsed().as_secs_f64() * 1e6;
            let (us, passes) = if let Some(read) = READ.get() {
                let data = readback(&r.device, read);
                let ticks: Vec<_> = data
                    .chunks_exact(8)
                    .map(|v| u64::from_ne_bytes(v.try_into().unwrap()))
                    .collect();
                let period = r.queue.get_timestamp_period() as f64 / 1000.;
                PASSES.with_borrow(|p| {
                    let details = p
                        .iter()
                        .enumerate()
                        .map(|(n, l)| {
                            format!(
                                "{}={:.3}",
                                l,
                                (ticks[2 * n + 1] - ticks[2 * n]) as f64 * period
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("|");
                    ((ticks[2 * p.len() - 1] - ticks[0]) as f64 * period, details)
                })
            } else {
                r.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                (start.elapsed().as_secs_f64() * 1e6, "cpu".into())
            };
            if i == 0 || i == count - 1 || motion && matches!(i, 7 | 22 | 23 | 31) {
                capture(&r, &format!("{out}/{name}-{i}.png"));
            }
            let bytes = if i == 0 || i == count - 1 {
                memory(&r, &name)
            } else {
                0
            };
            println!(
                "{name},{i},{},{bytes},{us:.3},{cpu:.3},{passes}",
                DRAWS.get()
            );
        }
    }
    if let Some(report) = r.device.generate_allocator_report() {
        eprintln!(
            "allocated={} reserved={}",
            report.total_allocated_bytes, report.total_reserved_bytes
        );
    }
}
