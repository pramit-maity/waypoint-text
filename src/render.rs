use crate::{FontBook, Layout, Result};
use std::{collections::HashMap, path::Path};
use swash::{
    CacheKey, Setting,
    scale::{
        Render, ScaleContext, Source, StrikeWith,
        image::{Content, Image},
    },
    zeno::{Format, Vector},
};

/// Straight (unassociated) RGBA8 in row-major order.
pub struct Canvas {
    width: u32,
    height: u32,
    data: Vec<u8>,
}
impl Canvas {
    pub fn new(width: u32, height: u32, bg: [u8; 4]) -> Result<Self> {
        if width == 0
            || height == 0
            || width > 32768
            || height > 32768
            || width * height > 24_000_000
        {
            return Err(
                "invalid canvas dimensions (up to 32768 per side, 24 million pixels)".into(),
            );
        }
        Ok(Self {
            width,
            height,
            data: bg.repeat((width * height) as usize),
        })
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn rgba(&self) -> &[u8] {
        &self.data
    }
    pub fn rgba_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }
    pub fn png(&self) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&self.data)
            .map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok(bytes)
    }
    pub fn save(&self, p: impl AsRef<Path>) -> Result<()> {
        std::fs::write(p, self.png()?).map_err(|e| e.to_string())
    }

    fn blit(&mut self, im: &Image, x: i64, y: i64, ink: [u8; 4]) {
        let w = im.placement.width as i64;
        let h = im.placement.height as i64;
        let x0 = x.max(0);
        let x1 = (x + w).min(self.width as i64);
        let y0 = y.max(0);
        let y1 = (y + h).min(self.height as i64);
        for j in y0..y1 {
            for i in x0..x1 {
                let k = ((j - y) * w + (i - x)) as usize;
                let mut s = match im.content {
                    Content::Mask => [ink[0], ink[1], ink[2], im.data[k]],
                    Content::Color => [
                        im.data[k * 4],
                        im.data[k * 4 + 1],
                        im.data[k * 4 + 2],
                        im.data[k * 4 + 3],
                    ],
                    Content::SubpixelMask => [ink[0], ink[1], ink[2], im.data[k * 4 + 1]],
                };
                s[3] = ((s[3] as u16 * ink[3] as u16 + 127) / 255) as u8;
                if s[3] == 0 {
                    continue;
                }
                let p = ((j * self.width as i64 + i) * 4) as usize;
                let d = &mut self.data[p..p + 4];
                let src = s[3] as u32 * 255;
                let dst = d[3] as u32 * (255 - s[3] as u32);
                let o = src + dst;
                for k in 0..3 {
                    d[k] = ((s[k] as u32 * src + d[k] as u32 * dst + o / 2) / o) as u8
                }
                d[3] = ((o + 127) / 255) as u8;
            }
        }
    }
}
#[derive(Default)]
pub struct Renderer {
    context: ScaleContext,
    cache: HashMap<(CacheKey, u16, u8), Option<Image>>,
    bytes: usize,
    configuration: Option<(u32, Vec<(u32, u32)>)>,
}
impl Renderer {
    pub fn clear(&mut self) {
        self.cache.clear();
        self.bytes = 0
    }
    pub fn cached_glyphs(&self) -> usize {
        self.cache.len()
    }
    fn visit(
        &mut self,
        book: &FontBook,
        layout: &Layout,
        mut visit: impl FnMut(&Image, i64, i64),
    ) -> Result<()> {
        layout.style.validate()?;
        let axes: Vec<_> = layout
            .style
            .axes()
            .iter()
            .map(|v| Setting {
                tag: v.tag.0,
                value: v.value,
            })
            .collect();
        let size = layout.style.size;
        let cfg = (
            size.to_bits(),
            axes.iter().map(|a| (a.tag, a.value.to_bits())).collect(),
        );
        if self.configuration.as_ref() != Some(&cfg) {
            self.clear();
            self.configuration = Some(cfg)
        }
        for r in layout.lines.iter().flat_map(|l| &l.runs) {
            let e = book.entries.get(r.font).ok_or("font index out of bounds")?;
            if layout.keys.get(r.font) != Some(&e.key) {
                return Err("use the same FontBook for shaping and painting".into());
            }
            let mut scaler = self
                .context
                .builder(e.raster())
                .size(size)
                .hint(false)
                .variations(axes.iter().copied())
                .build();
            for g in &r.glyphs {
                let quarter = (g.x * 4.).round() as i32;
                let phase = quarter.rem_euclid(4) as u8;
                if self.bytes > 24 * 1024 * 1024 || self.cache.len() >= 8192 {
                    self.cache.clear();
                    self.bytes = 0
                }
                let img = self.cache.entry((e.key, g.id, phase)).or_insert_with(|| {
                    let im = Render::new(&[
                        Source::ColorOutline(0),
                        Source::ColorBitmap(StrikeWith::BestFit),
                        Source::Outline,
                        Source::Bitmap(StrikeWith::BestFit),
                    ])
                    .format(Format::Alpha)
                    .offset(Vector::new(phase as f32 * 0.25, 0.))
                    .render(&mut scaler, g.id);
                    if let Some(im) = &im {
                        self.bytes += im.data.len()
                    }
                    im
                });
                if let Some(im) = img {
                    let p = im.placement;
                    visit(
                        im,
                        quarter.div_euclid(4) as i64 + p.left as i64,
                        g.y.round() as i32 as i64 - p.top as i64,
                    );
                }
            }
        }
        Ok(())
    }
    /// Paint into an existing page buffer. Portions outside the buffer are clipped.
    pub fn draw(
        &mut self,
        book: &FontBook,
        layout: &Layout,
        canvas: &mut Canvas,
        x: i32,
        y: i32,
    ) -> Result<()> {
        self.visit(book, layout, |img, dx, dy| {
            canvas.blit(img, dx + x as i64, dy + y as i64, layout.style.color)
        })
    }
    /// Include ink overhangs and the requested padding in the output image.
    pub fn render(
        &mut self,
        book: &FontBook,
        layout: &Layout,
        padding: u32,
        bg: [u8; 4],
    ) -> Result<Canvas> {
        if padding > 16383 || layout.width > 32768. || layout.height > 32768. {
            return Err("image too large".into());
        }
        let pad = padding as i64;
        let (mut x0, mut y0, mut x1, mut y1) = (
            0,
            0,
            layout.width.ceil() as i64,
            layout.height.ceil() as i64,
        );
        self.visit(book, layout, |img, x, y| {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + img.placement.width as i64);
            y1 = y1.max(y + img.placement.height as i64);
        })?;
        let w = (x1 - x0).max(1) + 2 * pad;
        let h = (y1 - y0).max(1) + 2 * pad;
        if w > 32768 || h > 32768 {
            return Err("image too large".into());
        }
        let mut canvas = Canvas::new(w as u32, h as u32, bg)?;
        self.draw(
            book,
            layout,
            &mut canvas,
            (pad - x0) as i32,
            (pad - y0) as i32,
        )?;
        Ok(canvas)
    }
}
