use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::util::StagingBelt;
use wgpu::{
    BindGroup, BindGroupLayout, BindingType, BlendState, Buffer, BufferUsages, ColorTargetState,
    CommandEncoder, Device, Extent3d, LoadOp, Queue, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipeline, Sampler, ShaderModule, ShaderStages, StoreOp, Texture,
    TextureFormat, TextureUsages, TextureView, VertexBufferLayout,
};
use winit::window::Window;

use crate::text::{TextAtlas, TextStyle, blur_pad};
use crate::{
    ArtworkPixels, Color, Element, Glass, GlassConfig, GlassStyle, Icon, Rect, Scene, TextureId,
};

const ARTWORK_FADE_SECS: f32 = 0.32;
const SCENE: TextureFormat = TextureFormat::Rgba8Unorm;
const MAX_QUADS: usize = 16384;
const MAX_GLASS: usize = 64;
const MAX_EDGE_BLURS: usize = 8;
const BLUR_STAGES: usize = 5;
const IDLE_COPY_FRAMES: u32 = 30;
const THUMB_ATLAS: u32 = 4096;
const THUMB_GRID: u32 = 16;
const THUMB_CELL: u32 = THUMB_ATLAS / THUMB_GRID;
const PAGE_CELLS: u32 = 4;
const THUMB_INNER: u32 = THUMB_CELL - 2;
const THUMB_SLOTS: usize = (THUMB_GRID * THUMB_GRID) as usize;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Quad {
    bounds: [f32; 4],
    color: [f32; 4],
    uv: [f32; 4],
    style: [f32; 4],
    uv_clip: [f32; 4],
    clip: [f32; 4],
}

const FULL_UV_CLIP: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const NO_CLIP: [f32; 4] = [-1.0e6, -1.0e6, 1.0e6, 1.0e6];

const QUAD_ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32x4,
    5 => Float32x4
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Optics {
    source: [f32; 4],
    rect: [f32; 4],
    optics: [f32; 4],
    tint: [f32; 4],
    radii: [f32; 4],
    lighting: [f32; 4],
    extra: [f32; 4],
    highlight_rgb: [f32; 4],
    /// The brightest the glass may get behind text, and how much its middle is blurred.
    legibility: [f32; 4],
}

pub enum DrawResult {
    Presented,
    Deferred,
    Hidden,
    SurfaceLost,
}

#[derive(Clone, Copy)]
struct ThumbSlot {
    id: TextureId,
    used: u64,
    dims: [u32; 2],
}

struct ThumbnailAtlas {
    texture: Texture,
    slots: [Option<ThumbSlot>; THUMB_SLOTS],
    lookup: HashMap<TextureId, usize>,
    tick: u64,
}

fn thumbnail_origin(index: u32) -> (u32, u32) {
    (index / PAGE_CELLS, index % PAGE_CELLS * THUMB_CELL + 1)
}

impl ThumbnailAtlas {
    fn new(device: &Device) -> Self {
        let texture = atlas_texture(
            device,
            "Thumbnail atlas",
            extent(1, 1),
            TextureFormat::Rgba8UnormSrgb,
            TextureUsages::COPY_DST,
        );
        Self {
            texture,
            slots: [None; THUMB_SLOTS],
            lookup: HashMap::new(),
            tick: 0,
        }
    }

    fn upload(
        &mut self,
        device: &Device,
        queue: &Queue,
        id: TextureId,
        pixels: &ArtworkPixels,
    ) -> bool {
        let (src_w, src_h) = pixels.rgba.dimensions();
        if src_w == 0 || src_h == 0 {
            return false;
        }
        self.tick = self.tick.wrapping_add(1);
        let slot_index = if let Some(&existing) = self.lookup.get(&id) {
            existing
        } else if let Some(empty) = self.slots.iter().position(Option::is_none) {
            empty
        } else {
            let victim = self
                .slots
                .iter()
                .enumerate()
                .min_by_key(|(_, slot)| slot.map_or(0, |s| s.used))
                .map_or(0, |(idx, _)| idx);
            if let Some(old) = self.slots[victim] {
                self.lookup.remove(&old.id);
            }
            victim
        };
        let (page, ox) = thumbnail_origin(slot_index as u32);
        let grew = self.texture.width() == 1 || page >= self.texture.depth_or_array_layers();
        if grew {
            let next = atlas_texture(
                device,
                "Thumbnail atlas",
                Extent3d {
                    width: THUMB_CELL * PAGE_CELLS,
                    height: THUMB_CELL,
                    depth_or_array_layers: if page < 16 {
                        page + 1
                    } else {
                        (page + 1).next_multiple_of(4)
                    },
                },
                TextureFormat::Rgba8UnormSrgb,
                TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
            );
            if self.texture.width() > 1 {
                copy_atlas(device, queue, &self.texture, &next);
            }
            self.texture = next;
        }
        let resized = if src_w > THUMB_INNER || src_h > THUMB_INNER {
            let scale = (THUMB_INNER as f32 / src_w as f32).min(THUMB_INNER as f32 / src_h as f32);
            let dst_w = ((src_w as f32 * scale).round() as u32).clamp(1, THUMB_INNER);
            let dst_h = ((src_h as f32 * scale).round() as u32).clamp(1, THUMB_INNER);
            Some(image::imageops::resize(
                &pixels.rgba,
                dst_w,
                dst_h,
                image::imageops::FilterType::Triangle,
            ))
        } else {
            None
        };
        let img = resized.as_ref().unwrap_or(&pixels.rgba);
        let (w, h) = img.dimensions();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: ox,
                    y: 1,
                    z: page,
                },
                aspect: wgpu::TextureAspect::All,
            },
            img.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            extent(w, h),
        );
        self.slots[slot_index] = Some(ThumbSlot {
            id,
            used: self.tick,
            dims: [w, h],
        });
        self.lookup.insert(id, slot_index);
        grew
    }

    fn evict(&mut self, id: TextureId) {
        if let Some(index) = self.lookup.remove(&id) {
            self.slots[index] = None;
        }
    }

    fn clear(&mut self) {
        self.slots = [None; THUMB_SLOTS];
        self.lookup.clear();
    }

    fn has(&self, id: TextureId) -> bool {
        self.lookup.contains_key(&id)
    }

    fn logical_height(&self) -> f32 {
        let rows = (self.texture.depth_or_array_layers() * PAGE_CELLS).div_ceil(THUMB_GRID);
        (rows.next_power_of_two() * THUMB_CELL) as f32
    }

    fn uv_cover(&mut self, id: TextureId, bounds: Rect) -> Option<[f32; 4]> {
        let &index = self.lookup.get(&id)?;
        let slot = self.slots[index].as_mut()?;
        self.tick = self.tick.wrapping_add(1);
        slot.used = self.tick;
        let [iw, ih] = slot.dims;
        let col = (index as u32) % THUMB_GRID;
        let row = (index as u32) / THUMB_GRID;
        let ox = (col * THUMB_CELL + 1) as f32 / THUMB_ATLAS as f32;
        let atlas_height = self.logical_height();
        let oy = (row * THUMB_CELL + 1) as f32 / atlas_height;
        let sw = iw as f32 / THUMB_ATLAS as f32;
        let sh = ih as f32 / atlas_height;
        let aspect_img = iw as f32 / ih.max(1) as f32;
        let aspect_box = bounds.w.max(1.0) / bounds.h.max(1.0);
        let wide = aspect_img / aspect_box;
        if wide > 1.0 {
            let crop_w = sw / wide;
            Some([ox + (sw - crop_w) * 0.5, oy, crop_w, sh])
        } else {
            let crop_h = sh * wide;
            Some([ox, oy + (sh - crop_h) * 0.5, sw, crop_h])
        }
    }
}

/// The slot of the blurred artwork among the thumbnails.
const SOFT_ARTWORK: TextureId = TextureId(u64::MAX);

/// Blurring a tiny copy is cheap, and stretching it back smoothly leaves no trace of its pixels.
fn soften(art: &ArtworkPixels) -> ArtworkPixels {
    use image::imageops;
    let tiny = imageops::thumbnail(&art.rgba, 32, 32);
    ArtworkPixels {
        rgba: imageops::resize(
            &imageops::blur(&tiny, 2.6),
            THUMB_INNER,
            THUMB_INNER,
            imageops::FilterType::CatmullRom,
        ),
    }
}

pub struct Renderer {
    soft_artwork: Option<ArtworkPixels>,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: Device,
    queue: Queue,
    scene_layout: BindGroupLayout,
    glass_layout: BindGroupLayout,
    base_rectangle_pipeline: RenderPipeline,
    surface_pipeline: RenderPipeline,
    rectangle_pipeline: RenderPipeline,
    wallpaper_passes: [RenderPipeline; 2],
    wallpaper_filter: Option<WallpaperFilter>,
    blur_down: RenderPipeline,
    blur_up: RenderPipeline,
    edge_blur_pipeline: RenderPipeline,
    glass_pipeline: RenderPipeline,
    glass_direct_pipeline: RenderPipeline,
    glass_wipe: RenderPipeline,
    glass_composite: RenderPipeline,
    glass_scale: u32,
    screen_uniform: Buffer,
    optics_uniform: Buffer,
    optics_stride: u32,
    optics_upload: Vec<u8>,
    staging: StagingBelt,
    instances: Buffer,
    quads: Vec<Quad>,
    atlas: TextAtlas,
    glyphs: Texture,
    artwork: Texture,
    artwork_dimensions: [u32; 2],
    has_artwork: bool,
    artwork_fade_start: Option<std::time::Instant>,
    wallpaper: Texture,
    wallpaper_dimensions: [u32; 2],
    has_wallpaper: bool,
    thumbs: ThumbnailAtlas,
    missing_thumbs: Vec<TextureId>,
    empty: Texture,
    logo: Texture,
    sampler: Sampler,
    targets: Targets,
    configured: bool,
    present_modes: Vec<wgpu::PresentMode>,
}

type Clip = [u32; 4];

#[derive(Default)]
struct FrameCache {
    valid: bool,
    base: Vec<Quad>,
    shadows: Vec<Quad>,
    overlay: Vec<Quad>,
    optics: Vec<u8>,
    clips: Vec<Option<Clip>>,
    tap: f32,
    stale_blur: Option<Clip>,
    stale_glass: Option<Clip>,
    stale_frame: Option<Clip>,
    busy: u32,
}

