use std::num::NonZeroU32;
use std::sync::Arc;

use winit::window::Window;

use crate::text::Font;
use crate::{Color, Element, Scene, TextAlign};

pub struct Bootstrap {
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    window: Arc<Window>,
    size: [u32; 2],
    font: Option<Font>,
    logo: crate::ArtworkPixels,
}

impl Bootstrap {
    pub fn new(window: Arc<Window>) -> Result<Self, String> {
        let context =
            softbuffer::Context::new(Arc::clone(&window)).map_err(|err| err.to_string())?;
        let surface = softbuffer::Surface::new(&context, Arc::clone(&window))
            .map_err(|err| err.to_string())?;
        let font = crate::text::load_font().ok();
        Ok(Self {
            surface,
            window,
            font,
            logo: crate::app_logo(),
            size: [0; 2],
        })
    }

    pub fn draw(&mut self, scene: &Scene) -> Result<(), String> {
        let size = self.window.inner_size();
        let Some(width) = NonZeroU32::new(size.width) else {
            return Ok(());
        };
        let Some(height) = NonZeroU32::new(size.height) else {
            return Ok(());
        };
        if self.size != [size.width, size.height] {
            self.surface
                .resize(width, height)
                .map_err(|err| err.to_string())?;
            self.size = [size.width, size.height];
        }
        let mut buffer = self.surface.buffer_mut().map_err(|err| err.to_string())?;
        buffer.fill(display_rgb(scene.background));
        let mut canvas = Raster {
            pixels: &mut buffer,
            width: size.width as usize,
            height: size.height as usize,
            scale: self.window.scale_factor() as f32,
            logo: &self.logo,
        };
        canvas.elements(self.font.as_ref(), &scene.base_elements);
        for panel in &scene.glass {
            let mut tint = panel.tint;
            tint[3] *= panel.opacity;
            canvas.rect(panel.bounds, panel.radius, tint);
        }
        canvas.elements(self.font.as_ref(), &scene.elements);
        self.window.pre_present_notify();
        buffer.present().map_err(|err| err.to_string())
    }
}

struct Raster<'a> {
    pixels: &'a mut [u32],
    width: usize,
    height: usize,
    scale: f32,
    logo: &'a crate::ArtworkPixels,
}

