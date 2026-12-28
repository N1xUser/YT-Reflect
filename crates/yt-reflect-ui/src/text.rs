use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fontdue::{FontSettings, LazyFont, Metrics};

use crate::{TextAlign, TextWeight};

pub const ATLAS: u32 = 4096;
pub const PAGE: u32 = 2048;
const MAX_PAGES: u32 = (ATLAS / PAGE) * (ATLAS / PAGE);

#[cfg(target_os = "windows")]
pub struct FontData {
    mapping: memmap2::Mmap,
    _file: std::fs::File,
}

#[cfg(target_os = "windows")]
impl std::ops::Deref for FontData {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.mapping
    }
}

#[cfg(not(target_os = "windows"))]
type FontData = Vec<u8>;

pub type Font = LazyFont<FontData>;

struct Glyph {
    metrics: Metrics,
    uv: [f32; 4],
}

pub struct TextAtlas {
    pub generation: u64,
    bold: Arc<Font>,
    regular: Arc<Font>,
    fallback_paths: Vec<PathBuf>,
    fallbacks: Vec<Option<Font>>,
    fallback_by_char: HashMap<char, Option<usize>>,
    glyphs: HashMap<(char, u16, u8, u32), Glyph>,
    page: u32,
    x: u32,
    y: u32,
    row: u32,
}