impl FrameCache {
    fn update_base(&mut self, quads: &[Quad], full: Clip) -> Option<Clip> {
        let area = if self.valid {
            damage(&self.base, quads, full)
        } else {
            Some(full)
        };
        self.valid = true;
        replace(&mut self.base, quads);
        self.stale_blur = union(self.stale_blur, area);
        area
    }

    fn update_blur(&mut self, tap: f32, full: Clip) -> Option<Clip> {
        if self.tap != tap {
            self.tap = tap;
            self.stale_blur = Some(full);
        }
        self.stale_blur.take()
    }

    fn update_panels(
        &mut self,
        optics: &[u8],
        stride: usize,
        clips: &[Option<Clip>],
        full: Clip,
    ) -> Option<Clip> {
        self.optics.resize(optics.len(), 0);
        self.clips.resize(clips.len(), None);
        let mut area = None;
        for (i, (old, new)) in self.clips.iter().zip(clips).enumerate() {
            let bytes = stride * (i + 1)..stride * (i + 1) + size_of::<Optics>();
            if old != new || new.is_some() && self.optics[bytes.clone()] != optics[bytes] {
                area = union(area, union(*old, *new));
            }
        }
        replace(&mut self.optics, optics);
        replace(&mut self.clips, clips);
        let [_, _, w, h] = full;
        area.map(|area| spread(area, [w, h], [w, h], 4.0))
    }

    fn update_overlay(&mut self, shadows: &[Quad], overlay: &[Quad], full: Clip) -> Option<Clip> {
        let area = union(
            damage(&self.shadows, shadows, full),
            damage(&self.overlay, overlay, full),
        );
        replace(&mut self.shadows, shadows);
        replace(&mut self.overlay, overlay);
        area
    }

    fn keep_frame(&mut self, area: Option<Clip>, full: Clip) -> bool {
        self.busy = if area.is_some_and(|area| mostly_covers(area, full)) {
            self.busy.saturating_add(1)
        } else {
            0
        };
        self.stale_frame = union(self.stale_frame, area);
        self.busy < 2
    }
}

fn mostly_covers([_, _, w, h]: Clip, [_, _, width, height]: Clip) -> bool {
    u64::from(w) * u64::from(h) * 4 > u64::from(width) * u64::from(height) * 3
}

fn replace<T: Copy>(old: &mut Vec<T>, new: &[T]) {
    old.clear();
    old.extend_from_slice(new);
}

fn intersection([x, y, w, h]: Clip, [u, v, a, b]: Clip) -> Option<Clip> {
    let left = x.max(u);
    let top = y.max(v);
    let right = (x + w).min(u + a);
    let bottom = (y + h).min(v + b);
    (right > left && bottom > top).then(|| [left, top, right - left, bottom - top])
}

fn union(a: Option<Clip>, b: Option<Clip>) -> Option<Clip> {
    let (Some([x, y, w, h]), Some([u, v, a, b])) = (a, b) else {
        return a.or(b);
    };
    let (left, top) = (x.min(u), y.min(v));
    Some([
        left,
        top,
        (x + w).max(u + a) - left,
        (y + h).max(v + b) - top,
    ])
}

fn spread([x, y, w, h]: Clip, from: [u32; 2], to: [u32; 2], margin: f32) -> Clip {
    let axis = |start: u32, len: u32, from: u32, to: u32| {
        let ratio = to as f32 / from as f32;
        let margin = margin + from as f32 * 0.001;
        let low = ((start as f32 - margin) * ratio).floor().max(0.0) as u32;
        let high = (((start + len) as f32 + margin) * ratio).ceil() as u32;
        (low.min(to), high.min(to) - low.min(to))
    };
    let (left, width) = axis(x, w, from[0], to[0]);
    let (top, height) = axis(y, h, from[1], to[1]);
    [left, top, width, height]
}

fn blur_regions(area: Clip, sizes: [[u32; 2]; 4], tap: f32) -> ([Clip; BLUR_STAGES], Clip) {
    let [screen, half, quarter, eighth] = sizes;
    let (down, up) = (tap + 1.0, tap * 0.7 + 1.0);
    let changed = spread(area, screen, half, down);
    let changed = spread(changed, half, quarter, down);
    let last = spread(changed, quarter, eighth, down);
    let small = spread(last, eighth, quarter, down);
    let large = spread(small, quarter, half, down);
    let visible = spread(last, eighth, quarter, up);
    let visible = spread(visible, quarter, half, up);
    (
        [large, small, last, small, large],
        spread(visible, half, screen, 1.0),
    )
}

fn damage(old: &[Quad], new: &[Quad], full: Clip) -> Option<Clip> {
    let same = |a: &Quad, b: &Quad| bytemuck::bytes_of(a) == bytemuck::bytes_of(b);
    let [_, _, width, height] = full;
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    let mut include = |quad: &Quad| {
        let [x, y, w, h] = quad.bounds;
        left = left.min((x.min(x + w).floor() as u32).saturating_sub(1));
        top = top.min((y.min(y + h).floor() as u32).saturating_sub(1));
        right = right.max(((x.max(x + w).ceil() as u32).saturating_add(1)).min(width));
        bottom = bottom.max(((y.max(y + h).ceil() as u32).saturating_add(1)).min(height));
    };
    if old.len() == new.len() {
        for (a, b) in old.iter().zip(new).filter(|(a, b)| !same(a, b)) {
            include(a);
            include(b);
        }
    } else {
        let start = old.iter().zip(new).take_while(|(a, b)| same(a, b)).count();
        let (old, new) = (&old[start..], &new[start..]);
        let rest = old.iter().rev().zip(new.iter().rev());
        let end = rest.take_while(|(a, b)| same(a, b)).count();
        old[..old.len() - end].iter().for_each(&mut include);
        new[..new.len() - end].iter().for_each(&mut include);
    }
    (right > left && bottom > top).then(|| [left, top, right - left, bottom - top])
}

struct Composition {
    view: TextureView,
    group: BindGroup,
}

impl Composition {
    fn new(assets: &TargetAssets<'_>, config: &wgpu::SurfaceConfiguration) -> Self {
        let view = texture(
            assets.device,
            "Composition",
            config.width,
            config.height,
            config.format,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        )
        .create_view(&Default::default());
        Self {
            group: assets.scene_group(&view),
            view,
        }
    }
}

struct ScaledGlass {
    color: TextureView,
    composite: BindGroup,
}

impl ScaledGlass {
    fn new(assets: &TargetAssets<'_>, [width, height]: [u32; 2]) -> Self {
        let color = texture(
            assets.device,
            "Liquid Glass",
            width,
            height,
            SCENE,
            TextureUsages::RENDER_ATTACHMENT,
        )
        .create_view(&Default::default());
        let composite = assets.glass_group(&color, &assets.empty.create_view(&Default::default()));
        Self { color, composite }
    }
}

struct Targets {
    composition: Option<Composition>,
    cache: FrameCache,
    scene: TextureView,
    scaled: Option<ScaledGlass>,
    glass_size: [u32; 2],
    blur: [TextureView; BLUR_STAGES],
    blur_groups: [BindGroup; BLUR_STAGES],
    glass_group: BindGroup,
    scene_group: BindGroup,
    present_group: BindGroup,
}

pub struct GraphicsTarget {
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    size: winit::dpi::PhysicalSize<u32>,
}

pub struct GraphicsInstance(wgpu::Instance);

impl Default for GraphicsInstance {
    fn default() -> Self {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        #[cfg(target_os = "windows")]
        {
            desc.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::GL;
        }
        #[cfg(not(target_os = "windows"))]
        {
            desc.backends = wgpu::Backends::VULKAN | wgpu::Backends::GL;
        }
        if let Ok(value) = std::env::var("WGPU_BACKEND") {
            let requested = wgpu::Backends::from_comma_list(&value);
            if !requested.is_empty() {
                desc.backends = requested;
            }
        }
        Self(wgpu::Instance::new(desc))
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.device.destroy();
    }
}

impl GraphicsInstance {
    pub fn capture(self, window: &Arc<Window>) -> Result<GraphicsTarget, String> {
        let Self(instance) = self;
        let surface = instance
            .create_surface(Arc::clone(window))
            .map_err(|e| e.to_string())?;
        Ok(GraphicsTarget {
            instance,
            surface,
            size: window.inner_size(),
        })
    }
}

impl Renderer {
    pub fn new(window: Arc<Window>, target: GraphicsTarget) -> Result<Self, String> {
        let GraphicsTarget {
            instance,
            surface,
            size,
        } = target;
        let mut adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
        adapters.sort_by_key(|a| {
            let info = a.get_info();
            let backend = match info.backend {
                wgpu::Backend::Dx12 => 0,
                wgpu::Backend::Vulkan => 1,
                _ => 2,
            };
            (
                info.device_type == wgpu::DeviceType::Cpu,
                backend,
                info.device_type != wgpu::DeviceType::IntegratedGpu,
            )
        });
        let mut error = String::from("No compatible graphics adapter");
        let mut output = Some(surface);
        for adapter in adapters {
            let limits = adapter.limits();
            if limits.max_texture_dimension_2d < size.width.max(size.height).max(crate::text::PAGE)
                || limits.max_texture_array_layers < THUMB_SLOTS as u32 / PAGE_CELLS
                || !adapter.is_surface_supported(output.as_ref().unwrap())
            {
                continue;
            }
            match Self::from_adapter(window.clone(), &mut output, size, adapter) {
                Ok(renderer) => return Ok(renderer),
                Err(reason) => error = reason,
            }
        }
        Err(error)
    }

