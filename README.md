<div align="center">
  <img src="crates/yt-reflect-ui/assets/yt-reflect.webp" alt="Youtube Reflect Logo" width="88" height="88" />
  <h1>Youtube Reflect</h1>
  <p><strong>Version 2.0.1</strong> — A fast, native desktop YouTube Music player with a Liquid Glass interface, synced lyrics, Dolby Atmos spatial audio (JOCForge), audio normalization, Discord Rich Presence, and built-in 10-band equalizer.</p>
  <p>Built from the ground up in Rust for Windows and Linux — no Electron, no browser overhead.</p>
</div>

<p align="center">
  <img src="docs/screenshots/demo.gif" alt="Youtube Reflect Demo" width="100%" />
</p>

## About the Project

**Youtube Reflect** is a desktop music player designed for people who love YouTube Music but want the speed, fluidity, and polish of a native application.

Instead of wrapping a web page in a heavy browser, Youtube Reflect renders its entire interface directly on your GPU with translucent **Liquid Glass** surfaces, spring-based animations, and responsive layouts that adapt smoothly from compact windows to widescreen monitors. You can stream directly from YouTube Music, sign in with your Google account to sync your playlists and liked songs, or play local audio files from your computer — all in one unified player.

### What You Can Do

- **Smooth Launch Experience**: Opens with a clean centered logo splash screen that fades smoothly into your music feed.
- **Full YouTube Music Browsing**: Explore Home recommendations, mood filters (`Relax`, `Energize`, `Focus`, `Workout`, and more), Radio mixes, Moods & Genres, and rich live Search that combines songs, videos, artists, albums, and playlists in parallel.
- **Immersive Now Playing**: Switch between nine player layouts from the button in the top right corner: `Reflect Classic`, `Reflect Modern`, `Reflect Glass` and `Reflect Pulse` (both move with the music), `Apple Music` (live lyrics beside the song), `Large Artwork`, `Full Bleed`, `Vinyl Disc`, and `Compact`.
- **Steady Streaming**: Songs are buffered whole and the next one is prepared ahead of time. When a stream expires, its address is renewed in the same format and at the same byte, without changing quality or volume.
- **Downloads**: Download songs, albums, and playlists from their menu or page. They appear in **Downloaded** and play from the disk.
- **Your Queue, Your Rules**: Shuffle, repeat, autoplay of similar songs, a sleep timer, and a queue that is restored the next time you open the app.
- **Comments and Related Music**: Read, sort, like, answer and write YouTube comments beside the song, and open the songs, artists, albums and playlists related to it. Writing and liking need a Google sign-in.
- **Sleep Timer and Lyrics Timing**: Stop the music after 5 to 90 minutes or at the end of the song, and move lyrics earlier or later when they are out of step.
- **Recommendations You Control**: Like or dislike songs, remove songs from your own playlists, choose **Do not recommend this** on any card, or hide all recommended albums in **Settings > General**.
- **Customizable Liquid Glass Look**: Fine-tune blur radius, refraction, vibrancy, tint opacity, rim thickness, frost grain, and background modes in real time with a live preview.
- **Built-In Sound Shaping**: Adjust a 10-band equalizer with instant presets (`Flat`, `Bass`, `Vocal`, `Treble`), enable real-time **Audio Normalization (-14 LUFS)** with BS.1770 K-weighted loudness metering and soft true-peak limiting, or switch to the **Dolby Atmos Spatial Audio** engine powered by **JOCForge** (`jocforge-domain`) with 7 authentic Dolby Atmos profiles (`Dynamic`, `Music (Balanced)`, `Music (Warm)`, `Music (Detailed)`, `Movie`, `Game`, `Voice`) that automatically take over from the manual 10-band EQ when active. Includes a **perceptual logarithmic volume curve** (-40 dB taper), dedicated audio output device selection, gapless playback or crossfade, and streaming quality controls.
- **Discord Integration**: Toggle native **Discord Rich Presence** (`Listening` status with track title, artist, album artwork, live timestamps, and YouTube Music link) directly from **Settings > Discord**, and enable **Disable music during Discord streams** to automatically mute music when a Discord screen share or Go Live stream is detected (plus output device routing for private listening while streaming).
- **Local Music Support**: Drag and drop local audio files or scan folders directly into your playback queue (FLAC, MP3, AAC, Opus, WAV, ALAC, Vorbis).
- **Native OS Integration**: Works with system media keys, desktop media overlays on Windows and Linux, and background system tray playback controls on Windows (right-click the tray icon to `Play`/`Pause`, `Next Track`, `Previous Track`, `Open Youtube Reflect`, or `Exit`, with dynamic track tooltip updates).

