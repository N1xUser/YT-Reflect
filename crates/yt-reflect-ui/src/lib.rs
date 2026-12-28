mod bootstrap;
mod gpu;
pub mod spring;
mod text;
pub mod ui;

use serde::{Deserialize, Serialize};

pub use bootstrap::Bootstrap;
pub use gpu::{DrawResult, GraphicsInstance, GraphicsTarget, Renderer};
pub use spring::{Spring, UiAnimState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextureId(pub u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlassPreset {
    #[default]
    Crystal,
    Frosted,
    Smoked,
    UltraClear,
}

impl GlassPreset {
    pub const ALL: [Self; 4] = [Self::Crystal, Self::Frosted, Self::Smoked, Self::UltraClear];

    pub fn label(self) -> &'static str {
        match self {
            Self::Crystal => "Crystal",
            Self::Frosted => "Frosted",
            Self::Smoked => "Smoked",
            Self::UltraClear => "Ultra Clear",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlassStyle {
    #[default]
    Liquid,
    Blur,
    Transparent,
}

impl GlassStyle {
    pub const ALL: [Self; 3] = [Self::Liquid, Self::Blur, Self::Transparent];

    pub fn label(self) -> &'static str {
        match self {
            Self::Liquid => "Liquid",
            Self::Blur => "Blur",
            Self::Transparent => "Transparent",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassParam {
    BlurRadius,
    Transparency,
    Refraction,
    Chromatic,
    Specular,
    RimThickness,
    Saturation,
    FrostGrain,
    LensHeight,
    PillOpacity,
    EdgeBlurHeight,
    EdgeBlurStrength,
}

impl GlassParam {
    pub const ALL: [Self; 12] = [
        Self::BlurRadius,
        Self::Saturation,
        Self::LensHeight,
        Self::Refraction,
        Self::Chromatic,
        Self::Transparency,
        Self::PillOpacity,
        Self::Specular,
        Self::RimThickness,
        Self::FrostGrain,
        Self::EdgeBlurHeight,
        Self::EdgeBlurStrength,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::BlurRadius => "Blur Radius",
            Self::Transparency => "Surface Opacity",
            Self::Refraction => "Lens Refraction Amount",
            Self::Chromatic => "Chromatic Aberration",
            Self::Specular => "Highlight Opacity",
            Self::RimThickness => "Rim Thickness",
            Self::Saturation => "Vibrancy",
            Self::FrostGrain => "Surface Frost Grain",
            Self::LensHeight => "Lens Refraction Height",
            Self::PillOpacity => "Selection Pill Opacity",
            Self::EdgeBlurHeight => "Edge Soft Blur Height",
            Self::EdgeBlurStrength => "Edge Soft Blur Strength",
        }
    }

    pub fn range(self) -> (f32, f32) {
        match self {
            Self::BlurRadius => (0.0, 3.0),
            Self::Transparency => (0.0, 1.0),
            Self::Refraction => (0.0, 2.5),
            Self::Chromatic => (0.0, 2.5),
            Self::Specular => (0.0, 1.0),
            Self::RimThickness => (0.4, 2.6),
            Self::Saturation => (0.8, 2.2),
            Self::FrostGrain => (0.0, 1.5),
            Self::LensHeight => (6.0, 38.0),
            Self::PillOpacity => (0.0, 0.8),
            Self::EdgeBlurHeight => (24.0, 140.0),
            Self::EdgeBlurStrength => (0.0, 1.0),
        }
    }

    pub fn from_fraction(self, fraction: f32) -> f32 {
        let (lo, hi) = self.range();
        lo + (hi - lo) * fraction.clamp(0.0, 1.0)
    }

    pub fn to_fraction(self, value: f32) -> f32 {
        let (lo, hi) = self.range();
        ((value - lo) / (hi - lo).max(1e-5)).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassToggle {
    ChromaticEnabled,
    DepthEffect,
    AdaptiveContrast,
    GlassMiniPlayer,
    GlassNavBar,
    GlassSidePanel,
    SidePanelOverride,
    EdgeBlurTop,
    EdgeBlurBottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassColorSlot {
    SurfaceTint,
    SelectionPill,
    Highlight,
    SidePanelTint,
    SidePanelText,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidePanelParam {
    Vibrancy,
    BlurRadius,
    LensHeight,
    LensAmount,
    SurfaceOpacity,
}

impl SidePanelParam {
    pub const ALL: [Self; 5] = [
        Self::Vibrancy,
        Self::BlurRadius,
        Self::LensHeight,
        Self::LensAmount,
        Self::SurfaceOpacity,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Vibrancy => "Side Panel Vibrancy",
            Self::BlurRadius => "Side Panel Blur Radius",
            Self::LensHeight => "Side Panel Lens Height",
            Self::LensAmount => "Side Panel Lens Amount",
            Self::SurfaceOpacity => "Side Panel Surface Opacity",
        }
    }

    pub fn range(self) -> (f32, f32) {
        match self {
            Self::Vibrancy => (0.8, 2.2),
            Self::BlurRadius => (0.0, 3.0),
            Self::LensHeight => (6.0, 38.0),
            Self::LensAmount => (0.0, 2.5),
            Self::SurfaceOpacity => (0.0, 1.0),
        }
    }

    pub fn from_fraction(self, fraction: f32) -> f32 {
        let (lo, hi) = self.range();
        lo + (hi - lo) * fraction.clamp(0.0, 1.0)
    }

    pub fn to_fraction(self, value: f32) -> f32 {
        let (lo, hi) = self.range();
        ((value - lo) / (hi - lo).max(1e-5)).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidePanelGlassConfig {
    pub enabled: bool,
    pub vibrancy: f32,
    pub blur_radius: f32,
    pub lens_height: f32,
    pub lens_amount: f32,
    pub surface_tint: u32,
    pub surface_opacity: f32,
    pub text_color: u32,
}

impl Default for SidePanelGlassConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            vibrancy: 1.45,
            blur_radius: 1.2,
            lens_height: 18.0,
            lens_amount: 1.0,
            surface_tint: 0x0B0D12,
            surface_opacity: 0.42,
            text_color: 0xF4F6FA,
        }
    }
}

impl SidePanelGlassConfig {
    pub fn get(&self, param: SidePanelParam) -> f32 {
        match param {
            SidePanelParam::Vibrancy => self.vibrancy,
            SidePanelParam::BlurRadius => self.blur_radius,
            SidePanelParam::LensHeight => self.lens_height,
            SidePanelParam::LensAmount => self.lens_amount,
            SidePanelParam::SurfaceOpacity => self.surface_opacity,
        }
    }

    pub fn apply_param(&mut self, param: SidePanelParam, value: f32) {
        let (lo, hi) = param.range();
        let clamped = value.clamp(lo, hi);
        match param {
            SidePanelParam::Vibrancy => self.vibrancy = clamped,
            SidePanelParam::BlurRadius => self.blur_radius = clamped,
            SidePanelParam::LensHeight => self.lens_height = clamped,
            SidePanelParam::LensAmount => self.lens_amount = clamped,
            SidePanelParam::SurfaceOpacity => self.surface_opacity = clamped,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GlassConfig {
    pub antialiasing: GlassAntialiasing,
    pub render_scale_percent: u32,
    pub preset: GlassPreset,
    pub style: GlassStyle,
    pub blur_radius: f32,
    pub transparency: f32,
    pub refraction: f32,
    pub chromatic: f32,
    pub chromatic_enabled: bool,
    pub depth_effect: bool,
    pub specular: f32,
    pub rim_thickness: f32,
    pub saturation: f32,
    pub frost_grain: f32,
    pub lens_height: f32,
    pub surface_tint: u32,
    pub pill_color: u32,
    pub pill_opacity: f32,
    pub highlight_color: u32,
    pub adaptive_contrast: bool,
    pub glass_mini_player: bool,
    pub glass_nav_bar: bool,
    pub glass_side_panel: bool,
    pub side_panel: SidePanelGlassConfig,
    pub edge_blur_top: bool,
    pub edge_blur_bottom: bool,
    pub edge_blur_height: f32,
    pub edge_blur_strength: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlassAntialiasing {
    Off,
    #[default]
    X4,
    X8,
    X16,
}

impl GlassAntialiasing {
    pub fn samples(self) -> u32 {
        match self {
            Self::Off => 1,
            Self::X4 => 4,
            Self::X8 => 8,
            Self::X16 => 16,
        }
    }
}

pub(crate) const DEFAULT_GLASS_RENDER_SCALE: u32 = 75;

impl Default for GlassConfig {
    fn default() -> Self {
        Self::from_preset(GlassPreset::Crystal)
    }
}

impl GlassConfig {
    pub fn from_preset(preset: GlassPreset) -> Self {
        match preset {
            GlassPreset::Crystal => Self {
                preset,
                antialiasing: GlassAntialiasing::default(),
                render_scale_percent: DEFAULT_GLASS_RENDER_SCALE,
                style: GlassStyle::Liquid,
                blur_radius: 0.34,
                transparency: 0.43,
                refraction: 2.36,
                chromatic: 1.20,
                chromatic_enabled: true,
                depth_effect: true,
                specular: 0.10,
                rim_thickness: 1.05,
                saturation: 1.66,
                frost_grain: 0.51,
                lens_height: 17.27,
                surface_tint: 0x0C0E14,
                pill_color: 0xFFFFFF,
                pill_opacity: 0.05,
                highlight_color: 0xC8D6F0,
                adaptive_contrast: true,
                glass_mini_player: true,
                glass_nav_bar: true,
                glass_side_panel: true,
                side_panel: SidePanelGlassConfig::default(),
                edge_blur_top: false,
                edge_blur_bottom: false,
                edge_blur_height: 45.90,
                edge_blur_strength: 0.50,
            },
            GlassPreset::Frosted => Self {
                preset,
                antialiasing: GlassAntialiasing::default(),
                render_scale_percent: DEFAULT_GLASS_RENDER_SCALE,
                style: GlassStyle::Blur,
                blur_radius: 2.10,
                transparency: 0.42,
                refraction: 0.90,
                chromatic: 0.65,
                chromatic_enabled: true,
                depth_effect: true,
                specular: 0.18,
                rim_thickness: 1.0,
                saturation: 1.40,
                frost_grain: 0.55,
                lens_height: 18.0,
                surface_tint: 0x10131C,
                pill_color: 0xFFFFFF,
                pill_opacity: 0.16,
                highlight_color: 0xB8C6E0,
                adaptive_contrast: true,
                glass_mini_player: true,
                glass_nav_bar: true,
                glass_side_panel: true,
                side_panel: SidePanelGlassConfig::default(),
                edge_blur_top: false,
                edge_blur_bottom: false,
                edge_blur_height: 72.0,
                edge_blur_strength: 0.70,
            },
            GlassPreset::Smoked => Self {
                preset,
                antialiasing: GlassAntialiasing::default(),
                render_scale_percent: DEFAULT_GLASS_RENDER_SCALE,
                style: GlassStyle::Liquid,
                blur_radius: 1.45,
                transparency: 0.58,
                refraction: 0.85,
                chromatic: 0.50,
                chromatic_enabled: true,
                depth_effect: false,
                specular: 0.14,
                rim_thickness: 0.90,
                saturation: 1.20,
                frost_grain: 0.35,
                lens_height: 16.0,
                surface_tint: 0x07080C,
                pill_color: 0xFFFFFF,
                pill_opacity: 0.12,
                highlight_color: 0x8C96AD,
                adaptive_contrast: true,
                glass_mini_player: true,
                glass_nav_bar: true,
                glass_side_panel: true,
                side_panel: SidePanelGlassConfig::default(),
                edge_blur_top: false,
                edge_blur_bottom: false,
                edge_blur_height: 64.0,
                edge_blur_strength: 0.65,
            },
            GlassPreset::UltraClear => Self {
                preset,
                antialiasing: GlassAntialiasing::default(),
                render_scale_percent: DEFAULT_GLASS_RENDER_SCALE,
                style: GlassStyle::Liquid,
                blur_radius: 0.25,
                transparency: 0.12,
                refraction: 1.85,
                chromatic: 1.75,
                chromatic_enabled: true,
                depth_effect: true,
                specular: 0.28,
                rim_thickness: 1.15,
                saturation: 1.65,
                frost_grain: 0.10,
                lens_height: 24.0,
                surface_tint: 0x090B10,
                pill_color: 0xFFFFFF,
                pill_opacity: 0.12,
                highlight_color: 0xDCE6FA,
                adaptive_contrast: true,
                glass_mini_player: true,
                glass_nav_bar: true,
                glass_side_panel: true,
                side_panel: SidePanelGlassConfig::default(),
                edge_blur_top: false,
                edge_blur_bottom: false,
                edge_blur_height: 56.0,
                edge_blur_strength: 0.60,
            },
        }
    }

    pub fn get(&self, param: GlassParam) -> f32 {
        match param {
            GlassParam::BlurRadius => self.blur_radius,
            GlassParam::Transparency => self.transparency,
            GlassParam::Refraction => self.refraction,
            GlassParam::Chromatic => self.chromatic,
            GlassParam::Specular => self.specular,
            GlassParam::RimThickness => self.rim_thickness,
            GlassParam::Saturation => self.saturation,
            GlassParam::FrostGrain => self.frost_grain,
            GlassParam::LensHeight => self.lens_height,
            GlassParam::PillOpacity => self.pill_opacity,
            GlassParam::EdgeBlurHeight => self.edge_blur_height,
            GlassParam::EdgeBlurStrength => self.edge_blur_strength,
        }
    }

    pub fn apply_param(&mut self, param: GlassParam, value: f32) {
        let (lo, hi) = param.range();
        let clamped = value.clamp(lo, hi);
        match param {
            GlassParam::BlurRadius => self.blur_radius = clamped,
            GlassParam::Transparency => self.transparency = clamped,
            GlassParam::Refraction => self.refraction = clamped,
            GlassParam::Chromatic => self.chromatic = clamped,
            GlassParam::Specular => self.specular = clamped,
            GlassParam::RimThickness => self.rim_thickness = clamped,
            GlassParam::Saturation => self.saturation = clamped,
            GlassParam::FrostGrain => self.frost_grain = clamped,
            GlassParam::LensHeight => self.lens_height = clamped,
            GlassParam::PillOpacity => self.pill_opacity = clamped,
            GlassParam::EdgeBlurHeight => self.edge_blur_height = clamped,
            GlassParam::EdgeBlurStrength => self.edge_blur_strength = clamped,
        }
    }

    pub fn apply_toggle(&mut self, toggle: GlassToggle) {
        match toggle {
            GlassToggle::ChromaticEnabled => self.chromatic_enabled = !self.chromatic_enabled,
            GlassToggle::DepthEffect => self.depth_effect = !self.depth_effect,
            GlassToggle::AdaptiveContrast => self.adaptive_contrast = !self.adaptive_contrast,
            GlassToggle::GlassMiniPlayer => self.glass_mini_player = !self.glass_mini_player,
            GlassToggle::GlassNavBar => self.glass_nav_bar = !self.glass_nav_bar,
            GlassToggle::GlassSidePanel => self.glass_side_panel = !self.glass_side_panel,
            GlassToggle::SidePanelOverride => self.side_panel.enabled = !self.side_panel.enabled,
            GlassToggle::EdgeBlurTop => self.edge_blur_top = !self.edge_blur_top,
            GlassToggle::EdgeBlurBottom => self.edge_blur_bottom = !self.edge_blur_bottom,
        }
    }

    pub fn apply_color(&mut self, slot: GlassColorSlot, hex: u32) {
        match slot {
            GlassColorSlot::SurfaceTint => self.surface_tint = hex,
            GlassColorSlot::SelectionPill => self.pill_color = hex,
            GlassColorSlot::Highlight => self.highlight_color = hex,
            GlassColorSlot::SidePanelTint => self.side_panel.surface_tint = hex,
            GlassColorSlot::SidePanelText => self.side_panel.text_color = hex,
        }
    }

    pub fn param_normalized(&self, param: GlassParam) -> f32 {
        param.to_fraction(self.get(param))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppBackgroundMode {
    #[default]
    Solid,
    ArtworkGlass,
    CustomImage,
}

impl AppBackgroundMode {
    pub const ALL: [Self; 3] = [Self::Solid, Self::ArtworkGlass, Self::CustomImage];

    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid Obsidian",
            Self::ArtworkGlass => "Artwork Backdrop",
            Self::CustomImage => "Custom",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppBackgroundConfig {
    pub mode: AppBackgroundMode,
    pub blur: f32,
    pub dim: f32,
    pub opacity: f32,
    pub vibrance: f32,
    pub vignette: f32,
    pub playback: BackgroundPlayback,
    pub video_quality: BackgroundVideoQuality,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackgroundPlayback {
    #[default]
    Loop,
    Reverse,
    PingPong,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackgroundVideoQuality {
    Original,
    #[default]
    Balanced,
    Performance,
}

impl BackgroundVideoQuality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Balanced => "1366 × 768 / 60 FPS",
            Self::Performance => "960 × 540 / 30 FPS",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundParam {
    Opacity,
    Dim,
    Blur,
    Vibrance,
    Vignette,
}

impl AppBackgroundConfig {
    pub fn set(&mut self, param: BackgroundParam, value: f32) {
        let field = match param {
            BackgroundParam::Opacity => &mut self.opacity,
            BackgroundParam::Dim => &mut self.dim,
            BackgroundParam::Blur => &mut self.blur,
            BackgroundParam::Vibrance => &mut self.vibrance,
            BackgroundParam::Vignette => &mut self.vignette,
        };
        *field = value.clamp(0.0, 1.0);
    }
}

impl Default for AppBackgroundConfig {
    fn default() -> Self {
        Self {
            mode: AppBackgroundMode::Solid,
            blur: 0.0,
            dim: 0.62,
            opacity: 1.0,
            vibrance: 0.0,
            vignette: 0.0,
            playback: BackgroundPlayback::Loop,
            video_quality: BackgroundVideoQuality::Balanced,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerLayout {
    #[default]
    Squared,
    ReflectModern,
    ReflectGlass,
    ReflectPulse,
    AppleMusic,
    AppleMusicV2,
    Hero,
    Vinyl,
    Compact,
}

impl PlayerLayout {
    pub const ALL: [Self; 9] = [
        Self::Squared,
        Self::ReflectModern,
        Self::ReflectGlass,
        Self::ReflectPulse,
        Self::AppleMusic,
        Self::AppleMusicV2,
        Self::Hero,
        Self::Vinyl,
        Self::Compact,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Squared => "Reflect Classic",
            Self::ReflectModern => "Reflect Modern",
            Self::ReflectGlass => "Reflect Glass",
            Self::ReflectPulse => "Reflect Pulse",
            Self::AppleMusic => "Apple Music",
            Self::AppleMusicV2 => "Large Artwork",
            Self::Hero => "Full Bleed",
            Self::Vinyl => "Vinyl Disc",
            Self::Compact => "Compact",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Self::Squared => "Artwork above the controls",
            Self::ReflectModern => "Artwork melting into the page",
            Self::ReflectGlass => "One big pane of liquid glass",
            Self::ReflectPulse => "Moves with the music",
            Self::AppleMusic => "Live lyrics beside the song",
            Self::AppleMusicV2 => "Bigger artwork, same controls",
            Self::Hero => "Artwork fills the window",
            Self::Vinyl => "A spinning record",
            Self::Compact => "A small card",
        }
    }

    /// Whether it draws the frequency bands of the music.
    pub fn shows_spectrum(self) -> bool {
        matches!(self, Self::ReflectGlass | Self::ReflectPulse)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SliderStyle {
    #[default]
    Default,
    Wavy,
    Slim,
}

impl SliderStyle {
    pub const ALL: [Self; 3] = [Self::Default, Self::Wavy, Self::Slim];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Wavy => "Wavy",
            Self::Slim => "Slim",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioQualityPref {
    #[default]
    Auto,
    High,
    Medium,
    Low,
}

impl AudioQualityPref {
    pub const ALL: [Self; 4] = [Self::Auto, Self::High, Self::Medium, Self::Low];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Self::Auto => "Best available",
            Self::High => "Highest bitrate Opus/AAC",
            Self::Medium => "Balanced ~128 kbps",
            Self::Low => "Data saver ~64 kbps",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerToggle {
    Video,
    FullBleed,
    GlassBackground,
    ArtworkShadow,
    ShowNextTrack,
    ShowVolumeBar,
    WavySeekBar,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerConfig {
    pub video_enabled: bool,
    pub layout: PlayerLayout,
    pub slider_style: SliderStyle,
    pub full_bleed: bool,
    pub glass_background: bool,
    pub artwork_shadow: bool,
    pub show_next_track: bool,
    pub show_volume_bar: bool,
    pub wavy_seek_bar: bool,
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            video_enabled: false,
            layout: PlayerLayout::Squared,
            slider_style: SliderStyle::Default,
            full_bleed: false,
            glass_background: true,
            artwork_shadow: true,
            show_next_track: true,
            show_volume_bar: true,
            wavy_seek_bar: false,
        }
    }
}

impl PlayerConfig {
    pub fn set_layout(&mut self, layout: PlayerLayout) {
        self.layout = layout;
        self.full_bleed = layout == PlayerLayout::Hero;
    }

    pub fn set_slider_style(&mut self, style: SliderStyle) {
        self.slider_style = style;
        self.wavy_seek_bar = style == SliderStyle::Wavy;
    }

    pub fn apply_toggle(&mut self, toggle: PlayerToggle) {
        match toggle {
            PlayerToggle::Video => self.video_enabled = !self.video_enabled,
            PlayerToggle::FullBleed => {
                self.full_bleed = !self.full_bleed;
                self.layout = if self.full_bleed {
                    PlayerLayout::Hero
                } else {
                    PlayerLayout::Squared
                };
            }
            PlayerToggle::GlassBackground => self.glass_background = !self.glass_background,
            PlayerToggle::ArtworkShadow => self.artwork_shadow = !self.artwork_shadow,
            PlayerToggle::ShowNextTrack => self.show_next_track = !self.show_next_track,
            PlayerToggle::ShowVolumeBar => self.show_volume_bar = !self.show_volume_bar,
            PlayerToggle::WavySeekBar => {
                self.wavy_seek_bar = !self.wavy_seek_bar;
                self.slider_style = if self.wavy_seek_bar {
                    SliderStyle::Wavy
                } else {
                    SliderStyle::Default
                };
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LyricsFont {
    #[default]
    Default,
    Rounded,
    Serif,
    Mono,
}

impl LyricsFont {
    pub const ALL: [Self; 4] = [Self::Default, Self::Rounded, Self::Serif, Self::Mono];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Rounded => "Rounded",
            Self::Serif => "Serif",
            Self::Mono => "Mono",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LyricsConfig {
    pub font: LyricsFont,
    pub text_size: f32,
    pub glow: bool,
}

impl Default for LyricsConfig {
    fn default() -> Self {
        Self {
            font: LyricsFont::Default,
            text_size: 20.0,
            glow: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    Account,
    Graphics,
    Debug,
    #[default]
    LiquidGlass,
    Background,
    PlayerLyrics,
    Equalizer,
    Discord,
    General,
    Downloads,
    Shortcuts,
    Playback,
    About,
}

impl SettingsTab {
    pub const ALL: [Self; 13] = [
        Self::General,
        Self::Downloads,
        Self::Shortcuts,
        Self::Account,
        Self::Discord,
        Self::LiquidGlass,
        Self::Background,
        Self::PlayerLyrics,
        Self::Playback,
        Self::Equalizer,
        Self::Graphics,
        Self::Debug,
        Self::About,
    ];

    pub const GROUPS: [(&'static str, &'static [Self]); 5] = [
        ("App", &[Self::General, Self::Downloads, Self::Shortcuts]),
        ("Accounts", &[Self::Account, Self::Discord]),
        (
            "Look",
            &[Self::LiquidGlass, Self::Background, Self::PlayerLyrics],
        ),
        ("Listening", &[Self::Playback, Self::Equalizer]),
        ("More", &[Self::Graphics, Self::Debug, Self::About]),
    ];

    pub fn icon(self) -> Icon {
        match self {
            Self::General => Icon::Settings,
            Self::Downloads => Icon::Download,
            Self::Shortcuts => Icon::Keyboard,
            Self::Account => Icon::User,
            Self::Discord => Icon::Users,
            Self::LiquidGlass => Icon::Sparkles,
            Self::Background => Icon::Cloud,
            Self::PlayerLyrics => Icon::Lyrics,
            Self::Playback => Icon::Play,
            Self::Equalizer => Icon::Equalizer,
            Self::Graphics => Icon::Layout,
            Self::Debug => Icon::Queue,
            Self::About => Icon::Info,
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Self::General => "Recommendations, sidebar and how the app behaves.",
            Self::Downloads => "Songs kept on this computer.",
            Self::Shortcuts => "What each key does.",
            Self::Account => "Your Google account and library.",
            Self::Discord => "Rich Presence and stream privacy.",
            Self::LiquidGlass => "Refraction, blur, tint and every glass surface.",
            Self::Background => "What shows behind the glass.",
            Self::PlayerLyrics => "Now Playing layouts, seek bar and lyrics.",
            Self::Playback => "Quality, crossfade, sleep timer and autoplay.",
            Self::Equalizer => "Equalizer, Dolby Atmos and output device.",
            Self::Graphics => "Frame rate, anti-aliasing and resolution.",
            Self::Debug => "Live playback, network and renderer events.",
            Self::About => "Version, project and licenses.",
        }
    }

    pub fn keywords(self) -> &'static str {
        match self {
            Self::General => "recommendations hidden albums sidebar banner fullscreen",
            Self::Downloads => "offline folder local files music",
            Self::Shortcuts => "keyboard keys hotkeys",
            Self::Account => "google sign in cookies sync library youtube",
            Self::Discord => "rich presence stream mute connections",
            Self::LiquidGlass => {
                "blur lens refraction chromatic tint colors presets rim edge side panel dock header"
            }
            Self::Background => "wallpaper image video dim opacity vibrance vignette blur",
            Self::PlayerLyrics => {
                "now playing layout vinyl apple music seek bar slider wavy font size glow volume video"
            }
            Self::Playback => {
                "quality crossfade normalization autoplay sleep timer queue repeat shuffle volume"
            }
            Self::Equalizer => "bands presets dolby atmos output device speakers headphones sound",
            Self::Graphics => "fps frame rate antialiasing render resolution performance",
            Self::Debug => "terminal logs diagnostics",
            Self::About => "version license github source",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Account => "Account",
            Self::LiquidGlass => "Liquid Glass",
            Self::Graphics => "Graphics",
            Self::Debug => "Debug",
            Self::Background => "Background",
            Self::PlayerLyrics => "Player & Lyrics",
            Self::Equalizer => "Equalizer",
            Self::Discord => "Discord",
            Self::General => "General",
            Self::Downloads => "Downloads",
            Self::Shortcuts => "Keyboard shortcuts",
            Self::Playback => "Playback",
            Self::About => "About",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn inset(self, amount: f32) -> Self {
        Self {
            x: self.x + amount,
            y: self.y + amount,
            w: (self.w - amount * 2.0).max(0.0),
            h: (self.h - amount * 2.0).max(0.0),
        }
    }

    pub fn intersection(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Self {
            x,
            y,
            w: ((self.x + self.w).min(other.x + other.w) - x).max(0.0),
            h: ((self.y + self.h).min(other.y + other.h) - y).max(0.0),
        }
    }

    pub(crate) fn physical(self, scale: f32) -> [f32; 4] {
        [
            self.x * scale,
            self.y * scale,
            self.w * scale,
            self.h * scale,
        ]
    }
}

pub type Color = [f32; 4];

pub fn color(hex: u32, alpha: f32) -> Color {
    let linear = |channel: u32| {
        let value = (channel & 255) as f32 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    [linear(hex >> 16), linear(hex >> 8), linear(hex), alpha]
}

pub(crate) fn luminance(ink: Color) -> f32 {
    0.2126 * ink[0] + 0.7152 * ink[1] + 0.0722 * ink[2]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    Base,
    #[default]
    Overlay,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextWeight {
    #[default]
    Bold,
    Regular,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Icon {
    Home = 1,
    Radio = 2,
    Library = 3,
    Explore = 4,
    Search = 5,
    Play = 6,
    Pause = 7,
    Previous = 8,
    Next = 9,
    Heart = 10,
    HeartFilled = 11,
    Star = 12,
    StarFilled = 13,
    More = 14,
    Back = 15,
    ChevronRight = 16,
    Share = 17,
    Info = 18,
    VolumeMute = 19,
    VolumeLow = 20,
    VolumeHigh = 21,
    Lyrics = 22,
    Queue = 23,
    Output = 24,
    Timer = 25,
    Repeat = 26,
    RepeatOne = 27,
    Equalizer = 28,
    MusicNote = 29,
    Close = 30,
    Folder = 31,
    Plus = 32,
    Sidebar = 33,
    Shuffle = 34,
    Mic = 35,
    Refresh = 36,
    Users = 37,
    Settings = 38,
    Download = 39,
    Sparkles = 40,
    Cloud = 41,
    Trash = 42,
    Expand = 43,
    User = 44,
    Dislike = 45,
    Layout = 46,
    Hide = 47,
    Menu = 48,
    Comment = 49,
    Like = 50,
    Fullscreen = 51,
    Link = 52,
    ChevronDown = 53,
    ChevronUp = 54,
    Check = 55,
    Keyboard = 56,
}

impl Icon {
    pub(crate) fn id(self) -> f32 {
        self as u32 as f32
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Glass {
    pub bounds: Rect,
    pub radius: f32,
    pub tint: Color,
    pub lens: f32,
    pub rim: f32,
    pub saturation: f32,
    pub aberration: f32,
    pub shadow: f32,
    pub is_side_panel: bool,
}

impl Glass {
    pub fn new(bounds: Rect, radius: f32, tint: Color, lens: f32) -> Self {
        Self {
            bounds,
            radius,
            tint,
            lens,
            rim: 0.20,
            saturation: 1.50,
            aberration: 0.055,
            shadow: 0.28,
            is_side_panel: false,
        }
    }
}

#[derive(Clone)]
pub(crate) enum Element {
    Clip(Option<Rect>),
    Logo {
        bounds: Rect,
        opacity: f32,
    },
    Solid {
        bounds: Rect,
        radius: f32,
        ink: Color,
    },
    Border {
        bounds: Rect,
        radius: f32,
        thickness: f32,
        ink: Color,
    },
    Shadow {
        bounds: Rect,
        radius: f32,
        blur: f32,
        alpha: f32,
    },
    Artwork {
        bounds: Rect,
        radius: f32,
        fallback: Option<TextureId>,
        opacity: f32,
        /// How much of the right side, or of the bottom when negative, dissolves.
        fade: f32,
        /// Radians clockwise. The bounds do not turn, so only a disc looks right.
        angle: f32,
    },
    Bar {
        from: [f32; 2],
        to: [f32; 2],
        thickness: f32,
        ink: Color,
    },
    Wallpaper {
        config: AppBackgroundConfig,
        bounds: Rect,
        radius: f32,
        opacity: f32,
    },
    Image {
        bounds: Rect,
        radius: f32,
        id: Option<TextureId>,
        opacity: f32,
    },
    /// The colors of the artwork without its shapes, so glass on top stays readable.
    SoftArtwork {
        bounds: Rect,
        fallback: Option<TextureId>,
        opacity: f32,
    },
    Icon {
        bounds: Rect,
        icon: Icon,
        ink: Color,
    },
    WavyBar {
        bounds: Rect,
        phase: f32,
        ink: Color,
    },
    Text {
        x: f32,
        y: f32,
        size: f32,
        weight: TextWeight,
        align: TextAlign,
        ink: Color,
        value: String,
        width: f32,
        highlight: Option<(Color, f32)>,
        blur: f32,
    },
}

fn overlaps(a: Rect, b: Rect) -> bool {
    let shared = a.intersection(b);
    shared.w > 0.0 && shared.h > 0.0
}

impl Element {
    /// Where it draws, or nothing for clips and the pictures that fill the background.
    fn content_bounds(&self) -> Option<Rect> {
        match self {
            Self::Clip(_) | Self::Wallpaper { .. } | Self::SoftArtwork { .. } => None,
            Self::Logo { bounds, .. }
            | Self::Solid { bounds, .. }
            | Self::Border { bounds, .. }
            | Self::Shadow { bounds, .. }
            | Self::Artwork { bounds, .. }
            | Self::Image { bounds, .. }
            | Self::Icon { bounds, .. }
            | Self::WavyBar { bounds, .. } => Some(*bounds),
            Self::Bar {
                from,
                to,
                thickness,
                ..
            } => Some(
                Rect::new(
                    from[0].min(to[0]),
                    from[1].min(to[1]),
                    (from[0] - to[0]).abs(),
                    (from[1] - to[1]).abs(),
                )
                .inset(-thickness),
            ),
            Self::Text {
                x, y, size, width, ..
            } => Some(Rect::new(*x, *y, *width, size * 1.35)),
        }
    }

    /// Something to look at or read, unlike the plates below it. A light plate counts, because
    /// the text on it is dark.
    fn is_content(&self) -> bool {
        match self {
            Self::Solid { ink, .. } => ink[3] > 0.6 && luminance(*ink) > 0.5,
            Self::Border { .. } | Self::Shadow { .. } => false,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EdgeBlur {
    pub bounds: Rect,
    pub direction: f32,
    /// For the sideways direction, the part of the width it takes to reach full strength.
    pub ramp: f32,
    pub strength: f32,
    pub saturation: f32,
    pub tint: Color,
}

#[derive(Clone, Copy)]
pub(crate) struct SceneGlass {
    pub(crate) style: Glass,
    pub(crate) opacity: f32,
    pub(crate) clip: Option<Rect>,
    /// Nothing to read is seen through it, so its middle may bend a sharp picture.
    pub(crate) clear: bool,
}

impl std::ops::Deref for SceneGlass {
    type Target = Glass;

    fn deref(&self) -> &Glass {
        &self.style
    }
}

pub const APP_NAME: &str = "Youtube Reflect";
pub const APP_VERSION: &str = "2.0.2";

pub fn app_logo() -> ArtworkPixels {
    ArtworkPixels::decode_with_max(include_bytes!("../assets/yt-reflect.webp"), 96)
        .expect("valid app logo")
}

pub struct Scene {
    pub(crate) background: Color,
    pub(crate) glass_config: GlassConfig,
    pub(crate) base_elements: Vec<Element>,
    pub(crate) edge_blurs: Vec<EdgeBlur>,
    pub(crate) glass: Vec<SceneGlass>,
    pub(crate) elements: Vec<Element>,
    layer: Layer,
    clip: Option<Rect>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            background: color(0x040507, 1.0),
            glass_config: GlassConfig::default(),
            base_elements: Vec::new(),
            edge_blurs: Vec::new(),
            glass: Vec::new(),
            elements: Vec::new(),
            layer: Layer::Overlay,
            clip: None,
        }
    }
}

impl Scene {
    pub fn image_ids(&self) -> impl Iterator<Item = TextureId> + '_ {
        self.base_elements
            .iter()
            .chain(&self.elements)
            .filter_map(|element| match element {
                Element::Artwork { fallback, .. } | Element::SoftArtwork { fallback, .. } => {
                    *fallback
                }
                Element::Image { id, .. } => *id,
                _ => None,
            })
    }

    pub fn reset(&mut self) {
        self.background = color(0x040507, 1.0);
        self.glass_config = GlassConfig::default();
        self.base_elements.clear();
        self.edge_blurs.clear();
        self.glass.clear();
        self.elements.clear();
        self.layer = Layer::Overlay;
        self.clip = None;
    }

    fn set_clip(&mut self, clip: Option<Rect>) {
        self.clip = clip;
        self.base_elements.push(Element::Clip(clip));
        self.elements.push(Element::Clip(clip));
    }

    pub(crate) fn with_clip<T>(&mut self, bounds: Rect, compose: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.clip;
        self.set_clip(Some(
            before.map_or(bounds, |outer| outer.intersection(bounds)),
        ));
        let result = compose(self);
        self.set_clip(before);
        result
    }

    pub(crate) fn flatten(&mut self) {
        for glass in self.glass.drain(..) {
            let mut ink = glass.tint;
            ink[3] = (ink[3] * glass.opacity).max(0.08);
            self.base_elements.push(Element::Solid {
                bounds: glass.bounds,
                radius: glass.radius,
                ink,
            });
        }
        self.base_elements.append(&mut self.elements);
        self.edge_blurs.clear();
    }

    pub fn edge_blur(&mut self, bounds: Rect, direction: f32, strength: f32) {
        self.edge_blurs.push(EdgeBlur {
            bounds,
            direction,
            ramp: 1.0,
            strength,
            saturation: 1.15,
            tint: [0.0, 0.0, 0.0, 0.0],
        });
    }

    pub fn backdrop_blur(&mut self, bounds: Rect, strength: f32, saturation: f32, tint: Color) {
        self.edge_blurs.push(EdgeBlur {
            bounds,
            direction: 0.0,
            ramp: 1.0,
            strength,
            saturation,
            tint,
        });
    }

    /// Blurs and tints from left to right, at full strength after `ramp` of the width.
    pub fn melt_right(&mut self, bounds: Rect, ramp: f32, saturation: f32, tint: Color) {
        self.edge_blurs.push(EdgeBlur {
            bounds,
            direction: 2.0,
            ramp,
            strength: 1.0,
            saturation,
            tint,
        });
    }

    /// Blurs and tints from top to bottom.
    pub fn melt_down(&mut self, bounds: Rect, saturation: f32, tint: Color) {
        self.edge_blurs.push(EdgeBlur {
            bounds,
            direction: -1.0,
            ramp: 1.0,
            strength: 1.0,
            saturation,
            tint,
        });
    }

    pub fn set_background(&mut self, bg: Color) {
        self.background = bg;
    }

    pub fn set_glass_config(&mut self, cfg: GlassConfig) {
        self.glass_config = cfg;
    }

    pub fn glass_config(&self) -> GlassConfig {
        self.glass_config
    }

    pub fn set_layer(&mut self, layer: Layer) {
        self.layer = layer;
    }

    pub fn layer(&self) -> Layer {
        self.layer
    }

    fn target_vec(&mut self) -> &mut Vec<Element> {
        match self.layer {
            Layer::Base => &mut self.base_elements,
            Layer::Overlay => &mut self.elements,
        }
    }

    pub fn glass(&mut self, bounds: Rect, radius: f32, tint: Color, lens: f32) {
        self.glass_styled(Glass::new(bounds, radius, tint, lens));
    }

    pub fn glass_styled(&mut self, style: Glass) {
        self.glass.push(SceneGlass {
            style,
            opacity: 1.0,
            clip: self.clip,
            clear: false,
        });
    }

    /// A lens that bends the page but not its pictures and words, which are drawn on top of it.
    /// `content` is where the page starts in the base layer, after its background.
    pub(crate) fn glass_below_content(
        &mut self,
        style: Glass,
        opacity: f32,
        area: Rect,
        content: Option<usize>,
    ) {
        if let Some(from) = content {
            self.lift_content(from, style.bounds.inset(-8.0), area);
        }
        self.glass.push(SceneGlass {
            style,
            opacity,
            clip: Some(area),
            clear: true,
        });
    }

    fn lift_content(&mut self, from: usize, lens: Rect, area: Rect) {
        let below = area.y + area.h;
        let rest = Rect::new(-1.0e5, below, 2.0e5, 1.0e5);
        let mut clip = None;
        let mut lifted = Vec::new();
        let mut covered: Vec<Rect> = Vec::new();
        let tail = self
            .base_elements
            .split_off(from.min(self.base_elements.len()));
        for element in tail {
            if let Element::Clip(bounds) = element {
                clip = bounds;
                self.base_elements.push(element);
                continue;
            }
            let Some(bounds) = element.content_bounds() else {
                self.base_elements.push(element);
                continue;
            };
            let visible = clip.map_or(bounds, |clip| bounds.intersection(clip));
            let lifts = overlaps(visible, lens)
                && (element.is_content() || covered.iter().any(|other| overlaps(visible, *other)));
            if !lifts {
                self.base_elements.push(element);
                continue;
            }
            covered.push(visible);
            // What the player bar covers stays below its glass.
            if visible.y + visible.h > below {
                self.base_elements.push(Element::Clip(Some(
                    clip.map_or(rest, |clip| clip.intersection(rest)),
                )));
                self.base_elements.push(element.clone());
                self.base_elements.push(Element::Clip(clip));
            }
            lifted.push(Element::Clip(Some(
                clip.map_or(area, |clip| clip.intersection(area)),
            )));
            lifted.push(element);
        }
        if !lifted.is_empty() {
            lifted.push(Element::Clip(None));
            self.elements.splice(0..0, lifted);
        }
    }

    pub(crate) fn with_opacity<T>(
        &mut self,
        opacity: f32,
        compose: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let base = self.base_elements.len();
        let overlay = self.elements.len();
        let glass = self.glass.len();
        let result = compose(self);
        if opacity < 1.0 {
            for element in self.base_elements[base..]
                .iter_mut()
                .chain(&mut self.elements[overlay..])
            {
                match element {
                    Element::Clip(_) => {}
                    Element::Solid { ink, .. }
                    | Element::Border { ink, .. }
                    | Element::Bar { ink, .. }
                    | Element::WavyBar { ink, .. }
                    | Element::Icon { ink, .. } => ink[3] *= opacity,
                    Element::Image { opacity: alpha, .. }
                    | Element::Artwork { opacity: alpha, .. }
                    | Element::SoftArtwork { opacity: alpha, .. }
                    | Element::Wallpaper { opacity: alpha, .. }
                    | Element::Logo { opacity: alpha, .. }
                    | Element::Shadow { alpha, .. } => *alpha *= opacity,
                    Element::Text { ink, highlight, .. } => {
                        ink[3] *= opacity;
                        if let Some((ink, _)) = highlight {
                            ink[3] *= opacity;
                        }
                    }
                }
            }
            for glass in &mut self.glass[glass..] {
                glass.opacity *= opacity;
            }
        }
        result
    }

    pub(crate) fn logo(&mut self, bounds: Rect) {
        self.target_vec().push(Element::Logo {
            bounds,
            opacity: 1.0,
        });
    }

    pub fn solid(&mut self, bounds: Rect, radius: f32, ink: Color) {
        self.target_vec().push(Element::Solid {
            bounds,
            radius,
            ink,
        });
    }

    pub fn border(&mut self, bounds: Rect, radius: f32, thickness: f32, ink: Color) {
        self.target_vec().push(Element::Border {
            bounds,
            radius,
            thickness,
            ink,
        });
    }

    pub fn shadow(&mut self, bounds: Rect, radius: f32, blur: f32, alpha: f32) {
        self.target_vec().push(Element::Shadow {
            bounds,
            radius,
            blur,
            alpha,
        });
    }

    pub fn artwork(&mut self, bounds: Rect, radius: f32) {
        self.target_vec().push(Element::Artwork {
            bounds,
            radius,
            fallback: None,
            opacity: 1.0,
            fade: 0.0,
            angle: 0.0,
        });
    }

    pub fn artwork_or_image(&mut self, bounds: Rect, radius: f32, fallback: Option<TextureId>) {
        self.target_vec().push(Element::Artwork {
            bounds,
            radius,
            fallback,
            opacity: 1.0,
            fade: 0.0,
            angle: 0.0,
        });
    }

    /// Artwork whose right side, or bottom when `fade` is negative, dissolves into the page.
    pub fn artwork_fading(&mut self, bounds: Rect, fallback: Option<TextureId>, fade: f32) {
        self.target_vec().push(Element::Artwork {
            bounds,
            radius: 0.0,
            fallback,
            opacity: 1.0,
            fade,
            angle: 0.0,
        });
    }

    /// Artwork on a disc turned by `angle` radians.
    pub fn artwork_disc(&mut self, bounds: Rect, fallback: Option<TextureId>, angle: f32) {
        self.target_vec().push(Element::Artwork {
            bounds,
            radius: bounds.w * 0.5,
            fallback,
            opacity: 1.0,
            fade: 0.0,
            angle,
        });
    }

    /// A line with round ends, in any direction.
    pub fn bar(&mut self, from: [f32; 2], to: [f32; 2], thickness: f32, ink: Color) {
        self.target_vec().push(Element::Bar {
            from,
            to,
            thickness,
            ink,
        });
    }

    pub fn wallpaper(&mut self, bounds: Rect, radius: f32, config: AppBackgroundConfig) {
        self.target_vec().push(Element::Wallpaper {
            config,
            bounds,
            radius,
            opacity: config.opacity,
        });
    }

    pub fn image(&mut self, bounds: Rect, radius: f32, id: Option<TextureId>) {
        self.target_vec().push(Element::Image {
            bounds,
            radius,
            id,
            opacity: 1.0,
        });
    }

    pub fn soft_artwork(&mut self, bounds: Rect, fallback: Option<TextureId>) {
        self.target_vec().push(Element::SoftArtwork {
            bounds,
            fallback,
            opacity: 1.0,
        });
    }

    pub fn icon(&mut self, bounds: Rect, icon: Icon, ink: Color) {
        self.target_vec().push(Element::Icon { bounds, icon, ink });
    }

    pub fn wavy_bar(&mut self, bounds: Rect, phase: f32, ink: Color) {
        self.target_vec()
            .push(Element::WavyBar { bounds, phase, ink });
    }

    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        ink: Color,
        value: impl Into<String>,
        width: f32,
    ) {
        self.target_vec().push(Element::Text {
            x,
            y,
            size,
            weight: TextWeight::Bold,
            align: TextAlign::Left,
            ink,
            value: value.into(),
            width,
            highlight: None,
            blur: 0.0,
        });
    }

    pub fn text_styled(
        &mut self,
        bounds: Rect,
        size: f32,
        weight: TextWeight,
        align: TextAlign,
        ink: Color,
        value: impl Into<String>,
    ) {
        self.target_vec().push(Element::Text {
            x: bounds.x,
            y: bounds.y,
            size,
            weight,
            align,
            ink,
            value: value.into(),
            width: bounds.w,
            highlight: None,
            blur: 0.0,
        });
    }

    #[expect(clippy::too_many_arguments)]
    pub fn text_blurred(
        &mut self,
        bounds: Rect,
        size: f32,
        weight: TextWeight,
        align: TextAlign,
        ink: Color,
        value: impl Into<String>,
        blur: f32,
    ) {
        self.target_vec().push(Element::Text {
            x: bounds.x,
            y: bounds.y,
            size,
            weight,
            align,
            ink,
            value: value.into(),
            width: bounds.w,
            highlight: None,
            blur,
        });
    }

    pub fn lyric(
        &mut self,
        bounds: Rect,
        size: f32,
        ink: Color,
        dim: Color,
        value: &str,
        cutoff: f32,
    ) {
        self.target_vec().push(Element::Text {
            x: bounds.x,
            y: bounds.y,
            size,
            weight: TextWeight::Bold,
            align: TextAlign::Left,
            ink: dim,
            value: value.into(),
            width: bounds.w,
            highlight: Some((ink, cutoff)),
            blur: 0.0,
        });
    }
}

pub struct ArtworkPixels {
    pub rgba: image::RgbaImage,
}

impl ArtworkPixels {
    pub fn decode(data: &[u8]) -> Option<Self> {
        Self::decode_with_max(data, 1024)
    }

    pub fn decode_with_max(data: &[u8], max_dim: u32) -> Option<Self> {
        use image::ImageReader;
        use std::io::Cursor;
        let mut image = ImageReader::new(Cursor::new(data))
            .with_guessed_format()
            .ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(32 * 1024 * 1024);
        image.limits(limits);
        let image = image.decode().ok()?;
        let limit = max_dim.max(64);
        let rgba = if image.width() > limit || image.height() > limit {
            image.thumbnail(limit, limit).to_rgba8()
        } else {
            image.into_rgba8()
        };
        Some(Self { rgba })
    }
}