    fn from_adapter(
        window: Arc<Window>,
        output: &mut Option<wgpu::Surface<'static>>,
        size: winit::dpi::PhysicalSize<u32>,
        adapter: wgpu::Adapter,
    ) -> Result<Self, String> {
        use wgpu::VertexStepMode;
        let surface = output.as_ref().unwrap();
        #[cfg(feature = "memory-profile")]
        eprintln!("adapter,{:?}", adapter.get_info().backend);
        let mut limits = wgpu::Limits::downlevel_webgl2_defaults()
            .using_resolution(adapter.limits())
            .using_alignment(adapter.limits());
        limits.max_non_sampler_bindings = adapter.limits().max_non_sampler_bindings.min(4096);
        limits.max_texture_array_layers = THUMB_SLOTS as u32 / PAGE_CELLS;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("YT-Reflect graphics"),
            required_limits: limits,
            memory_hints: wgpu::MemoryHints::Manual {
                suballocated_device_memory_block_size: (4 * 1024 * 1024)..(16 * 1024 * 1024),
            },
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("The graphics adapter cannot present to this window")?;
        if let Some(format) = surface
            .get_capabilities(&adapter)
            .formats
            .iter()
            .copied()
            .find(TextureFormat::is_srgb)
        {
            config.format = format;
        }
        config.desired_maximum_frame_latency = 1;
        let caps = surface.get_capabilities(&adapter);
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu
            && caps.usages.contains(TextureUsages::COPY_DST)
        {
            config.usage |= TextureUsages::COPY_DST;
        }
        let present_modes = caps.present_modes;

        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Scene resources"),
            entries: &[
                uniform_layout(0, false, 16, ShaderStages::VERTEX_FRAGMENT),
                atlas_layout(1),
                tex_layout(2),
                sampler_layout(3),
                tex_layout(4),
                atlas_layout(5),
                tex_layout(6),
                tex_layout(7),
            ],
        });
        let glass_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Glass resources"),
            entries: &[
                tex_layout(0),
                sampler_layout(1),
                uniform_layout(2, true, size_of::<Optics>() as u64, ShaderStages::FRAGMENT),
                tex_layout(3),
            ],
        });
        let scene_shader = shader(&device, "Scene", include_str!("scene.wgsl"));
        let glass_shader = shader(&device, "Liquid Glass", include_str!("glass.wgsl"));
        let quad_layout = [VertexBufferLayout {
            array_stride: size_of::<Quad>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &QUAD_ATTRIBUTES,
        }];
        let base_rectangle_pipeline = pipeline(
            &device,
            &scene_layout,
            &scene_shader,
            ("rectangle", "ink"),
            SCENE,
            Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            &quad_layout,
        );
        let surface_pipeline = pipeline(
            &device,
            &scene_layout,
            &scene_shader,
            ("fullscreen", "present_scene"),
            config.format,
            None,
            &[],
        );
        let rectangle_pipeline = pipeline(
            &device,
            &scene_layout,
            &scene_shader,
            ("rectangle", "ink"),
            config.format,
            Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            &quad_layout,
        );
        let wallpaper_passes = ["wall_horizontal", "wall_vertical"].map(|entry| {
            pipeline(
                &device,
                &glass_layout,
                &glass_shader,
                ("vertex", entry),
                TextureFormat::Rgba8UnormSrgb,
                None,
                &[],
            )
        });
        let blur_down = pipeline(
            &device,
            &glass_layout,
            &glass_shader,
            ("vertex", "down"),
            SCENE,
            None,
            &[],
        );
        let blur_up = pipeline(
            &device,
            &glass_layout,
            &glass_shader,
            ("vertex", "up"),
            SCENE,
            None,
            &[],
        );
        let edge_blur_pipeline = pipeline(
            &device,
            &glass_layout,
            &glass_shader,
            ("vertex", "edge_blur"),
            config.format,
            Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            &[],
        );
        let glass_pipeline = pipeline(
            &device,
            &glass_layout,
            &glass_shader,
            ("vertex", "glass"),
            SCENE,
            Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            &[],
        );
        let glass_wipe = pipeline(
            &device,
            &glass_layout,
            &glass_shader,
            ("vertex", "wipe"),
            SCENE,
            None,
            &[],
        );
        let glass_direct_pipeline = pipeline(
            &device,
            &glass_layout,
            &glass_shader,
            ("vertex", "glass"),
            config.format,
            Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            &[],
        );

        let glass_composite = pipeline(
            &device,
            &glass_layout,
            &glass_shader,
            ("vertex", "glass_composite"),
            config.format,
            Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            &[],
        );
        let invalid = pollster::block_on(validation.pop());
        let failed = pollster::block_on(internal.pop());
        if let Some(error) = invalid.or(failed) {
            return Err(error.to_string());
        }
        let atlas = TextAtlas::load()?;
        let screen_uniform = buffer(&device, "Viewport", 16, BufferUsages::UNIFORM);
        let alignment = device.limits().min_uniform_buffer_offset_alignment.max(1);
        let optics_stride = (size_of::<Optics>() as u32).div_ceil(alignment) * alignment;
        let optics_uniform = buffer(
            &device,
            "Material parameters",
            optics_stride as u64 * (MAX_GLASS + MAX_EDGE_BLURS + 1) as u64,
            BufferUsages::UNIFORM,
        );
        let instances = buffer(
            &device,
            "UI instances",
            (MAX_QUADS * size_of::<Quad>()) as u64,
            BufferUsages::VERTEX,
        );
        let glyphs = atlas_texture(
            &device,
            "Glyph atlas",
            extent(crate::text::PAGE, 64),
            TextureFormat::R8Unorm,
            TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
        );
        let artwork = texture(
            &device,
            "Empty cover",
            1,
            1,
            TextureFormat::Rgba8UnormSrgb,
            TextureUsages::COPY_DST,
        );
        let wallpaper = texture(
            &device,
            "Empty wallpaper",
            1,
            1,
            TextureFormat::Rgba8UnormSrgb,
            TextureUsages::COPY_DST,
        );
        let thumbs = ThumbnailAtlas::new(&device);
        let empty = texture(
            &device,
            "Empty background",
            1,
            1,
            SCENE,
            TextureUsages::COPY_DST,
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Linear interpolation"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let pixels = crate::app_logo().rgba;
        let logo = texture(
            &device,
            "App logo",
            pixels.width(),
            pixels.height(),
            TextureFormat::Rgba8UnormSrgb,
            TextureUsages::COPY_DST,
        );
        queue.write_texture(
            logo.as_image_copy(),
            pixels.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pixels.width() * 4),
                rows_per_image: Some(pixels.height()),
            },
            logo.size(),
        );
        let assets = TargetAssets {
            device: &device,
            scene_layout: &scene_layout,
            glass_layout: &glass_layout,
            glyphs: &glyphs,
            artwork: &artwork,
            wallpaper: &wallpaper,
            thumbs: &thumbs.texture,
            empty: &empty,
            logo: &logo,
            sampler: &sampler,
            screen: &screen_uniform,
            optics: &optics_uniform,
        };
        let targets = Targets::new(
            &assets,
            config.width,
            config.height,
            crate::DEFAULT_GLASS_RENDER_SCALE,
        );
        let staging = StagingBelt::new(device.clone(), 128 * 1024);
        Ok(Self {
            window,
            surface: output.take().unwrap(),
            config,
            device,
            queue,
            scene_layout,
            glass_layout,
            base_rectangle_pipeline,
            surface_pipeline,
            rectangle_pipeline,
            wallpaper_passes,
            wallpaper_filter: None,
            blur_down,
            blur_up,
            edge_blur_pipeline,
            glass_pipeline,
            glass_direct_pipeline,
            glass_wipe,
            glass_composite,
            glass_scale: crate::DEFAULT_GLASS_RENDER_SCALE,
            screen_uniform,
            optics_uniform,
            optics_stride,
            optics_upload: vec![0; optics_stride as usize * (MAX_GLASS + MAX_EDGE_BLURS + 1)],
            staging,
            instances,
            quads: Vec::with_capacity(4096),
            atlas,
            glyphs,
            artwork,
            artwork_dimensions: [1, 1],
            has_artwork: false,
            artwork_fade_start: None,
            wallpaper,
            wallpaper_dimensions: [1, 1],
            has_wallpaper: false,
            thumbs,
            missing_thumbs: Vec::new(),
            empty,
            logo,
            sampler,
            targets,
            configured: false,
            present_modes,
            soft_artwork: None,
        })
    }

    fn assets(&self) -> TargetAssets<'_> {
        TargetAssets {
            device: &self.device,
            scene_layout: &self.scene_layout,
            glass_layout: &self.glass_layout,
            glyphs: &self.glyphs,
            artwork: &self.artwork,
            wallpaper: self
                .wallpaper_filter
                .as_ref()
                .map_or(&self.wallpaper, |filter| &filter.output),
            thumbs: &self.thumbs.texture,
            empty: &self.empty,
            logo: &self.logo,
            sampler: &self.sampler,
            screen: &self.screen_uniform,
            optics: &self.optics_uniform,
        }
    }

    pub fn scale_factor(&self) -> f32 {
        self.window.scale_factor() as f32
    }

    #[cfg(feature = "memory-profile")]
    pub fn memory_report(&self) -> Option<wgpu::AllocatorReport> {
        self.device.generate_allocator_report()
    }

    pub fn set_background_image(&mut self, art: Option<&ArtworkPixels>) {
        self.targets.cache.valid = false;
        if let Some(art) = art {
            let dim = art.rgba.dimensions();
            let reuse = self.has_wallpaper && self.wallpaper_dimensions == [dim.0, dim.1];
            if !reuse {
                self.wallpaper = texture(
                    &self.device,
                    "App wallpaper",
                    dim.0,
                    dim.1,
                    TextureFormat::Rgba8UnormSrgb,
                    TextureUsages::COPY_DST,
                );
            }
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.wallpaper,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                art.rgba.as_raw(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(dim.0 * 4),
                    rows_per_image: Some(dim.1),
                },
                extent(dim.0, dim.1),
            );
            if reuse {
                if let Some(filter) = &mut self.wallpaper_filter {
                    filter.dirty = true;
                }
                return;
            }
            self.wallpaper_dimensions = [dim.0, dim.1];
        } else {
            self.wallpaper = texture(
                &self.device,
                "Empty wallpaper",
                1,
                1,
                TextureFormat::Rgba8UnormSrgb,
                TextureUsages::COPY_DST,
            );
            self.wallpaper_dimensions = [1, 1];
        }
        self.wallpaper_filter = None;
        self.has_wallpaper = art.is_some();
        self.rebind_scene();
    }

    fn rebind_scene(&mut self) {
        let assets = self.assets();
        let scene_group = assets.scene_group(&assets.empty.create_view(&Default::default()));
        let present_group = assets.scene_group(&self.targets.scene);
        if let Some(history) = &self.targets.composition {
            let group = assets.scene_group(&history.view);
            self.targets.composition.as_mut().unwrap().group = group;
        }
        self.targets.scene_group = scene_group;
        self.targets.present_group = present_group;
    }

    pub fn upload_image(&mut self, id: TextureId, pixels: &ArtworkPixels) {
        self.targets.cache.valid = false;
        if self.thumbs.upload(&self.device, &self.queue, id, pixels) {
            self.rebind_scene();
        }
    }

    pub fn evict_image(&mut self, id: TextureId) {
        self.thumbs.evict(id);
    }

    /// Progress of the crossfade from the low-res fallback to the full artwork.
    fn artwork_fade(&self) -> f32 {
        self.artwork_fade_start.map_or(1.0, |start| {
            (start.elapsed().as_secs_f32() / ARTWORK_FADE_SECS).clamp(0.0, 1.0)
        })
    }

    /// True while the artwork crossfade still needs frames.
    pub fn is_animating(&self) -> bool {
        self.has_artwork && self.artwork_fade() < 1.0
    }

    pub fn has_image(&self, id: TextureId) -> bool {
        self.thumbs.has(id)
    }

    pub fn missing_images(&self) -> &[TextureId] {
        &self.missing_thumbs
    }

    pub fn clear_images(&mut self) {
        self.thumbs.clear();
    }

    pub fn artwork(&mut self, art: Option<&ArtworkPixels>) {
        self.targets.cache.valid = false;
        if let Some(art) = art {
            let dim = art.rgba.dimensions();
            self.artwork = texture(
                &self.device,
                "Cover",
                dim.0,
                dim.1,
                TextureFormat::Rgba8UnormSrgb,
                TextureUsages::COPY_DST,
            );
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.artwork,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                art.rgba.as_raw(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(dim.0 * 4),
                    rows_per_image: Some(dim.1),
                },
                extent(dim.0, dim.1),
            );
            self.artwork_dimensions = [dim.0, dim.1];
        } else {
            self.artwork = texture(
                &self.device,
                "Empty cover",
                1,
                1,
                TextureFormat::Rgba8UnormSrgb,
                TextureUsages::COPY_DST,
            );
            self.artwork_dimensions = [1, 1];
        }
        if art.is_some() && !self.has_artwork {
            self.artwork_fade_start = Some(std::time::Instant::now());
        } else if art.is_none() {
            self.artwork_fade_start = None;
        }
        self.has_artwork = art.is_some();
        self.soft_artwork = art.map(soften);
        self.thumbs.evict(SOFT_ARTWORK);
        self.rebind_scene();
    }

    /// Lets frames come faster than the monitor refreshes, if the graphics card can.
    pub fn set_unlocked(&mut self, unlocked: bool) {
        use wgpu::PresentMode::{AutoVsync, Immediate, Mailbox};
        let mode = [Mailbox, Immediate]
            .into_iter()
            .find(|mode| unlocked && self.present_modes.contains(mode))
            .unwrap_or(AutoVsync);
        if self.config.present_mode != mode {
            self.config.present_mode = mode;
            self.configured = false;
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width == self.config.width && height == self.config.height)
        {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.reset_surface();
    }

    fn reset_surface(&mut self) {
        self.surface.configure(&self.device, &self.config);
        self.targets = Targets::new(
            &self.assets(),
            self.config.width,
            self.config.height,
            self.glass_scale,
        );
        self.configured = true;
    }

    pub fn draw(&mut self, scene: &Scene) -> DrawResult {
        self.missing_thumbs.clear();
        if !self.thumbs.has(SOFT_ARTWORK)
            && let Some(soft) = self.soft_artwork.take()
        {
            self.upload_image(SOFT_ARTWORK, &soft);
            self.soft_artwork = Some(soft);
        }
        if !self.configured {
            self.surface.configure(&self.device, &self.config);
            self.configured = true;
        }
        let surface = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
            wgpu::CurrentSurfaceTexture::Occluded => return DrawResult::Hidden,
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.reset_surface();
                return DrawResult::Deferred;
            }
            wgpu::CurrentSurfaceTexture::Timeout => return DrawResult::Deferred,
            _ => return DrawResult::SurfaceLost,
        };
        let width = self.config.width;
        let height = self.config.height;
        let scale = self.window.scale_factor() as f32;
        let screen = [
            width as f32,
            height as f32,
            self.thumbs.logical_height(),
            scale,
        ];
        let mut render = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("YT-Reflect frame"),
            });
        stage_buffer(
            &mut self.staging,
            &mut render,
            &self.screen_uniform,
            bytemuck::bytes_of(&screen),
        );
        let cfg = scene.glass_config;
        let internal_scale = cfg.render_scale_percent.clamp(50, 100);
        if self.glass_scale != internal_scale {
            self.glass_scale = internal_scale;
            self.targets = Targets::new(&self.assets(), width, height, internal_scale);
        }
        let sigma = scene
            .base_elements
            .iter()
            .chain(&scene.elements)
            .find_map(|element| match element {
                Element::Wallpaper { config, .. } => Some(config.blur.clamp(0.0, 1.0) * 8.0),
                _ => None,
            })
            .unwrap_or(0.0);
        let filter_active = self.has_wallpaper && sigma > 0.01;
        if filter_active != self.wallpaper_filter.is_some() {
            self.wallpaper_filter = filter_active.then(|| WallpaperFilter::new(&self.assets()));
            self.rebind_scene();
        }
        let tap = (0.65 + cfg.blur_radius * 0.42).clamp(0.65, 1.5);
        let blur_optics = Optics {
            lighting: [tap, sigma, 0.0, 0.0],
            ..Optics::zeroed()
        };
        let stride = self.optics_stride as usize;
        let optics_size = size_of::<Optics>();
        self.optics_upload[..optics_size].copy_from_slice(bytemuck::bytes_of(&blur_optics));
        let mut optics_end = optics_size;
        let mut clips = [None; MAX_GLASS];
        let mut lens_reach = 0.0f32;
        for (i, glass) in scene.glass.iter().take(MAX_GLASS).enumerate() {
            let (mut optics, clip) =
                glass_params(glass.style, glass.opacity, cfg, scale, width, height);
            if glass.clear && optics.legibility[0] > 0.0 {
                optics.legibility = [0.22, 0.0, 0.0, 0.0];
            }
            lens_reach = lens_reach.max(optics.optics[1].abs() * 1.5 + 3.0);
            clips[i] = match glass.clip {
                Some(limit) => {
                    let [left, top, right, bottom] =
                        clip_edges(Some(limit), scale).map(|edge| edge.round().max(0.0) as u32);
                    clip.and_then(|clip| {
                        intersection(
                            clip,
                            [
                                left,
                                top,
                                right.saturating_sub(left),
                                bottom.saturating_sub(top),
                            ],
                        )
                    })
                }
                None => clip,
            };
            let offset = stride * (i + 1);
            optics_end = offset + optics_size;
            self.optics_upload[offset..optics_end].copy_from_slice(bytemuck::bytes_of(&optics));
        }
        let mut edge_clips = [None; MAX_EDGE_BLURS];
        for (i, eb) in scene.edge_blurs.iter().take(MAX_EDGE_BLURS).enumerate() {
            let [x, y, w, h] = eb.bounds.physical(scale);
            let left = (x.floor().max(0.0) as u32).min(width);
            let top = (y.floor().max(0.0) as u32).min(height);
            let right = ((x + w).ceil().max(0.0) as u32).min(width);
            let bottom = ((y + h).ceil().max(0.0) as u32).min(height);
            let clip =
                (right > left && bottom > top).then(|| [left, top, right - left, bottom - top]);
            edge_clips[i] = clip;
            let optics = Optics {
                source: [0.0, 0.0, width as f32, height as f32],
                rect: [x, y, w, h],
                optics: [0.0, 0.0, eb.saturation, 0.0],
                tint: eb.tint,
                radii: [0.0; 4],
                lighting: [0.0; 4],
                extra: [eb.strength.clamp(0.0, 1.0), eb.ramp, 0.0, eb.direction],
                highlight_rgb: [0.0; 4],
                // Without a tint it only softens an edge of the page.
                legibility: if cfg.adaptive_contrast && eb.tint[3] > 0.0 {
                    [0.16, 0.0, 0.0, 0.0]
                } else {
                    [0.0; 4]
                },
            };
            let offset = stride * (MAX_GLASS + 1 + i);
            optics_end = offset + optics_size;
            self.optics_upload[offset..optics_end].copy_from_slice(bytemuck::bytes_of(&optics));
        }
        stage_buffer(
            &mut self.staging,
            &mut render,
            &self.optics_uniform,
            &self.optics_upload[..optics_end],
        );

        if let Some(filter) = &mut self.wallpaper_filter
            && (filter.dirty || filter.sigma != sigma)
        {
            self.targets.cache.valid = false;
            for i in 0..2 {
                full_pass(
                    &mut render,
                    &filter.views[i],
                    &self.wallpaper_passes[i],
                    &filter.groups[i],
                    &[0],
                    None,
                );
            }
            filter.sigma = sigma;
            filter.dirty = false;
        }

        self.quads.clear();
        let glyph_size = self.glyphs.size();
        let generation = self.atlas.generation;
        self.quads.push(Quad {
            bounds: [-2.0, -2.0, width as f32 + 4.0, height as f32 + 4.0],
            color: scene.background,
            uv: FULL_UV_CLIP,
            style: [0.0; 4],
            uv_clip: FULL_UV_CLIP,
            clip: NO_CLIP,
        });
        self.collect_elements(&scene.base_elements, scale);
        let base_end = self.quads.len() as u32;
        for glass in scene.glass.iter().take(MAX_GLASS) {
            if glass.shadow > 0.01 && self.quads.len() < MAX_QUADS {
                let pad = 16.0;
                let shadow_rect = Rect::new(
                    glass.bounds.x - pad,
                    glass.bounds.y - pad * 0.5 + 6.0,
                    glass.bounds.w + pad * 2.0,
                    glass.bounds.h + pad * 2.0,
                );
                let bounds = shadow_rect.physical(scale);
                let parts = if glass.opacity >= 1.0 && self.quads.len() + 4 <= MAX_QUADS {
                    visible_shadow(bounds, glass.bounds.physical(scale), glass.radius * scale)
                } else {
                    [Some(FULL_UV_CLIP), None, None, None]
                };
                self.quads
                    .extend(parts.into_iter().flatten().map(|uv_clip| Quad {
                        bounds,
                        color: [0.0, 0.0, 0.0, glass.shadow.clamp(0.0, 0.85) * glass.opacity],
                        uv: FULL_UV_CLIP,
                        style: [(glass.radius + 4.0) * scale, 7.0, pad * scale, 0.0],
                        uv_clip,
                        clip: clip_edges(glass.clip, scale),
                    }));
            }
        }
        let shadow_end = self.quads.len() as u32;
        self.collect_elements(&scene.elements, scale);
        let overlay_end = self.quads.len() as u32;
        if generation != self.atlas.generation {
            self.targets.cache.valid = false;
        }
        if glyph_size != self.glyphs.size() {
            self.rebind_scene();
        }

        stage_buffer(
            &mut self.staging,
            &mut render,
            &self.instances,
            bytemuck::cast_slice(&self.quads),
        );
        let bg = wgpu::Color {
            r: f64::from(scene.background[0]),
            g: f64::from(scene.background[1]),
            b: f64::from(scene.background[2]),
            a: 1.0,
        };
        let is_small_glass =
            |w: u32, h: u32| -> bool { self.glass_scale >= 100 || (w as u64 * h as u64) <= 20_000 };
        let has_scaled_glass = clips
            .iter()
            .flatten()
            .any(|&[_, _, w, h]| !is_small_glass(w, h));
        let full = [0, 0, width, height];
        let screen_size = [width, height];
        if !has_scaled_glass {
            self.targets.scaled = None;
        } else if self.targets.scaled.is_none() {
            self.targets.scaled = Some(ScaledGlass::new(&self.assets(), self.targets.glass_size));
            self.targets.cache.stale_glass = Some(full);
        }
        let cache = &mut self.targets.cache;
        let mut all_clips = [None; MAX_GLASS + MAX_EDGE_BLURS];
        all_clips[..MAX_GLASS].copy_from_slice(&clips);
        all_clips[MAX_GLASS..].copy_from_slice(&edge_clips);
        let base_area = cache.update_base(&self.quads[..base_end as usize], full);
        let mut panel_area = cache.update_panels(&self.optics_upload, stride, &all_clips, full);
        if let Some(region) = base_area {
            let region = if mostly_covers(region, full) {
                full
            } else {
                region
            };
            let mut pass = region_pass(&mut render, &self.targets.scene, bg, region);
            pass.set_pipeline(&self.base_rectangle_pipeline);
            pass.set_bind_group(0, &self.targets.scene_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..6, u32::from(region == full)..base_end);
        }
        if all_clips.iter().any(Option::is_some)
            && let Some(area) = cache.update_blur(tap, full)
        {
            let size = |view: &TextureView| [view.texture().width(), view.texture().height()];
            let [half, quarter, eighth, ..] = &self.targets.blur;
            let sizes = [screen_size, size(half), size(quarter), size(eighth)];
            let (regions, visible) = blur_regions(area, sizes, tap);
            for (i, target) in self.targets.blur.iter().enumerate() {
                let blur = if i < 3 {
                    &self.blur_down
                } else {
                    &self.blur_up
                };
                full_pass(
                    &mut render,
                    target,
                    blur,
                    &self.targets.blur_groups[i],
                    &[0],
                    Some(regions[i]),
                );
            }
            panel_area = union(
                panel_area,
                Some(spread(visible, screen_size, screen_size, lens_reach)),
            );
        }
        cache.stale_glass = union(cache.stale_glass, panel_area);
        if let Some(scaled) = &self.targets.scaled
            && let Some(area) = cache.stale_glass.take()
        {
            let glass_size @ [glass_w, glass_h] = self.targets.glass_size;
            let whole = [0, 0, glass_w, glass_h];
            let mut region = spread(area, screen_size, glass_size, 1.0);
            if mostly_covers(region, whole) {
                region = whole;
            }
            let mut pass =
                region_pass(&mut render, &scaled.color, wgpu::Color::TRANSPARENT, region);
            if region != whole {
                pass.set_pipeline(&self.glass_wipe);
                pass.set_bind_group(0, &self.targets.glass_group, &[0]);
                pass.draw(0..3, 0..1);
            }
            pass.set_pipeline(&self.glass_pipeline);
            for (i, clip) in clips.iter().enumerate() {
                if let Some([x, y, w, h]) = *clip
                    && !is_small_glass(w, h)
                {
                    let left = x * glass_w / width;
                    let top = y * glass_h / height;
                    let right = ((x + w) * glass_w).div_ceil(width).min(glass_w);
                    let bottom = ((y + h) * glass_h).div_ceil(height).min(glass_h);
                    let panel = [
                        left,
                        top,
                        right.saturating_sub(left),
                        bottom.saturating_sub(top),
                    ];
                    if let Some([x, y, w, h]) = intersection(panel, region) {
                        pass.set_scissor_rect(x, y, w, h);
                        pass.set_bind_group(
                            0,
                            &self.targets.glass_group,
                            &[self.optics_stride * (i as u32 + 1)],
                        );
                        pass.draw(0..3, 0..1);
                    }
                }
            }
        }
        let surface_view = surface.texture.create_view(&Default::default());
        let overlay_area = cache.update_overlay(
            &self.quads[base_end as usize..shadow_end as usize],
            &self.quads[shadow_end as usize..],
            full,
        );
        let area = union(union(base_area, panel_area), overlay_area);
        let keep = cache.keep_frame(area, full);
        if keep && self.targets.composition.is_none() {
            self.targets.composition = Some(Composition::new(&self.assets(), &self.config));
            self.targets.cache.stale_frame = Some(full);
        }
        if self.targets.cache.busy > IDLE_COPY_FRAMES {
            self.targets.composition = None;
        }
        let history = self.targets.composition.as_ref().filter(|_| keep);
        let area = if keep {
            self.targets.cache.stale_frame.take()
        } else {
            Some(full)
        };
        let covered = scene.edge_blurs.iter().zip(edge_clips).any(|(blur, clip)| {
            clip == Some(full) && blur.strength >= 1.0 && blur.direction == 0.0
        });
        if let Some(region @ [rx, ry, rw, rh]) = area {
            let target = history.map_or(&surface_view, |frame| &frame.view);
            let mut pass = region_pass(&mut render, target, bg, region);
            if !covered {
                pass.set_pipeline(&self.surface_pipeline);
                pass.set_bind_group(0, &self.targets.present_group, &[]);
                pass.draw(0..3, 0..1);
            }
            if !scene.edge_blurs.is_empty() {
                pass.set_pipeline(&self.edge_blur_pipeline);
                for (i, clip) in edge_clips.into_iter().enumerate() {
                    if let Some([x, y, w, h]) = clip.and_then(|c| intersection(c, region)) {
                        pass.set_scissor_rect(x, y, w, h);
                        pass.set_bind_group(
                            0,
                            &self.targets.glass_group,
                            &[self.optics_stride * (MAX_GLASS as u32 + 1 + i as u32)],
                        );
                        pass.draw(0..3, 0..1);
                    }
                }
                pass.set_scissor_rect(rx, ry, rw, rh);
            }
            if shadow_end > base_end {
                pass.set_pipeline(&self.rectangle_pipeline);
                pass.set_bind_group(0, &self.targets.present_group, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..6, base_end..shadow_end);
            }
            if !scene.glass.is_empty() {
                for (i, clip) in clips.iter().enumerate() {
                    if let Some(panel) = *clip
                        && let Some([x, y, w, h]) = intersection(panel, region)
                    {
                        pass.set_scissor_rect(x, y, w, h);
                        if is_small_glass(panel[2], panel[3]) {
                            pass.set_pipeline(&self.glass_direct_pipeline);
                            pass.set_bind_group(
                                0,
                                &self.targets.glass_group,
                                &[self.optics_stride * (i as u32 + 1)],
                            );
                        } else {
                            pass.set_pipeline(&self.glass_composite);
                            pass.set_bind_group(
                                0,
                                &self
                                    .targets
                                    .scaled
                                    .as_ref()
                                    .expect("scaled glass target")
                                    .composite,
                                &[self.optics_stride * (i as u32 + 1)],
                            );
                        }
                        pass.draw(0..3, 0..1);
                    }
                }
                pass.set_scissor_rect(rx, ry, rw, rh);
            }
            if overlay_end > shadow_end {
                pass.set_pipeline(&self.rectangle_pipeline);
                pass.set_bind_group(0, &self.targets.present_group, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..6, shadow_end..overlay_end);
            }
        }
        if let Some(frame) = history {
            if self.config.usage.contains(TextureUsages::COPY_DST) {
                render.copy_texture_to_texture(
                    frame.view.texture().as_image_copy(),
                    surface_view.texture().as_image_copy(),
                    extent(width, height),
                );
            } else {
                full_pass(
                    &mut render,
                    &surface_view,
                    &self.surface_pipeline,
                    &frame.group,
                    &[],
                    None,
                );
            }
        }
        self.staging.finish();
        self.queue.submit([render.finish()]);
        self.staging.recall();
        self.window.pre_present_notify();
        surface.present();
        DrawResult::Presented
    }

    fn collect_elements(&mut self, elements: &[Element], scale: f32) {
        let mut clip = NO_CLIP;
        for element in elements {
            if self.quads.len() >= MAX_QUADS {
                break;
            }
            let first = self.quads.len();
            match element {
                Element::Clip(bounds) => clip = clip_edges(*bounds, scale),
                Element::Solid {
                    bounds,
                    radius,
                    ink,
                } => self.quads.push(Quad {
                    bounds: bounds.physical(scale),
                    color: *ink,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    style: [radius * scale, 0.0, 0.0, 0.0],
                    uv_clip: FULL_UV_CLIP,
                    clip: NO_CLIP,
                }),
                Element::Border {
                    bounds,
                    radius,
                    thickness,
                    ink,
                } => self.quads.push(Quad {
                    bounds: bounds.physical(scale),
                    color: *ink,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    style: [radius * scale, 5.0, (thickness * scale).max(1.0), 0.0],
                    uv_clip: FULL_UV_CLIP,
                    clip: NO_CLIP,
                }),
                Element::Shadow {
                    bounds,
                    radius,
                    blur,
                    alpha,
                } => {
                    let expanded = Rect::new(
                        bounds.x - blur,
                        bounds.y - blur,
                        bounds.w + blur * 2.0,
                        bounds.h + blur * 2.0,
                    );
                    self.quads.push(Quad {
                        bounds: expanded.physical(scale),
                        color: [0.0, 0.0, 0.0, *alpha],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        style: [radius * scale, 7.0, blur * scale, 0.0],
                        uv_clip: FULL_UV_CLIP,
                        clip: NO_CLIP,
                    });
                }
                Element::Logo { bounds, opacity } => self.quads.push(Quad {
                    bounds: bounds.physical(scale),
                    color: [1.0, 1.0, 1.0, *opacity],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    style: [7.0 * scale, 10.0, 0.0, 0.0],
                    uv_clip: FULL_UV_CLIP,
                    clip: NO_CLIP,
                }),
                Element::Artwork {
                    bounds,
                    radius,
                    fallback,
                    opacity,
                    fade: dissolve,
                    angle,
                } => {
                    let fade = if self.has_artwork {
                        self.artwork_fade()
                    } else {
                        0.0
                    };
                    if fade < 1.0 {
                        if let Some(tex_id) = *fallback
                            && let Some(uv) = self.thumbs.uv_cover(tex_id, *bounds)
                        {
                            // Low-res thumbnail stretched over a large area: blur it in the
                            // shader so the upscaled pixels never show.
                            let blur = if bounds.w.min(bounds.h) > 520.0 {
                                uv[2].min(uv[3]) * 0.06
                            } else {
                                0.0
                            };
                            self.quads.push(Quad {
                                bounds: bounds.physical(scale),
                                color: [1.0, 1.0, 1.0, *opacity],
                                uv,
                                style: [radius * scale, 3.0, blur, *dissolve],
                                uv_clip: [uv[0], uv[1], uv[0] + uv[2], uv[1] + uv[3]],
                                clip: NO_CLIP,
                            });
                        } else if !self.has_artwork {
                            self.push_placeholder(*bounds, *radius, scale, *opacity);
                        }
                    }
                    if self.has_artwork {
                        let [w, h] = self.artwork_dimensions;
                        let wide =
                            (w as f32 / h.max(1) as f32) / (bounds.w.max(1.0) / bounds.h.max(1.0));
                        let uv = if wide > 1.0 {
                            [(1.0 - 1.0 / wide) * 0.5, 0.0, 1.0 / wide, 1.0]
                        } else {
                            [0.0, (1.0 - wide) * 0.5, 1.0, wide]
                        };
                        let eased = fade * fade * (3.0 - 2.0 * fade);
                        self.quads.push(Quad {
                            bounds: bounds.physical(scale),
                            color: [1.0, 1.0, 1.0, *opacity * eased],
                            uv,
                            style: [radius * scale, 2.0, *angle, *dissolve],
                            uv_clip: FULL_UV_CLIP,
                            clip: NO_CLIP,
                        });
                    }
                }
                Element::Wallpaper {
                    config,
                    bounds,
                    radius,
                    opacity,
                } => {
                    if self.has_wallpaper {
                        let [w, h] = self.wallpaper_dimensions;
                        let wide =
                            (w as f32 / h.max(1) as f32) / (bounds.w.max(1.0) / bounds.h.max(1.0));
                        let uv = if wide > 1.0 {
                            [(1.0 - 1.0 / wide) * 0.5, 0.0, 1.0 / wide, 1.0]
                        } else {
                            [0.0, (1.0 - wide) * 0.5, 1.0, wide]
                        };
                        self.quads.push(Quad {
                            bounds: bounds.physical(scale),
                            color: [config.vibrance, config.vignette, config.blur, *opacity],
                            uv,
                            style: [radius * scale, 9.0, 0.0, 0.0],
                            uv_clip: FULL_UV_CLIP,
                            clip: NO_CLIP,
                        });
                    }
                }
                Element::SoftArtwork {
                    bounds,
                    fallback,
                    opacity,
                } => {
                    let ready = self.thumbs.uv_cover(SOFT_ARTWORK, *bounds);
                    let fade = if ready.is_some() {
                        self.artwork_fade()
                    } else {
                        0.0
                    };
                    let thumb = fallback
                        .filter(|_| fade < 1.0)
                        .and_then(|id| self.thumbs.uv_cover(id, *bounds));
                    if thumb.is_none() && fade < 1.0 {
                        self.quads.push(Quad {
                            bounds: bounds.physical(scale),
                            color: crate::color(0x181C26, *opacity),
                            uv: FULL_UV_CLIP,
                            style: [0.0; 4],
                            uv_clip: FULL_UV_CLIP,
                            clip: NO_CLIP,
                        });
                    }
                    for (uv, alpha, blur) in [(thumb, 1.0, 0.13), (ready, fade, 0.0)] {
                        if let Some(uv) = uv {
                            self.quads.push(Quad {
                                bounds: bounds.physical(scale),
                                color: [1.0, 1.0, 1.0, *opacity * alpha],
                                uv,
                                style: [0.0, 3.0, uv[2].min(uv[3]) * blur, 0.0],
                                uv_clip: [uv[0], uv[1], uv[0] + uv[2], uv[1] + uv[3]],
                                clip: NO_CLIP,
                            });
                        }
                    }
                }
                Element::Bar {
                    from,
                    to,
                    thickness,
                    ink,
                } => {
                    let half = (thickness * scale * 0.5).max(0.5);
                    let [ax, ay, bx, by] =
                        [from[0], from[1], to[0], to[1]].map(|value| value * scale);
                    let left = ax.min(bx) - half - 1.0;
                    let top = ay.min(by) - half - 1.0;
                    self.quads.push(Quad {
                        bounds: [
                            left,
                            top,
                            ax.max(bx) + half + 1.0 - left,
                            ay.max(by) + half + 1.0 - top,
                        ],
                        color: *ink,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        style: [half, 11.0, 0.0, 0.0],
                        uv_clip: [ax - left, ay - top, bx - left, by - top],
                        clip: NO_CLIP,
                    });
                }
                Element::WavyBar { bounds, phase, ink } => self.quads.push(Quad {
                    bounds: bounds.physical(scale),
                    color: *ink,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    style: [0.0, 8.0, *phase, 3.0 * scale],
                    uv_clip: FULL_UV_CLIP,
                    clip: NO_CLIP,
                }),
                Element::Image {
                    bounds,
                    radius,
                    id,
                    opacity,
                } => {
                    if let Some(tex_id) = *id {
                        if let Some(uv) = self.thumbs.uv_cover(tex_id, *bounds) {
                            self.quads.push(Quad {
                                bounds: bounds.physical(scale),
                                color: [1.0, 1.0, 1.0, *opacity],
                                uv,
                                style: [radius * scale, 3.0, 0.0, 0.0],
                                uv_clip: [uv[0], uv[1], uv[0] + uv[2], uv[1] + uv[3]],
                                clip: NO_CLIP,
                            });
                        } else {
                            if self.missing_thumbs.len() < 48
                                && !self.missing_thumbs.contains(&tex_id)
                            {
                                self.missing_thumbs.push(tex_id);
                            }
                            self.push_placeholder(*bounds, *radius, scale, *opacity);
                        }
                    } else {
                        self.push_placeholder(*bounds, *radius, scale, *opacity);
                    }
                }
                Element::Icon { bounds, icon, ink } => self.quads.push(Quad {
                    bounds: bounds.physical(scale),
                    color: *ink,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    style: [0.0, 6.0, icon.id(), 0.0],
                    uv_clip: FULL_UV_CLIP,
                    clip: NO_CLIP,
                }),
                Element::Text {
                    x,
                    y,
                    size,
                    weight,
                    align,
                    width,
                    ink,
                    value,
                    highlight,
                    blur,
                } => {
                    let quads = &mut self.quads;
                    let blur_px = Some((*blur * scale).min(4.5))
                        .filter(|&px| px > 0.01)
                        .unwrap_or(0.0);
                    let pad = blur_pad(blur_px);
                    self.atlas.layout(
                        TextStyle {
                            x: x * scale,
                            y: y * scale,
                            size: size * scale,
                            width: width * scale,
                            weight: *weight,
                            align: *align,
                            no_ellipsis: highlight.is_some(),
                            blur: blur_px,
                            value,
                        },
                        &mut self.glyphs,
                        &self.device,
                        &self.queue,
                        |bounds, uv, start, bytes| {
                            if quads.len() >= MAX_QUADS {
                                return;
                            }
                            let progress = highlight.map_or(0.0, |(_, cutoff)| {
                                ((cutoff - start as f32) / bytes as f32).clamp(0.0, 1.0)
                            });
                            let color = if progress >= 1.0 {
                                highlight.unwrap().0
                            } else {
                                *ink
                            };
                            quads.push(Quad {
                                bounds: [
                                    bounds[0] - pad,
                                    bounds[1] - pad,
                                    bounds[2] + pad * 2.0,
                                    bounds[3] + pad * 2.0,
                                ],
                                uv,
                                color,
                                style: [0.0, 1.0, 0.0, pad],
                                uv_clip: [uv[0], uv[1], uv[0] + uv[2], uv[1] + uv[3]],
                                clip: NO_CLIP,
                            });
                            if let Some((active, _)) = highlight
                                && progress > 0.0
                                && progress < 1.0
                                && quads.len() < MAX_QUADS
                            {
                                quads.push(Quad {
                                    bounds,
                                    uv,
                                    color: *active,
                                    style: [0.0, 4.0, progress, 0.0],
                                    uv_clip: [uv[0], uv[1], uv[0] + uv[2], uv[1] + uv[3]],
                                    clip: NO_CLIP,
                                });
                            }
                        },
                    );
                }
            }
            if clip != NO_CLIP {
                for quad in &mut self.quads[first..] {
                    quad.clip = clip;
                }
            }
        }
    }

    fn push_placeholder(&mut self, bounds: Rect, radius: f32, scale: f32, opacity: f32) {
        let base_color: Color = crate::color(0x181C26, opacity);
        self.quads.push(Quad {
            bounds: bounds.physical(scale),
            color: base_color,
            uv: [0.0, 0.0, 1.0, 1.0],
            style: [radius * scale, 0.0, 0.0, 0.0],
            uv_clip: FULL_UV_CLIP,
            clip: NO_CLIP,
        });
        if self.quads.len() < MAX_QUADS && bounds.w >= 28.0 && bounds.h >= 28.0 {
            let icon_s = (bounds.w.min(bounds.h) * 0.34).clamp(14.0, 48.0);
            let icon_rect = Rect::new(
                bounds.x + (bounds.w - icon_s) * 0.5,
                bounds.y + (bounds.h - icon_s) * 0.5,
                icon_s,
                icon_s,
            );
            self.quads.push(Quad {
                bounds: icon_rect.physical(scale),
                color: crate::color(0x4A5368, 0.75 * opacity),
                uv: [0.0, 0.0, 1.0, 1.0],
                style: [0.0, 6.0, Icon::MusicNote.id(), 0.0],
                uv_clip: FULL_UV_CLIP,
                clip: NO_CLIP,
            });
        }
    }
}