---

## Custom backgrounds

Open **Settings > Background** and choose an image or video. The app saves a local copy beside your settings and keeps your opacity, dimming, blur, vibrance, and vignette preferences. Choose **Loop**, **Reverse**, or **Ping-pong** for silent video playback.

Live radio and video import require FFmpeg on your PATH or `ffmpeg.exe` beside the Windows executable. Videos larger than 1366 × 768 prompt to compress to 1366 × 768 at 60 FPS or keep the original resolution and frame rate. A local copy of the source video is stored so you can switch between **Original**, **1366 × 768 / 60 FPS**, and **960 × 540 / 30 FPS** at any time while preserving aspect ratio and avoiding upscaling. Clearing or replacing a background removes its managed copies.

## Graphics

Choose **Settings > Graphics** to adjust anti-aliasing for Liquid Glass. The default is 4x. Select 8x or 16x for smoother refraction around curved edges, or Off for lower GPU usage. The wallpaper uses a two-pass Gaussian blur.

**Maximum frame rate** limits the interface to between 30 and 300 FPS. **Monitor** follows the refresh rate of your screen. Rates above it need a graphics driver that can present without waiting for the screen.

Launching the app again on Windows restores the running window from the system tray.

## Interface Showcase

### Launch Animation

Youtube Reflect welcomes you with a minimal centered logo screen that gently scales and fades out into the main interface.

<p align="center">
  <img src="docs/screenshots/01_splash.png" alt="Startup Logo Splash Animation" width="90%" />
</p>

### Home, Radio & Explore

Browse personalized shelves, quick mood chips, curated radio stations, and colorful Moods & Genres cards with artwork previews.

<p align="center">
  <img src="docs/screenshots/02_home.png" alt="Youtube Reflect Home" width="90%" />
</p>

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/03_radio.png" alt="Radio View" width="100%" />
      <p align="center"><strong>Radio</strong></p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/04_explore.png" alt="Explore Moods and Genres" width="100%" />
      <p align="center"><strong>Explore Moods &amp; Genres</strong></p>
    </td>
  </tr>
</table>

### Your Library & Live Search

Keep your Liked Songs, Downloaded tracks, playlists, and local folders organized in one place, or jump straight into Search to filter by songs, videos, albums, artists, and playlists.

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/05_library.png" alt="Your Library" width="100%" />
      <p align="center"><strong>Your Library</strong></p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/06_search.png" alt="Live Search" width="100%" />
      <p align="center"><strong>Live Search</strong></p>
    </td>
  </tr>
</table>

### Now Playing & Synced Lyrics

Expand the floating bottom dock into a full-screen Now Playing view with blurred album art, live audio format badges, and an integrated Lyrics, Queue, and EQ drawer — or switch into full-screen Cinema Lyrics mode.

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/07_now_playing.png" alt="Now Playing View" width="100%" />
      <p align="center"><strong>Now Playing</strong></p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/08_now_playing_lyrics.png" alt="Now Playing with Synced Lyrics" width="100%" />
      <p align="center"><strong>Synced Lyrics Drawer</strong></p>
    </td>
  </tr>
</table>

### Nine Player Layouts

Change the look of Now Playing at any time from the button in its top right corner, or in **Settings > Player & Lyrics**. Your choice is remembered.

<p align="center">
  <img src="docs/screenshots/12_player_layouts.png" alt="Now Playing Layout Menu" width="90%" />