impl Raster<'_> {
    fn elements(&mut self, font: Option<&Font>, items: &[Element]) {
        for item in items {
            match item {
                Element::Solid {
                    bounds,
                    radius,
                    ink,
                } => self.rect(*bounds, *radius, *ink),
                Element::Border {
                    bounds,
                    radius,
                    ink,
                    ..
                } => self.rect(*bounds, *radius, [ink[0], ink[1], ink[2], ink[3] * 0.25]),
                Element::Clip(_) | Element::Shadow { .. } | Element::Bar { .. } => {}
                Element::Logo { bounds, opacity } => self.draw_logo(*bounds, *opacity),
                Element::Artwork {
                    bounds,
                    radius,
                    opacity,
                    ..
                }
                | Element::Wallpaper {
                    bounds,
                    radius,
                    opacity,
                    ..
                }
                | Element::Image {
                    bounds,
                    radius,
                    opacity,
                    ..
                } => self.rect(*bounds, *radius, crate::color(0x1F2430, *opacity)),
                Element::SoftArtwork {
                    bounds, opacity, ..
                } => self.rect(*bounds, 0.0, crate::color(0x1F2430, *opacity)),
                Element::WavyBar { bounds, ink, .. } => {
                    self.rect(
                        crate::Rect::new(bounds.x, bounds.y + bounds.h * 0.5 - 1.5, bounds.w, 3.0),
                        1.5,
                        *ink,
                    );
                }
                Element::Icon { bounds, ink, .. } => {
                    let inset = bounds.inset(bounds.w.min(bounds.h) * 0.28);
                    self.rect(inset, inset.w * 0.5, *ink);
                }
                Element::Text {
                    x,
                    y,
                    size,
                    ink,
                    value,
                    width,
                    align,
                    ..
                } => {
                    if let Some(font) = font {
                        self.text(font, *ink, value, [*x, *y, *size, *width], *align);
                    }
                }
            }
        }
    }

    fn draw_logo(&mut self, bounds: crate::Rect, opacity: f32) {
        let [x, y, w, h] = bounds.physical(self.scale);
        let (w, h) = (w.round() as usize, h.round() as usize);
        let rgba = &self.logo.rgba;
        for dy in 0..h.min(self.height.saturating_sub(y as usize)) {
            for dx in 0..w.min(self.width.saturating_sub(x as usize)) {
                let [r, g, b, a] = rgba
                    .get_pixel(
                        (dx * rgba.width() as usize / w) as u32,
                        (dy * rgba.height() as usize / h) as u32,
                    )
                    .0;
                let pixel = &mut self.pixels[(y as usize + dy) * self.width + x as usize + dx];
                let rgb = u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
                *pixel = blend(*pixel, rgb, (f32::from(a) * opacity) as u32);
            }
        }
    }

    fn rect(&mut self, bounds: crate::Rect, radius: f32, ink: Color) {
        let [x, y, w, h] = bounds.physical(self.scale);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let r = (radius * self.scale).min(w * 0.5).min(h * 0.5);
        let a = (ink[3] * 255.0).round() as u32;
        if a == 0 {
            return;
        }
        let rgb = display_rgb(ink);
        let y_start = (y.max(0.0) as usize).min(self.height);
        let y_end = ((y + h).ceil().max(0.0) as usize).min(self.height);
        for row in y_start..y_end {
            let local = row as f32 + 0.5 - y;
            let dy = (r - local).max(local - (h - r)).max(0.0).min(r);
            let inset = r - (r * r - dy * dy).sqrt();
            let start = ((x + inset).ceil().max(0.0) as usize).min(self.width);
            let end = ((x + w - inset).ceil().max(0.0) as usize)
                .min(self.width)
                .max(start);
            let span = &mut self.pixels[row * self.width + start..row * self.width + end];
            if a == 255 {
                span.fill(rgb);
            } else {
                for pixel in span {
                    *pixel = blend(*pixel, rgb, a);
                }
            }
        }
    }

    fn text(&mut self, font: &Font, ink: Color, value: &str, style: [f32; 4], align: TextAlign) {
        let [x, y, size, width] = style.map(|v| v * self.scale);
        let size = size.round().clamp(8.0, 112.0);
        let baseline = y + size * 0.86;
        let line_w: f32 = value
            .chars()
            .map(|ch| font.rasterize(ch, size).0.advance_width)
            .sum::<f32>()
            .min(width);
        let mut cursor = match align {
            TextAlign::Left => x,
            TextAlign::Center => x + ((width - line_w) * 0.5).max(0.0),
            TextAlign::Right => x + (width - line_w).max(0.0),
        };
        let rgb = display_rgb(ink);
        for ch in value.chars() {
            let (metrics, mask) = font.rasterize(ch, size);
            if cursor + metrics.advance_width > x + width {
                break;
            }
            let xpos = cursor.round() as isize + metrics.xmin as isize;
            let ypos = baseline.round() as isize - metrics.ymin as isize - metrics.height as isize;
            for iy in 0..metrics.height {
                let row = (ypos + iy as isize) as usize;
                if row >= self.height {
                    continue;
                }
                for ix in 0..metrics.width {
                    let col = (xpos + ix as isize) as usize;
                    if col >= self.width {
                        continue;
                    }
                    let alpha = (f32::from(mask[iy * metrics.width + ix]) * ink[3]) as u32;
                    let pixel = &mut self.pixels[row * self.width + col];
                    *pixel = blend(*pixel, rgb, alpha);
                }
            }
            cursor += metrics.advance_width;
        }
    }
}

fn display_rgb(ink: Color) -> u32 {
    let channel = |value: f32| {
        let value = value.clamp(0.0, 1.0);
        let encoded = if value <= 0.0031308 {
            12.92 * value
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        };
        (encoded * 255.0).round() as u32
    };
    (channel(ink[0]) << 16) | (channel(ink[1]) << 8) | channel(ink[2])
}

fn blend(back: u32, front: u32, alpha: u32) -> u32 {
    let channel = |shift: u32| {
        let b = (back >> shift) & 255;
        let f = (front >> shift) & 255;
        ((b * (255 - alpha) + f * alpha + 127) / 255) << shift
    };
    channel(0) | channel(8) | channel(16)
}