fn clip_edges(bounds: Option<Rect>, scale: f32) -> [f32; 4] {
    bounds.map_or(NO_CLIP, |bounds| {
        let [x, y, w, h] = bounds.physical(scale);
        [x, y, x + w, y + h]
    })
}

fn visible_shadow(shadow: [f32; 4], panel: [f32; 4], radius: f32) -> [Option<[f32; 4]>; 4] {
    let [x, y, w, h] = panel;
    let inset = radius.min(w * 0.5).min(h * 0.5) * 0.3 + 3.0;
    if (w - inset * 2.0) * (h - inset * 2.0) < 20_000.0 || w < inset * 2.0 {
        return [Some(FULL_UV_CLIP), None, None, None];
    }
    let left = (x + inset - shadow[0]) / shadow[2];
    let right = (x + w - inset - shadow[0]) / shadow[2];
    let top = (y + inset - shadow[1]) / shadow[3];
    let bottom = (y + h - inset - shadow[1]) / shadow[3];
    [
        Some([0.0, 0.0, 1.0, top]),
        Some([0.0, top, left, bottom]),
        Some([right, top, 1.0, bottom]),
        Some([0.0, bottom, 1.0, 1.0]),
    ]
}

fn glass_params(
    glass: Glass,
    opacity: f32,
    cfg: GlassConfig,
    scale: f32,
    width: u32,
    height: u32,
) -> (Optics, Option<[u32; 4]>) {
    let [x, y, w, h] = glass.bounds.physical(scale);
    let r = (glass.radius * scale).min(w * 0.5).min(h * 0.5);
    let use_side = glass.is_side_panel && cfg.side_panel.enabled;
    let blur_r = if use_side {
        cfg.side_panel.blur_radius
    } else {
        cfg.blur_radius
    };
    let lens_h = if use_side {
        cfg.side_panel.lens_height
    } else {
        cfg.lens_height
    };
    let lens_amt = if use_side {
        cfg.side_panel.lens_amount
    } else {
        cfg.refraction
    };
    let vib = if use_side {
        cfg.side_panel.vibrancy
    } else {
        cfg.saturation
    };
    let surf_op = if use_side {
        cfg.side_panel.surface_opacity
    } else {
        cfg.transparency
    };
    let (style_refract, style_blur, style_chroma) = match cfg.style {
        GlassStyle::Liquid => (1.0, 1.0, 1.0),
        GlassStyle::Blur => (0.15, 1.25, 0.20),
        GlassStyle::Transparent => (0.45, 0.12, 0.35),
    };
    let chroma_mult = if cfg.chromatic_enabled {
        cfg.chromatic * style_chroma
    } else {
        0.0
    };
    let depth_mag = if cfg.depth_effect { 1.0 } else { 0.0 };
    let tint_alpha = (glass.tint[3] * (0.30 + surf_op * 1.45)).clamp(0.02, 0.92);
    let blur_mix = ((blur_r / 1.45) * style_blur).clamp(0.0, 1.0);
    let hl = crate::color(cfg.highlight_color, 1.0);
    let optics = Optics {
        source: [0.0, 0.0, width as f32, height as f32],
        rect: [x + w * 0.5, y + h * 0.5, w * 0.5, h * 0.5],
        optics: [
            lens_h * scale,
            glass.lens * lens_amt * style_refract * scale,
            (glass.saturation * (vib / 1.50)).clamp(0.6, 2.4),
            (glass.aberration * chroma_mult).clamp(0.0, 0.28),
        ],
        tint: [glass.tint[0], glass.tint[1], glass.tint[2], tint_alpha],
        radii: [r; 4],
        lighting: [
            cfg.antialiasing.samples() as f32,
            (glass.rim * cfg.specular * 3.0).clamp(0.0, 1.4),
            -0.55,
            -0.83,
        ],
        extra: [
            blur_mix,
            cfg.rim_thickness * scale,
            cfg.frost_grain,
            depth_mag,
        ],
        highlight_rgb: [hl[0], hl[1], hl[2], opacity],
        // Light glass carries dark text or none, so it stays bright.
        legibility: if cfg.adaptive_contrast && crate::luminance(glass.tint) < 0.5 {
            [0.15, 0.92, 0.0, 0.0]
        } else {
            [0.0; 4]
        },
    };
    let left = (x.floor().max(0.0) as u32).min(width);
    let top = (y.floor().max(0.0) as u32).min(height);
    let right = ((x + w).ceil().max(0.0) as u32).min(width);
    let bottom = ((y + h).ceil().max(0.0) as u32).min(height);
    (
        optics,
        (right > left && bottom > top).then(|| [left, top, right - left, bottom - top]),
    )
}