</p>

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/screenshots/13_layout_classic.png" alt="Reflect Classic Player Layout" width="100%" />
      <p align="center"><strong>Reflect Classic</strong><br />The default. Artwork above the controls, over a blurred copy of the cover.</p>
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/14_layout_modern.png" alt="Reflect Modern Player Layout" width="100%" />
      <p align="center"><strong>Reflect Modern</strong><br />The artwork fills one side and melts into the page, with the controls beside it.</p>
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/15_layout_glass.png" alt="Reflect Glass Player Layout" width="100%" />
      <p align="center"><strong>Reflect Glass</strong><br />One big pane of Liquid Glass, with a spectrum above the title and a glow behind it that follow the song.</p>
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/screenshots/16_layout_pulse.png" alt="Reflect Pulse Player Layout" width="100%" />
      <p align="center"><strong>Reflect Pulse</strong><br />Round artwork that beats with the bass, inside a ring of frequency bars.</p>
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/17_layout_apple_music.png" alt="Apple Music Player Layout" width="100%" />
      <p align="center"><strong>Apple Music</strong><br />Artwork and controls on the left, live lyrics scrolling on the right.</p>
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/18_layout_large_artwork.png" alt="Large Artwork Player Layout" width="100%" />
      <p align="center"><strong>Large Artwork</strong><br />The classic arrangement with a bigger cover.</p>
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/screenshots/19_layout_full_bleed.png" alt="Full Bleed Player Layout" width="100%" />
      <p align="center"><strong>Full Bleed</strong><br />The artwork fills the whole window behind the controls.</p>
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/20_layout_vinyl.png" alt="Vinyl Disc Player Layout" width="100%" />
      <p align="center"><strong>Vinyl Disc</strong><br />The cover becomes a spinning record.</p>
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/21_layout_compact.png" alt="Compact Player Layout" width="100%" />
      <p align="center"><strong>Compact</strong><br />Everything gathered in a small glass card.</p>
    </td>
  </tr>
</table>

`Reflect Modern`, `Reflect Glass`, and `Apple Music` place their content side by side in wide windows and switch to a single column in narrow ones. `Apple Music` shows the lyrics panel when the song has lyrics.

**Settings > Player & Lyrics** also has three seek bar styles (`Default`, `Wavy`, and `Slim`) and switches for `Liquid Glass player controls`, `Artwork drop shadow`, `Show Up Next preview`, and `Show volume bar`.

### Settings: Liquid Glass, Player & 10-Band Equalizer

Personalize every visual and audio detail from the Settings panel, complete with a live Liquid Glass preview bar, Now Playing layout switcher, and real-time 10-band frequency controls.

<p align="center">
  <img src="docs/screenshots/09_settings_glass.png" alt="Liquid Glass Settings" width="90%" />
</p>

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/10_settings_player.png" alt="Player and Lyrics Settings" width="100%" />
      <p align="center"><strong>Player & Lyrics</strong></p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/11_settings_equalizer.png" alt="10-Band Equalizer Settings" width="100%" />
      <p align="center"><strong>10-Band Equalizer</strong></p>
    </td>
  </tr>
</table>

---

## Controls and Shortcuts

| Shortcut | Action |
| --- | --- |
| `1` - `5` | Switch main tabs (Home, Radio, Library, Explore, Search) |
| `Ctrl+B` | Collapse or expand the left Liquid Glass sidebar |
| `Ctrl+,` | Open Settings |
| `Alt+Left` / `Alt+Right` | Navigate backward or forward in history |
| `Ctrl+L` or `/` | Focus live Search input (`Enter` submits, `Escape` exits) |
| `Space` | Play or pause |
| `Left` / `Right` | Seek backward or forward 5 seconds |
| `Ctrl+Left` / `Ctrl+Right` | Previous or next track |
| `Up` / `Down` | Volume up or down 5% |
| `M` | Mute or unmute |
| `S` | Toggle shuffle |
| `R` | Change the repeat mode |
| `F` / `D` | Like or dislike the current song |
| `N` | Toggle full-screen Now Playing view |
| `Q` / `L` / `C` / `E` | Toggle the Queue, Synced Lyrics, Comments, or Equalizer panel |
| `T` | Next sleep timer choice |
| `F11` | Full screen |
| `Ctrl+O` / `Ctrl+Shift+O` | Open local audio files or scan a local folder (drag-and-drop also supported) |
| `Right-click` | Open floating context menu on any track row or card |
| `Escape` | Close active drawer, exit Now Playing, or navigate back |

---

## Build and Run

Requires **Rust 1.98.1** or newer (Edition 2024).

- **Windows**: MSVC build tools.
- **Linux**: Native linker, `pkg-config`, ALSA development headers (`libasound2-dev`), and Wayland or X11.

```sh
cargo run --release
```

Run tests and linter across the workspace:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

---

## Technical Details and Architecture

### Workspace Structure

The Cargo workspace is organized into four crates with clear ownership boundaries:

- **`crates/yt-reflect-domain`**: Pure domain models and thread-safe YouTube Music InnerTube client (`InnertubeClient`), Google Account authentication (`AuthSession`, `AccountInfo`, RFC 3174 SHA-1 `SAPISIDHASH` headers, `X-Goog-PageId` / `onBehalfOfUser`), complete catalog parsers (Home + mood chips + continuations, Quick Picks, Radio, Explore, Moods and Genres, Charts, Search + continuations, Artist, Album, Playlist, Library, Listening History, Related, Next/Automix), authenticated write actions (`like_video`, `like_playlist`, `subscribe_channel`, `create_playlist`, `add_to_playlist`, `remove_from_playlist`, `delete_playlist`, `register_playback_history`), direct YouTube `/player` audio stream resolution (`VISIONOS`, `IOS_PRODUCER`, plus `WEB_REMIX`, `IOS`, `ANDROID_VR`, `TVHTML5`, `ANDROID` fallback) with quality selection and two-point range probing, LRCLIB and YouTube Music lyrics resolution, 10-band equalizer presets, and queue repeat logic.
- **`crates/yt-reflect-audio`**: Real-time cross-platform audio engine (WASAPI on Windows, ALSA/PulseAudio/PipeWire on Linux via `cpal`), 128 KiB HTTP Range chunked streaming (`&range=start-end` with `clen` length fallback) that reads up to 192 chunks ahead and caches up to 256 (`StreamSource`, `HttpMediaSource`), pure-Rust Opus decoding (`OpusTrackDecoder`) plus Symphonia decoding (AAC, MP4, WebM, FLAC, ALAC, MP3, Vorbis, WAV), dual-deck gapless/crossfade transitions, 10-band biquad equalizer, and live telemetry (`Snapshot::format_badge`).
- **`crates/yt-reflect-ui`**: Hardware-accelerated `wgpu` optical Liquid Glass renderer (`scene.wgsl`, `glass.wgsl`), CPU first-frame bootstrap rasterizer (`bootstrap.rs` with full `TextAlign` support), spring animation system (`spring.rs`), and desktop UI composer (`yt_reflect_ui::ui::compose_ui`).
- **`apps/yt-reflect-desktop`**: Native `winit` desktop shell integrating `yt-reflect-domain`, `yt-reflect-audio`, `yt-reflect-ui`, and OS media controls (`souvlaki` SMTC on Windows, MPRIS on Linux):
  - `src/main.rs`: Event loop, window lifecycle, startup splash trigger, back/forward navigation history, context menus, Add-to-Playlist modal, 1:1 slider drag tracking, smooth spring scrolling, infinite-scroll continuation loading, 403/login-required stream auto-retry, on-demand thumbnail recovery, custom background image loader, and CLI smoke tests.
  - `src/auth_store.rs`: Secure local persistence for `AuthSession` in `auth.json` (mode `0600` on Unix; never printed or logged).
  - `src/google_auth.rs`: Embedded Google Sign-In WebView2 popup on Windows (`wry`) with automatic `SAPISID` / `ytcfg` capture and browser fallback on Linux.
  - `src/clipboard.rs`: Cross-platform clipboard reader (`Get-Clipboard` on Windows, `wl-paste` / `xclip` / `xsel` on Linux) for manual cookie import.
  - `src/backend.rs`: Non-blocking worker thread pool for InnerTube browsing/search/lyrics/mood-previews/queue/account/library-sync/write-actions plus a high-priority stream resolution worker with client rotation.
  - `src/artwork.rs`: 8-worker parallel artwork downloader with persistent disk cache (`%LOCALAPPDATA%\YT-Reflect\thumbs`), direct thumbnail loading, safe hero upscaling, `i.ytimg.com` fallback, 30-second failure cooldown, and 256-entry LRU cache synchronized with the GPU `Renderer`.
  - `src/model.rs`: Unified `PlayQueue` (local files and YouTube tracks) and view-model mapping between `yt-reflect-domain` and `yt-reflect-ui`.
  - `src/prefs.rs`: Atomic JSON persistence for `GlassConfig`, `AppBackgroundConfig`, `PlayerConfig`, `LyricsConfig`, sidebar state, equalizer gains, crossfade, and local history/likes.
  - `src/transport.rs`: System media transport adapter (SMTC on Windows, MPRIS D-Bus on Linux).
  - `src/tray.rs`: Native Windows system tray icon (`Shell_NotifyIconW`) with left-click restore and right-click context menu (`Open Youtube Reflect`, `Exit`), keeping audio playback alive in the background when the main window is closed while releasing GPU resources until restored.
  - `src/video_embed.rs`: Optional child WebView2 YouTube video surface on Windows synchronized to the Now Playing `Video` viewport while audio continues through `yt-reflect-audio`.

### Technical Highlights