fn blur_taps(len: usize, sigma: f32, pad: usize) -> Vec<Vec<(usize, f32)>> {
    let radius = (sigma * 2.5).ceil() as i32;
    let k = -0.5 / (sigma * sigma);
    let smooth = |x: f32| {
        let t = (x + 0.5).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let end = len as f32;
    let mut taps = vec![Vec::new(); len + pad * 2];
    for (i, taps) in taps.iter_mut().enumerate() {
        let mut total = 0.0;
        for x in (-radius..=radius).step_by(2) {
            let x = x as f32;
            let a = (x * x * k).exp();
            let b = if (x as i32) < radius {
                ((x + 1.0) * (x + 1.0) * k).exp()
            } else {
                0.0
            };
            total += a + b;
            let at = i as f32 + 0.5 - pad as f32 + x + b / (a + b);
            let weight = (a + b) * smooth(at) * (1.0 - smooth(at - end));
            if weight > 0.0 {
                let texel = at.clamp(0.5, end - 0.5) - 0.5;
                let first = texel as usize;
                let blend = (texel.fract() * 256.0).round() / 256.0;
                taps.push((first, weight * (1.0 - blend)));
                taps.push(((first + 1).min(len - 1), weight * blend));
            }
        }
        for tap in taps {
            tap.1 /= total;
        }
    }
    taps
}

fn blur_glyph(bitmap: &[u8], width: usize, height: usize, blur: f32) -> (Vec<u8>, u32, u32) {
    let pad = blur_pad(blur) as usize;
    let columns = blur_taps(width, blur.max(0.5), pad);
    let rows = blur_taps(height, blur.max(0.5), pad);
    let mut lines = Vec::with_capacity(columns.len() * height);
    for line in bitmap.chunks_exact(width) {
        lines.extend(columns.iter().map(|taps| {
            taps.iter()
                .map(|&(i, weight)| f32::from(line[i]) * weight)
                .sum::<f32>()
        }));
    }
    let stride = columns.len();
    let mut out = vec![0; stride * 2 * rows.len()];
    for (line, taps) in out.chunks_exact_mut(stride * 2).zip(&rows) {
        let (high, low) = line.split_at_mut(stride);
        for x in 0..stride {
            let ink: f32 = taps
                .iter()
                .map(|&(i, weight)| lines[i * stride + x] * weight)
                .sum();
            [high[x], low[x]] = ((ink * 256.0).round() as u16).to_be_bytes();
        }
    }
    (out, stride as u32 * 2, rows.len() as u32)
}

pub fn blur_pad(blur: f32) -> f32 {
    (blur * 2.5).ceil()
}

impl TextAtlas {
    pub fn load() -> Result<Self, String> {
        let (bold, regular) = load_fonts()?;
        let fallback_paths = collect_fallback_font_paths();
        let fallbacks = std::iter::repeat_with(|| None)
            .take(fallback_paths.len())
            .collect();
        Ok(Self {
            bold,
            regular,
            fallback_paths,
            fallbacks,
            fallback_by_char: HashMap::new(),
            glyphs: HashMap::new(),
            generation: 0,
            page: 0,
            x: 1,
            y: 1,
            row: 0,
        })
    }

    fn font(&self, weight: TextWeight) -> &Font {
        match weight {
            TextWeight::Bold => &self.bold,
            TextWeight::Regular => &self.regular,
        }
    }

    fn weight_key(weight: TextWeight) -> u8 {
        match weight {
            TextWeight::Bold => 1,
            TextWeight::Regular => 0,
        }
    }

    fn ensure_fallback_for(&mut self, ch: char, weight: TextWeight) -> Option<usize> {
        let primary = self.font(weight);
        if primary.lookup_glyph_index(ch) != 0 {
            return None;
        }
        if let Some(&cached) = self.fallback_by_char.get(&ch) {
            return cached;
        }
        let found = self.find_fallback(ch);
        self.fallback_by_char.insert(ch, found);
        found
    }

    fn find_fallback(&mut self, ch: char) -> Option<usize> {
        for i in 0..self.fallbacks.len() {
            if let Some(font) = &self.fallbacks[i]
                && font.lookup_glyph_index(ch) != 0
            {
                return Some(i);
            }
        }
        for i in 0..self.fallback_paths.len() {
            if self.fallbacks[i].is_some() {
                continue;
            }
            if let Some(font) = self.fallback_paths.get(i).and_then(|path| open_font(path)) {
                let has = font.lookup_glyph_index(ch) != 0;
                self.fallbacks[i] = Some(font);
                if has {
                    return Some(i);
                }
            } else {
                self.fallback_paths[i] = PathBuf::new();
            }
        }
        None
    }

    fn add_glyph(
        &mut self,
        character: char,
        size: u16,
        style: &TextStyle<'_>,
        texture: &mut wgpu::Texture,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<()> {
        let TextStyle { weight, blur, .. } = *style;
        let fb = self.ensure_fallback_for(character, weight);
        let (metrics, mut bitmap) = match fb {
            Some(idx) => self.fallbacks[idx]
                .as_ref()
                .unwrap()
                .rasterize(character, f32::from(size)),
            None => self.font(weight).rasterize(character, f32::from(size)),
        };
        let (mut w, mut h) = (metrics.width as u32, metrics.height as u32);
        if blur > 0.0 && w > 0 && h > 0 {
            (bitmap, w, h) = blur_glyph(&bitmap, metrics.width, metrics.height, blur);
        }
        if w + 6 >= PAGE || h + 6 >= PAGE {
            return None;
        }
        if self.x + w + 4 >= PAGE {
            self.x = 2;
            self.y += self.row + 4;
            self.row = 0;
        }
        if self.y + h + 4 >= PAGE {
            self.page += 1;
            if self.page == MAX_PAGES {
                self.generation = self.generation.wrapping_add(1);
                self.glyphs.clear();
                self.page = 0;
            }
            self.x = 2;
            self.y = 2;
            self.row = 0;
        }
        let needed = self.y + h + 4;
        if needed > texture.height() || self.page >= texture.depth_or_array_layers() {
            let next = crate::gpu::atlas_texture(
                device,
                "Glyph atlas",
                wgpu::Extent3d {
                    width: PAGE,
                    height: if self.page == 0 {
                        needed.next_power_of_two()
                    } else {
                        PAGE
                    },
                    depth_or_array_layers: self.page + 1,
                },
                wgpu::TextureFormat::R8Unorm,
                wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            );
            crate::gpu::copy_atlas(device, queue, texture, &next);
            *texture = next;
        }
        let uv = [
            self.x as f32 / ATLAS as f32,
            (self.page * PAGE + self.y) as f32 / ATLAS as f32,
            if blur > 0.0 { w / 2 } else { w } as f32 / ATLAS as f32,
            h as f32 / ATLAS as f32,
        ];
        if w > 0 && h > 0 {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: self.x,
                        y: self.y,
                        z: self.page,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &bitmap,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            self.x += w + 4;
            self.row = self.row.max(h);
        }
        self.glyphs.insert(
            (character, size, Self::weight_key(weight), blur.to_bits()),
            Glyph { metrics, uv },
        );
        Some(())
    }

    fn resolve_char(&self, ch: char, weight: TextWeight) -> char {
        let font = self.font(weight);
        if font.lookup_glyph_index(ch) != 0 {
            return ch;
        }
        let mapped = normalize_styled_char(ch);
        if mapped != ch && font.lookup_glyph_index(mapped) != 0 {
            mapped
        } else {
            ch
        }
    }

    fn measure_raw(&mut self, text: &str, size: u16, weight: TextWeight) -> f32 {
        let size_f = f32::from(size);
        let mut width = 0.0;
        let mut previous = None;
        for raw_ch in text.chars() {
            let ch = self.resolve_char(raw_ch, weight);
            let fallback = self.ensure_fallback_for(ch, weight);
            let font = fallback
                .and_then(|index| self.fallbacks[index].as_ref())
                .unwrap_or_else(|| self.font(weight));
            let kern = previous
                .and_then(|p| font.horizontal_kern(p, ch, size_f))
                .unwrap_or(0.0);
            width += kern + font.advance_width(ch, size_f);
            previous = Some(ch);
        }
        width
    }

    pub fn layout(
        &mut self,
        style: TextStyle<'_>,
        texture: &mut wgpu::Texture,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut glyph_quad: impl FnMut([f32; 4], [f32; 4], usize, usize),
    ) {
        if style.value.is_empty() || style.width <= 1.0 {
            return;
        }
        let size = style.size.round().clamp(8.0, 112.0) as u16;
        let wk = Self::weight_key(style.weight);
        let key = |ch| (ch, size, wk, style.blur.to_bits());
        let baseline = (style.y + f32::from(size) * 0.86).round();
        let total = self.measure_raw(style.value, size, style.weight);
        let truncated = total > style.width && !style.no_ellipsis;
        let ellipsis_w = if truncated {
            self.measure_raw("...", size, style.weight)
        } else {
            0.0
        };
        let draw_width = total.min(style.width);
        let start_x = match style.align {
            TextAlign::Left => style.x.round(),
            TextAlign::Center => (style.x + ((style.width - draw_width) * 0.5).max(0.0)).round(),
            TextAlign::Right => (style.x + (style.width - draw_width).max(0.0)).round(),
        };
        let limit_x = start_x + (style.width - ellipsis_w).max(0.0);
        let mut x = start_x;
        let mut previous = None;
        let mut cut = false;
        for (byte, raw_ch) in style.value.char_indices() {
            let ch = self.resolve_char(raw_ch, style.weight);
            if !self.glyphs.contains_key(&key(ch))
                && self
                    .add_glyph(ch, size, &style, texture, device, queue)
                    .is_none()
            {
                break;
            }
            let glyph = &self.glyphs[&key(ch)];
            let kern = previous
                .and_then(|p| self.font(style.weight).horizontal_kern(p, ch, size as f32))
                .unwrap_or(0.0);
            let m = glyph.metrics;
            if x + kern + m.advance_width > limit_x {
                cut = truncated;
                break;
            }
            x += kern;
            if m.width > 0 && m.height > 0 {
                glyph_quad(
                    [
                        (x + m.xmin as f32).round(),
                        (baseline - m.ymin as f32 - m.height as f32).round(),
                        m.width as f32,
                        m.height as f32,
                    ],
                    glyph.uv,
                    byte,
                    ch.len_utf8(),
                );
            }
            x += m.advance_width;
            previous = Some(ch);
        }
        if cut {
            for ch in "...".chars() {
                if !self.glyphs.contains_key(&key(ch))
                    && self
                        .add_glyph(ch, size, &style, texture, device, queue)
                        .is_none()
                {
                    break;
                }
                let glyph = &self.glyphs[&key(ch)];
                let m = glyph.metrics;
                if x + m.advance_width > start_x + style.width + 1.0 {
                    break;
                }
                if m.width > 0 && m.height > 0 {
                    glyph_quad(
                        [
                            (x + m.xmin as f32).round(),
                            (baseline - m.ymin as f32 - m.height as f32).round(),
                            m.width as f32,
                            m.height as f32,
                        ],
                        glyph.uv,
                        style.value.len(),
                        1,
                    );
                }
                x += m.advance_width;
            }
        }
    }
}

pub fn text_width(text: &str, size: f32, weight: TextWeight) -> f32 {
    static FONTS: std::sync::OnceLock<Option<(Arc<Font>, Arc<Font>)>> = std::sync::OnceLock::new();
    let Some((bold, regular)) = FONTS.get_or_init(|| load_fonts().ok()) else {
        return text.chars().count() as f32 * size * 0.6;
    };
    let font = match weight {
        TextWeight::Bold => bold,
        TextWeight::Regular => regular,
    };
    text.chars()
        .map(|ch| {
            if font.lookup_glyph_index(ch) == 0 {
                size * 1.35
            } else {
                font.advance_width(ch, size)
            }
        })
        .sum()
}

pub struct TextStyle<'a> {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub width: f32,
    pub weight: TextWeight,
    pub align: TextAlign,
    pub no_ellipsis: bool,
    pub blur: f32,
    pub value: &'a str,
}

#[cfg(target_os = "windows")]
fn font_data(path: &Path) -> std::io::Result<FontData> {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_SHARE_READ: u32 = 0x1;
    const FILE_SHARE_DELETE: u32 = 0x4;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
        .open(path)?;
    let mapping = unsafe { memmap2::Mmap::map(&file)? };
    Ok(FontData {
        mapping,
        _file: file,
    })
}

#[cfg(not(target_os = "windows"))]
fn font_data(path: &Path) -> std::io::Result<FontData> {
    std::fs::read(path)
}

fn open_font(path: &Path) -> Option<Font> {
    Font::from_bytes(font_data(path).ok()?, FontSettings::default()).ok()
}

fn font_paths() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut bold_paths = Vec::new();
    let mut regular_paths = Vec::new();
    if let Some(root) = std::env::var_os("WINDIR") {
        let fonts = PathBuf::from(root).join("Fonts");
        bold_paths.push(fonts.join("segoeuib.ttf"));
        bold_paths.push(fonts.join("seguisb.ttf"));
        bold_paths.push(fonts.join("arialbd.ttf"));
        regular_paths.push(fonts.join("seguisb.ttf"));
        regular_paths.push(fonts.join("segoeui.ttf"));
        regular_paths.push(fonts.join("arial.ttf"));
    }
    bold_paths.extend([
        PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"),
        PathBuf::from("/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf"),
        PathBuf::from("/usr/share/fonts/TTF/DejaVuSans-Bold.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/liberation2/LiberationSans-Bold.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"),
        PathBuf::from("/usr/share/fonts/noto/NotoSans-Bold.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/roboto/unhinted/RobotoTTF/Roboto-Bold.ttf"),
        PathBuf::from("/System/Library/Fonts/SFNS.ttf"),
    ]);
    regular_paths.extend([
        PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        PathBuf::from("/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf"),
        PathBuf::from("/usr/share/fonts/TTF/DejaVuSans.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/noto/NotoSans-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/roboto/unhinted/RobotoTTF/Roboto-Regular.ttf"),
    ]);
    (bold_paths, regular_paths)
}