struct TargetAssets<'a> {
    device: &'a Device,
    scene_layout: &'a BindGroupLayout,
    glass_layout: &'a BindGroupLayout,
    glyphs: &'a Texture,
    artwork: &'a Texture,
    wallpaper: &'a Texture,
    thumbs: &'a Texture,
    empty: &'a Texture,
    logo: &'a Texture,
    sampler: &'a Sampler,
    screen: &'a Buffer,
    optics: &'a Buffer,
}

impl TargetAssets<'_> {
    fn scene_group(&self, background: &TextureView) -> BindGroup {
        let page_view = wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        };
        let glyphs = self.glyphs.create_view(&page_view);
        let artwork = self.artwork.create_view(&Default::default());
        let thumbs = self.thumbs.create_view(&page_view);
        let wallpaper = self.wallpaper.create_view(&Default::default());
        let logo = self.logo.create_view(&Default::default());
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Scene bind group"),
            layout: self.scene_layout,
            entries: &[
                entry(0, self.screen.as_entire_binding()),
                entry(1, wgpu::BindingResource::TextureView(&glyphs)),
                entry(2, wgpu::BindingResource::TextureView(&artwork)),
                entry(3, wgpu::BindingResource::Sampler(self.sampler)),
                entry(4, wgpu::BindingResource::TextureView(background)),
                entry(5, wgpu::BindingResource::TextureView(&thumbs)),
                entry(6, wgpu::BindingResource::TextureView(&wallpaper)),
                entry(7, wgpu::BindingResource::TextureView(&logo)),
            ],
        })
    }

    fn glass_group(&self, source: &TextureView, sharp: &TextureView) -> BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Glass source"),
            layout: self.glass_layout,
            entries: &[
                entry(0, wgpu::BindingResource::TextureView(source)),
                entry(1, wgpu::BindingResource::Sampler(self.sampler)),
                entry(
                    2,
                    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: self.optics,
                        offset: 0,
                        size: NonZeroU64::new(size_of::<Optics>() as u64),
                    }),
                ),
                entry(3, wgpu::BindingResource::TextureView(sharp)),
            ],
        })
    }
}