- **Enriched All Search & Fast Long-Track Streaming**: `SearchFilter::All` runs `Summary`, `Songs`, `Videos`, and `Playlists` queries in parallel via `std::thread::scope`, deduplicating results and preserving pagination tokens. Stream resolution probes two byte ranges in parallel, and `HttpMediaSource` uses fast-start MP4 probing (`is_seekable = false` during `IsoMp4Reader::try_new`, re-enabled immediately after probe) so hour-long tracks start immediately without scanning the full file.
- **Startup Logo Splash & Fade-Out**: `UiAnimState::trigger_startup_splash` runs a 1.25-second launch sequence (`SPLASH_DURATION = 1.25`) rendered on `Layer::Overlay` from the very first `Bootstrap` frame through `wgpu` handoff. The centered `Youtube Reflect` logo and bold wordmark ease in (scale `0.90 -> 1.0`), hold cleanly, and transition out with a smoothstep fade (`0.70s -> 1.25s`, subtle scale `1.0 -> 1.08`) while blocking accidental pointer hits until the UI is revealed.
- **Layered Liquid Glass Optical Pipeline**: Renders `Layer::Base` offscreen over a configurable background (`Solid`, `ArtworkGlass`, or `CustomImage`), runs a variable-spread 5-stage Dual-Kawase blur pyramid, and composites physical glass surfaces (curved-bevel SDF dome refraction, RGB chromatic aberration, Fresnel catchlights, configurable rim thickness, tint opacity, vibrancy, frost grain, opt-in top/bottom soft edge blur, traveling spring-animated hover lens, and flush left sidebar).
- **On-Demand GPU Thumbnail & Multi-Script Glyph Atlases**: Thumbnail atlas with 256 slots, stored in pages that are added on demand, with GPU-driven missing-slot detection (`ensure_visible`) and frame-budgeted uploads (max 2 uploads / 1.5 ms per frame), paired with a padded R8 glyph atlas of up to four 2048x2048 pages supporting lazy-loaded multi-script fallback fonts and Unicode normalization.
- **Cinema Lyrics Gaussian Blur**: The blurred mask of each glyph of the inactive lines is computed once, at physical DPI and 16-bit precision, and kept in the glyph atlas, so scrolling lyrics cost one draw of the text instead of a filter per pixel. The active line stays sharp.
- **Damage-Based Repainting**: The renderer compares each frame with the previous one and repaints only the changed area of the backdrop, blur pyramid, scaled glass and final image, widened by the reach of the blur and the lens. An idle window presents nothing.
- **Graphics Fallbacks**: Hardware adapters are tried before software ones, in the order DirectX 12, Vulkan and OpenGL. `WGPU_BACKEND` restricts the choice.
- **Responsive Multi-Column Grids & Identity-Based Queues**: Card grids scale column counts dynamically (`adaptive_columns`, up to 10 columns) with window width; `Recently Played` and `Liked Songs` build queues by track ID identity (`track_position`) and stay frozen while browsing.
- **Optional Video Mode**: Disabled by default (`PlayerConfig::video_enabled = false`) and toggled in `Settings -> Player & Lyrics`.

### CLI Options

- `yt-reflect-desktop` launches directly into live YouTube Music feeds.
- `yt-reflect-desktop --ephemeral` starts with an in-memory profile without reading or writing `settings.json`.
- `yt-reflect-desktop --collapsed` starts with the left sidebar collapsed into icon-rail mode.
- `yt-reflect-desktop --route home|radio|library|explore|search|nowplaying|settings` opens a specific route on startup.
- `yt-reflect-desktop --settings-tab general|downloads|shortcuts|account|discord|glass|background|player|playback|equalizer|graphics|debug|about` selects a specific Settings sub-tab on startup.
- `yt-reflect-desktop --panel queue|lyrics|comments|related|equalizer` opens a side panel on startup.
- `yt-reflect-desktop --search "QUERY"` opens the Search tab and runs a live search on startup.
- `yt-reflect-desktop --play VIDEO_ID` resolves and streams a YouTube track immediately on startup.
- `yt-reflect-desktop [FILES...]` adds local audio files and starts playback in Now Playing.
- `yt-reflect-desktop --inspect FILE` validates local audio decoding and prints sample rate, channels, and codec.
- `yt-reflect-desktop --audio-smoke FILE` verifies live audio output consumption.
- `yt-reflect-desktop --transition-smoke FIRST SECOND` verifies dual-deck crossfade handoff timing.
- `yt-reflect-desktop --window-smoke` verifies bootstrap interactive first frame and WGPU first frame presentation.