fn load_fonts() -> Result<(Arc<Font>, Arc<Font>), String> {
    let (bold_paths, regular_paths) = font_paths();
    let bold = bold_paths
        .iter()
        .find_map(|path| open_font(path))
        .map(Arc::new);
    let regular = regular_paths
        .iter()
        .find_map(|path| open_font(path))
        .map(Arc::new);
    match (bold, regular) {
        (Some(b), Some(r)) => Ok((b, r)),
        (Some(b), None) => Ok((Arc::clone(&b), b)),
        (None, Some(r)) => Ok((Arc::clone(&r), r)),
        (None, None) => Err(no_fonts()),
    }
}

pub fn load_font() -> Result<Font, String> {
    let (bold, regular) = font_paths();
    bold.iter()
        .chain(&regular)
        .find_map(|path| open_font(path))
        .ok_or_else(no_fonts)
}

fn no_fonts() -> String {
    "No supported system font found (Segoe UI, Roboto, DejaVu Sans, Liberation Sans or Noto Sans)"
        .into()
}

fn collect_fallback_font_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    #[cfg(target_os = "windows")]
    if let Some(root) = std::env::var_os("WINDIR") {
        let fonts = PathBuf::from(root).join("Fonts");
        for name in [
            "malgunbd.ttf",
            "malgun.ttf",
            "YuGothB.ttc",
            "YuGothM.ttc",
            "msyhbd.ttc",
            "msyh.ttc",
            "seguisym.ttf",
            "seguiemj.ttf",
            "Nirmala.ttc",
            "LeelawUI.ttf",
            "tahoma.ttf",
            "arial.ttf",
            "ARIALUNI.TTF",
            "simsun.ttc",
        ] {
            let p = fonts.join(name);
            if p.exists() {
                paths.push(p);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    for p in [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ] {
        let pb = PathBuf::from(p);
        if pb.exists() {
            paths.push(pb);
        }
    }
    paths
}

fn normalize_styled_char(ch: char) -> char {
    let cp = ch as u32;
    let upper_ranges: [u32; 13] = [
        0x1D400, 0x1D434, 0x1D468, 0x1D49C, 0x1D4D0, 0x1D504, 0x1D538, 0x1D56C, 0x1D5A0, 0x1D5D4,
        0x1D608, 0x1D63C, 0x1D670,
    ];
    for start in upper_ranges {
        if cp >= start && cp < start + 26 {
            return char::from(b'A' + (cp - start) as u8);
        }
        let lower = start + 26;
        if cp >= lower && cp < lower + 26 {
            return char::from(b'a' + (cp - lower) as u8);
        }
    }
    let digit_ranges: [u32; 5] = [0x1D7CE, 0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6];
    for start in digit_ranges {
        if cp >= start && cp < start + 10 {
            return char::from(b'0' + (cp - start) as u8);
        }
    }
    if (0xFF01..=0xFF5E).contains(&cp) {
        return char::from((cp - 0xFF01 + 0x21) as u8);
    }
    match cp {
        0x2102 => 'C',
        0x210A => 'g',
        0x210B..=0x210D => 'H',
        0x210E => 'h',
        0x2110 | 0x2111 => 'I',
        0x2112 => 'L',
        0x2115 => 'N',
        0x2119 => 'P',
        0x211A => 'Q',
        0x211B..=0x211D => 'R',
        0x2124 => 'Z',
        0x2128 => 'Z',
        0x212C => 'B',
        0x212D => 'C',
        0x212F => 'e',
        0x2130 => 'E',
        0x2131 => 'F',
        0x2133 => 'M',
        0x2134 => 'o',
        0x3000 => ' ',
        _ => ch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blurred_masks_stay_symmetric_and_keep_solid_interiors() {
        let blur = 1.44;
        let pad = blur_pad(blur) as usize;
        let (mask, w, h) = blur_glyph(&[255; 21 * 17], 21, 17, blur);
        assert_eq!([w as usize, h as usize], [42 + pad * 4, 17 + pad * 2]);
        let row = w as usize;
        let w = w / 2;
        let at = |x: usize, y: usize| i32::from(mask[y * row + x]);
        assert_eq!(at(w as usize / 2, h as usize / 2), 255);
        for y in 0..h as usize {
            for x in 0..w as usize {
                let mirrored = at(w as usize - 1 - x, y);
                assert!((at(x, y) - mirrored).abs() <= 12);
            }
        }
        assert!(at(0, h as usize / 2) < at(pad, h as usize / 2));
        for (w, h) in [(1, 1), (1, 9), (2, 1)] {
            let (mask, a, b) = blur_glyph(&vec![90; w * h], w, h, 0.45);
            assert_eq!(mask.len(), (a * b) as usize);
        }
    }

    #[test]
    fn lazy_outlines_match_eager_rasterization() {
        let (bold, regular) = font_paths();
        let fallback = collect_fallback_font_paths();
        let primary = bold
            .iter()
            .chain(&regular)
            .find(|path| path.is_file())
            .expect("system primary font");
        let mut paths = vec![primary];
        for alternatives in [
            &["YuGothB.ttc", "NotoSansCJK-Bold.ttc"][..],
            &["malgun.ttf", "NotoSansCJK-Regular.ttc"],
            &["seguiemj.ttf", "NotoSansSymbols2-Regular.ttf"],
            &["Nirmala.ttc", "NotoSansDevanagari-Regular.ttf"],
        ] {
            if let Some(path) = fallback.iter().find(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| alternatives.contains(&name))
            }) {
                paths.push(path);
            }
        }
        for path in paths {
            let bytes = std::fs::read(path).expect("system font data");
            let settings = FontSettings::default();
            let eager = fontdue::Font::from_bytes(bytes.as_slice(), settings).expect("eager font");
            let lazy = open_font(path).expect("lazy font");
            for ch in "AVñfiあ観한글显مَह\u{1f642}♫\u{10ffff}".chars() {
                assert_eq!(lazy.lookup_glyph_index(ch), eager.lookup_glyph_index(ch));
                for px in [9.0, 16.0, 33.0, 112.0] {
                    assert_eq!(
                        lazy.rasterize(ch, px),
                        eager.rasterize(ch, px),
                        "{path:?} {ch}"
                    );
                    assert_eq!(
                        lazy.advance_width(ch, px),
                        eager.metrics(ch, px).advance_width
                    );
                    assert_eq!(
                        lazy.horizontal_kern('A', ch, px),
                        eager.horizontal_kern('A', ch, px)
                    );
                }
            }
        }
    }
}