struct WallpaperFilter {
    output: Texture,
    views: [TextureView; 2],
    groups: [BindGroup; 2],
    dirty: bool,
    sigma: f32,
}

impl WallpaperFilter {
    fn new(assets: &TargetAssets<'_>) -> Self {
        let make = |name| {
            texture(
                assets.device,
                name,
                assets.wallpaper.width(),
                assets.wallpaper.height(),
                TextureFormat::Rgba8UnormSrgb,
                TextureUsages::RENDER_ATTACHMENT,
            )
        };
        let temp = make("Horizontal wallpaper blur");
        let output = make("Filtered wallpaper");
        let views = [
            temp.create_view(&Default::default()),
            output.create_view(&Default::default()),
        ];
        let empty = assets.empty.create_view(&Default::default());
        let groups = [
            assets.glass_group(&assets.wallpaper.create_view(&Default::default()), &empty),
            assets.glass_group(&views[0], &empty),
        ];
        Self {
            output,
            views,
            groups,
            dirty: true,
            sigma: 0.0,
        }
    }
}

impl Targets {
    fn new(assets: &TargetAssets<'_>, w: u32, h: u32, scale: u32) -> Self {
        let glass_w = (w * scale).div_ceil(100);
        let glass_h = (h * scale).div_ceil(100);
        let view = |label, width: u32, height: u32, fraction| {
            texture(
                assets.device,
                label,
                width.div_ceil(fraction).max(1),
                height.div_ceil(fraction).max(1),
                SCENE,
                TextureUsages::RENDER_ATTACHMENT,
            )
            .create_view(&Default::default())
        };
        let scene = view("Backdrop scene", w, h, 1);
        let half = view("Kawase half", glass_w, glass_h, 2);
        let quarter = view("Kawase quarter", glass_w, glass_h, 4);
        let eighth = view("Kawase eighth", glass_w, glass_h, 8);
        let blur = [half.clone(), quarter.clone(), eighth, quarter, half];
        let empty_view = assets.empty.create_view(&Default::default());
        let blur_groups = [
            assets.glass_group(&scene, &empty_view),
            assets.glass_group(&blur[0], &empty_view),
            assets.glass_group(&blur[1], &empty_view),
            assets.glass_group(&blur[2], &empty_view),
            assets.glass_group(&blur[3], &empty_view),
        ];
        let glass_group = assets.glass_group(&blur[4], &scene);
        let scene_group = assets.scene_group(&empty_view);
        let present_group = assets.scene_group(&scene);
        Self {
            composition: None,
            cache: FrameCache::default(),
            scene,
            scaled: None,
            glass_size: [glass_w, glass_h],
            blur,
            blur_groups,
            glass_group,
            scene_group,
            present_group,
        }
    }
}

fn extent(width: u32, height: u32) -> Extent3d {
    Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

pub(crate) fn texture(
    device: &Device,
    label: &str,
    width: u32,
    height: u32,
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    create_texture(device, label, extent(width, height), format, usage)
}

pub(crate) fn atlas_texture(
    device: &Device,
    label: &str,
    size: Extent3d,
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    let mut size = size;
    if device.adapter_info().backend == wgpu::Backend::Gl {
        size.depth_or_array_layers = size.depth_or_array_layers.max(2);
    }
    create_texture(device, label, size, format, usage)
}

fn create_texture(
    device: &Device,
    label: &str,
    size: Extent3d,
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

pub(crate) fn copy_atlas(device: &Device, queue: &Queue, from: &Texture, to: &Texture) {
    let mut copy = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Grow UI atlas"),
    });
    copy.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), from.size());
    queue.submit([copy.finish()]);
}

fn buffer(device: &Device, label: &str, size: u64, usage: BufferUsages) -> Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn stage_buffer(
    staging: &mut StagingBelt,
    encoder: &mut CommandEncoder,
    buffer: &Buffer,
    bytes: &[u8],
) {
    let size = NonZeroU64::new(bytes.len() as u64).expect("nonempty upload");
    staging
        .write_buffer(encoder, buffer, 0, size)
        .copy_from_slice(bytes);
}

fn shader(device: &Device, label: &str, code: &'static str) -> ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    })
}

fn pipeline(
    device: &Device,
    bindings: &BindGroupLayout,
    shader: &ShaderModule,
    names: (&str, &str),
    format: TextureFormat,
    blend: Option<BlendState>,
    buffers: &[VertexBufferLayout<'_>],
) -> RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(names.1),
        bind_group_layouts: &[Some(bindings)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(names.1),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(names.0),
            buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(names.1),
            targets: &[Some(ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn atlas_layout(binding: u32) -> wgpu::BindGroupLayoutEntry {
    texture_layout(binding, wgpu::TextureViewDimension::D2Array)
}

fn tex_layout(binding: u32) -> wgpu::BindGroupLayoutEntry {
    texture_layout(binding, wgpu::TextureViewDimension::D2)
}

fn texture_layout(
    binding: u32,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        count: None,
        ty: BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension,
            multisampled: false,
        },
    }
}

fn sampler_layout(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        count: None,
        ty: BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
    }
}

fn uniform_layout(
    binding: u32,
    dynamic: bool,
    size: u64,
    visibility: ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        count: None,
        ty: BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: NonZeroU64::new(size),
        },
    }
}

fn region_pass<'a>(
    encoder: &'a mut CommandEncoder,
    target: &'a TextureView,
    clear: wgpu::Color,
    region @ [x, y, w, h]: Clip,
) -> wgpu::RenderPass<'a> {
    let size = target.texture().size();
    let whole = region == [0, 0, size.width, size.height];
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("YT-Reflect surface"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: target,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: if whole {
                    LoadOp::Clear(clear)
                } else {
                    LoadOp::Load
                },
                store: StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_scissor_rect(x, y, w, h);
    pass
}

fn full_pass(
    encoder: &mut CommandEncoder,
    target: &TextureView,
    pipeline: &RenderPipeline,
    bind: &BindGroup,
    offsets: &[u32],
    region: Option<Clip>,
) {
    let size = target.texture().size();
    let region = region.unwrap_or([0, 0, size.width, size.height]);
    let mut pass = region_pass(encoder, target, wgpu::Color::BLACK, region);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind, offsets);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    fn quad(bounds: [f32; 4]) -> super::Quad {
        super::Quad {
            bounds,
            ..bytemuck::Zeroable::zeroed()
        }
    }

    #[test]
    fn refresh_blur_after_a_frame_without_glass() {
        let mut cache = super::FrameCache::default();
        let full = [0, 0, 100, 80];
        let a = quad([10.0, 10.0, 5.0, 5.0]);
        let b = quad([40.0, 10.0, 5.0, 5.0]);
        assert_eq!(cache.update_base(&[a], full), Some(full));
        assert_eq!(cache.update_blur(0.9, full), Some(full));
        assert_eq!(cache.update_base(&[a], full), None);
        assert_eq!(cache.update_blur(0.9, full), None);
        assert_eq!(cache.update_blur(1.2, full), Some(full));
        assert!(cache.update_base(&[b], full).is_some());
        assert_eq!(cache.update_base(&[b], full), None);
        assert_eq!(cache.update_blur(1.2, full), Some([9, 9, 37, 7]));
        cache.valid = false;
        assert_eq!(cache.update_base(&[b], full), Some(full));
    }

    #[test]
    fn moving_quads_damage_both_positions() {
        use super::*;
        let full = [0, 0, 100, 80];
        let a = quad([-1.0, 2.5, 5.0, 4.0]);
        let b = quad([80.0, 20.0, 9.0, 9.0]);
        let c = quad([50.0, 50.0, 4.0, 4.0]);
        assert_eq!(damage(&[a], &[a], full), None);
        assert_eq!(damage(&[a], &[b], full), Some([0, 1, 90, 29]));
        assert_eq!(damage(&[a, b], &[a, c, b], full), Some([49, 49, 6, 6]));
        assert_eq!(damage(&[a, c, b], &[a, b], full), Some([49, 49, 6, 6]));
        assert_eq!(damage(&[a, a], &[a], full), Some([0, 1, 5, 7]));
        assert_eq!(intersection([0, 0, 20, 20], [20, 0, 4, 20]), None);
        assert_eq!(
            intersection([0, 0, 20, 20], [10, 10, 20, 20]),
            Some([10, 10, 10, 10])
        );
        assert_eq!(
            union(Some([4, 5, 2, 2]), Some([9, 1, 1, 1])),
            Some([4, 1, 6, 6])
        );
    }

    #[test]
    fn shadows_only_skip_the_opaque_body_of_a_panel() {
        use super::*;
        let shadow = [84.0, 98.0, 632.0, 432.0];
        let parts = visible_shadow(shadow, [100.0, 100.0, 600.0, 400.0], 40.0);
        let [top, left, right, bottom] = parts.map(Option::unwrap);
        assert_eq!([top[3], left[3]], [left[1], bottom[1]]);
        assert_eq!([left[1], left[3]], [right[1], right[3]]);
        assert!((left[2] * shadow[2] + shadow[0] - 115.0).abs() < 0.01);
        assert!((right[0] * shadow[2] + shadow[0] - 685.0).abs() < 0.01);
        let small = visible_shadow([0.0, 0.0, 68.0, 68.0], [16.0, 2.0, 36.0, 36.0], 18.0);
        assert_eq!(small, [Some(FULL_UV_CLIP), None, None, None]);
    }

    #[test]
    fn only_changed_panels_are_damaged() {
        use super::*;
        let full = [0, 0, 100, 80];
        let stride = size_of::<Optics>();
        let mut optics = vec![0; stride * 3];
        let clips = [Some([10, 10, 10, 10]), Some([60, 40, 10, 10])];
        let mut cache = FrameCache::default();
        assert!(cache.update_panels(&optics, stride, &clips, full).is_some());
        assert_eq!(cache.update_panels(&optics, stride, &clips, full), None);
        optics[stride * 2] = 1;
        let [x, y, w, h] = cache.update_panels(&optics, stride, &clips, full).unwrap();
        assert!(x > 50 && x < 57 && y > 30 && w < 22 && h < 22);
        let area = cache.update_panels(&optics, stride, &[clips[0], None], full);
        assert!(area.is_some_and(|[x, ..]| x > 50));
    }

    #[test]
    fn continuous_full_frames_skip_the_retained_copy() {
        let mut cache = super::FrameCache::default();
        let full = [0, 0, 100, 80];
        assert!(cache.keep_frame(Some(full), full));
        assert!(!cache.keep_frame(Some(full), full));
        assert!(!cache.keep_frame(Some(full), full));
        assert!(cache.keep_frame(Some([0, 0, 5, 5]), full));
        assert_eq!(cache.stale_frame, Some(full));
    }

    #[test]
    fn blur_regions_grow_with_every_stage() {
        use super::*;
        let sizes = [[1280, 820], [480, 308], [240, 154], [120, 77]];
        let area = [600, 400, 10, 10];
        let ([large, small, last, ..], visible) = blur_regions(area, sizes, 1.5);
        let contains = |outer: Clip, inner: Clip| intersection(outer, inner) == Some(inner);
        assert!(contains(visible, area));
        assert!(contains(small, spread(last, sizes[3], sizes[2], 2.5)));
        assert!(contains(large, spread(small, sizes[2], sizes[1], 2.5)));
        let full = [0, 0, 1280, 820];
        let (regions, visible) = blur_regions(full, sizes, 1.5);
        assert_eq!(visible, full);
        assert_eq!(regions[2], [0, 0, 120, 77]);
        assert_eq!(regions[4], [0, 0, 480, 308]);
    }

    #[test]
    fn virtual_thumbnail_coordinates_select_the_uploaded_page() {
        use super::*;
        let columns = THUMB_GRID / PAGE_CELLS;
        for i in 0..THUMB_SLOTS as u32 {
            let (page, x) = thumbnail_origin(i);
            let u = (i % THUMB_GRID * THUMB_CELL + 1) as f32 / THUMB_ATLAS as f32;
            let v = (i / THUMB_GRID * THUMB_CELL + 1) as f32 / THUMB_ATLAS as f32;
            let col = u * columns as f32;
            let row = v * THUMB_GRID as f32;
            assert_eq!(page, row.floor() as u32 * columns + col.floor() as u32);
            assert_eq!(x, (col.fract() * (THUMB_CELL * PAGE_CELLS) as f32) as u32);
            assert!(x + THUMB_INNER < PAGE_CELLS * THUMB_CELL);
        }
    }

    #[test]
    fn shaders_parse_and_validate() {
        for source in [include_str!("scene.wgsl"), include_str!("glass.wgsl")] {
            let module = naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|err| panic!("{}", err.emit_to_string(source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap();
        }
    }
}
