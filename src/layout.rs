use crate::{Align, Direction, FontBook, Result, Style};
use rustybuzz as rb;
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};
use swash::CacheKey;
use unicode_bidi::{BidiInfo, Level, ParagraphBidiInfo};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Serialize, Debug)]
pub struct Glyph {
    pub id: u16,
    pub start: usize,
    pub end: usize,
    /// Absolute glyph origin including the shaping offsets. Positive Y points down.
    pub x: f32,
    pub y: f32,
    pub advance: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}
#[derive(Serialize, Debug)]
pub struct Run {
    pub start: usize,
    pub end: usize,
    pub font: usize,
    pub family: String,
    pub script: String,
    pub rtl: bool,
    pub level: u8,
    pub glyphs: Vec<Glyph>,
}
#[derive(Serialize, Debug)]
pub struct Line {
    pub start: usize,
    pub end: usize,
    pub left: f32,
    pub width: f32,
    pub top: f32,
    pub height: f32,
    pub baseline: f32,
    pub rtl: bool,
    pub runs: Vec<Run>,
}
#[derive(Serialize, Debug)]
pub struct Layout {
    pub style: Style,
    pub width: f32,
    pub height: f32,
    pub lines: Vec<Line>,
    pub glyph_count: usize,
    pub missing: usize,
    #[serde(skip)]
    pub(crate) keys: Vec<CacheKey>,
}
impl Layout {
    /// Return the closest glyph cluster's logical byte range, including in RTL runs.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<Range<usize>> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let i = self
            .lines
            .partition_point(|l| l.top + l.height <= y)
            .min(self.lines.len().saturating_sub(1));
        let l = self.lines.get(i)?;
        let dist = |g: &Glyph| {
            let a = g.x - g.offset_x;
            let b = a + g.advance;
            (a.min(b) - x).max(x - a.max(b)).max(0.)
        };
        let closest = l
            .runs
            .iter()
            .flat_map(|r| &r.glyphs)
            .min_by(|a, b| dist(a).total_cmp(&dist(b)));
        Some(closest.map_or(l.start..l.start, |g| g.start..g.end))
    }
}
#[derive(Copy, Clone, PartialEq)]
struct Key {
    font: usize,
    level: Level,
    script: Script,
}
struct Unit {
    start: usize,
    end: usize,
    key: Key,
    white: bool,
}
struct Shaper<'a> {
    book: &'a FontBook,
    style: &'a Style,
    text: &'a str,
    faces: crate::fonts::Faces<'a>,
    features: Vec<rb::Feature>,
    order: Vec<usize>,
    chosen: HashMap<&'a str, usize>,
}
fn neutral(s: Script) -> bool {
    matches!(s, Script::Common | Script::Inherited | Script::Unknown)
}
fn ignored(c: char) -> bool {
    c.is_control()
        || matches!(c as u32,0xad|0x61c|0x200b..=0x200f|0x202a..=0x202e|0x2060..=0x206f|0xfe00..=0xfe0f|0xfeff|0xe0000..=0xe0fff)
}
const MAX_LINES: usize = 8192;
impl FontBook {
    pub fn layout(&self, text: &str, style: &Style) -> Result<Layout> {
        style.validate()?;
        if text.len() > 262144 {
            return Err("input exceeds 256 KiB per layout".into());
        }
        let mut sh = Shaper {
            book: self,
            style,
            text,
            faces: self.faces(style)?,
            features: style.substitutions(),
            order: self.order(style),
            chosen: HashMap::new(),
        };
        let mut lines = Vec::new();
        let mut start = 0;
        let mut it = text.char_indices().peekable();
        while let Some((i, c)) = it.next() {
            if matches!(c, '\r' | '\n' | '\u{2028}' | '\u{2029}' | '\u{85}') {
                sh.paragraph(start, i, &mut lines)?;
                start = i + c.len_utf8();
                if c == '\r' && it.next_if(|&(_, c)| c == '\n').is_some() {
                    start += 1
                }
            }
        }
        sh.paragraph(start, text.len(), &mut lines)?;
        let width = style
            .width
            .unwrap_or_else(|| lines.iter().map(|l| l.width).fold(0., f32::max));
        let (mut top, mut glyph_count, mut missing) = (0., 0, 0);
        for l in &mut lines {
            l.left = match (style.align, l.rtl) {
                (Align::Center, _) => (width - l.width) * 0.5,
                (Align::Right, _) | (Align::Start, true) | (Align::End, false) => width - l.width,
                _ => 0.,
            };
            l.top = top;
            l.baseline += top;
            for g in l.runs.iter_mut().flat_map(|r| &mut r.glyphs) {
                g.x += l.left;
                g.y += l.baseline;
                glyph_count += 1;
                missing += usize::from(g.id == 0);
            }
            top += l.height;
        }
        Ok(Layout {
            lines,
            width,
            height: top,
            glyph_count,
            missing,
            style: style.clone(),
            keys: self.entries.iter().map(|e| e.key).collect(),
        })
    }
}
impl<'a> Shaper<'a> {
    fn choose(&mut self, t: &'a str) -> usize {
        if let Some(&i) = self.chosen.get(t) {
            return i;
        }
        let emoji=!t.contains('\u{fe0e}')&&(t.contains('\u{fe0f}')||t.chars().any(|c|matches!(c as u32,0x1f000..=0x1faff|0x231a..=0x231b|0x2705|0x2764|0x26bd|0x2615)));
        let mut best = self.order[0];
        let mut misses = usize::MAX;
        let colored = self
            .order
            .iter()
            .filter(|&&i| emoji && self.book.entries[i].info.color);
        for &i in colored.chain(&self.order) {
            let f = &self.faces[i];
            let n = t
                .chars()
                .filter(|&c| !ignored(c) && f.glyph_index(c).is_none_or(|g| g.0 == 0))
                .count();
            if n < misses {
                misses = n;
                best = i
            }
            if n == 0 {
                break;
            }
        }
        self.chosen.insert(t, best);
        best
    }
    fn paragraph(&mut self, start: usize, end: usize, lines: &mut Vec<Line>) -> Result<()> {
        if lines.len() >= MAX_LINES {
            return Err("too many lines".into());
        }
        let t = &self.text[start..end];
        let direction = match self.style.direction {
            Direction::Auto => None,
            Direction::Ltr => Some(Level::ltr()),
            Direction::Rtl => Some(Level::rtl()),
        };
        let bidi = ParagraphBidiInfo::new(t, direction);
        let base = bidi.paragraph_level;
        let mut units = Vec::new();
        let mut last = Script::Common;
        for (i, s) in t.grapheme_indices(true) {
            let script = s
                .chars()
                .map(|c| c.script())
                .find(|&sc| !neutral(sc))
                .unwrap_or(last);
            last = script;
            let key = Key {
                script,
                level: bidi.levels[i],
                font: self.choose(s),
            };
            units.push(Unit {
                start: start + i,
                end: start + i + s.len(),
                key,
                white: s.chars().all(char::is_whitespace),
            })
        }
        if !neutral(last) {
            let first = units
                .iter()
                .find(|u| !neutral(u.key.script))
                .unwrap()
                .key
                .script;
            for u in units.iter_mut().take_while(|u| neutral(u.key.script)) {
                u.key.script = first
            }
        }
        for i in 1..units.len().saturating_sub(1) {
            let f = units[i - 1].key.font;
            if units[i].white
                && units[i + 1].key.font == f
                && !self.book.entries[f].info.color
                && self.faces[f].glyph_index(' ').is_some()
            {
                units[i].key.font = f
            }
        }
        let full = self.line(&units, base, start);
        let Some(limit) = self
            .style
            .width
            .filter(|&w| self.style.wrap && full.width > w)
        else {
            lines.push(full);
            return Ok(());
        };
        // Measure the fully shaped paragraph first. Only break where a new shaping
        // cluster and a grapheme both start. Re-shape actual lines for joining scripts.
        let breaks: HashSet<_> = unicode_linebreak::linebreaks(t)
            .map(|(i, _)| i + start)
            .collect();
        let mut widths = HashMap::new();
        for g in full.runs.iter().flat_map(|r| &r.glyphs) {
            *widths.entry(g.start).or_insert(0f32) += g.advance;
        }
        let mut atoms = Vec::new();
        for (i, u) in units.iter().enumerate() {
            if i == 0 || widths.contains_key(&u.start) {
                atoms.push(i)
            }
        }
        atoms.push(units.len());
        let spacing = |i: usize| {
            matches!(
                &self.text[units[atoms[i]].start..units[atoms[i + 1] - 1].end],
                " " | "\t"
            )
        };
        let mut a = 0;
        while a + 1 < atoms.len() {
            if lines.len() >= MAX_LINES {
                return Err("too many lines".into());
            }
            let (mut width, mut last, mut b) = (0., a, a);
            while b + 1 < atoms.len() {
                let w = widths.get(&units[atoms[b]].start).copied().unwrap_or(0.);
                if b > a && width + w > limit {
                    if spacing(b) {
                        while b + 1 < atoms.len() && spacing(b) {
                            b += 1
                        }
                        last = b;
                    }
                    break;
                }
                width += w;
                b += 1;
                if breaks.contains(&units[atoms[b] - 1].end) {
                    last = b
                }
            }
            if b + 1 < atoms.len() && last > a {
                b = last
            }
            let visible = |stop: usize| {
                let mut painted = stop;
                while painted > a && spacing(painted - 1) {
                    painted -= 1
                }
                let mut l = self.line(
                    &units[atoms[a]..atoms[painted]],
                    base,
                    units[atoms[a]].start,
                );
                l.end = units[atoms[stop] - 1].end;
                l
            };
            let mut line = visible(b);
            while line.width > limit + 0.001 && b > a + 1 {
                b = if b - a > 16 { a + (b - a) / 2 } else { b - 1 };
                line = visible(b);
            }
            lines.push(line);
            a = b
        }
        Ok(())
    }
    fn line(&self, units: &[Unit], base: Level, start: usize) -> Line {
        let mut spans: Vec<(Key, Range<usize>)> = Vec::new();
        let trim = units.iter().rposition(|u| !u.white).map_or(0, |i| i + 1);
        for (i, u) in units.iter().enumerate() {
            let mut key = u.key;
            if i >= trim {
                key.level = base
            }
            match spans.last_mut() {
                Some((k, r)) if *k == key => r.end = i + 1,
                _ => spans.push((key, i..i + 1)),
            }
        }
        let levels: Vec<_> = spans.iter().map(|(k, _)| k.level).collect();
        let mut runs = Vec::new();
        let (mut pen, mut up, mut down) = (0f32, 0f32, 0f32);
        let size = self.style.size;
        for i in BidiInfo::reorder_visual(&levels) {
            let (key, range) = &spans[i];
            let slice = &units[range.clone()];
            let face = &self.faces[key.font];
            let scale = size / face.units_per_em() as f32;
            up = up.max(face.ascender() as f32 * scale);
            down = down.max(-(face.descender() as f32) * scale);
            let mut buf = rb::UnicodeBuffer::new();
            for u in slice {
                for c in self.text[u.start..u.end].chars() {
                    if c == '\t' {
                        for _ in 0..4 {
                            buf.add(' ', u.start as u32)
                        }
                    } else if !c.is_control() {
                        buf.add(c, u.start as u32)
                    }
                }
            }
            let rtl = key.level.is_rtl();
            buf.set_direction(if rtl {
                rb::Direction::RightToLeft
            } else {
                rb::Direction::LeftToRight
            });
            if let Ok(lang) = self.style.language.parse() {
                buf.set_language(lang)
            }
            if !neutral(key.script)
                && let Ok(sc) = key.script.short_name().parse()
            {
                buf.set_script(sc)
            }
            buf.set_flags(rb::BufferFlags::REMOVE_DEFAULT_IGNORABLES);
            buf.guess_segment_properties();
            let shaped = rb::shape(face, &self.features, buf);
            let infos = shaped.glyph_infos();
            let end = slice.last().unwrap().end;
            let mut stops: Vec<_> = infos.iter().map(|g| g.cluster as usize).collect();
            stops.push(end);
            stops.sort_unstable();
            stops.dedup();
            let mut glyphs = Vec::with_capacity(infos.len());
            for (j, (g, pos)) in infos.iter().zip(shaped.glyph_positions()).enumerate() {
                let start = g.cluster as usize;
                let end = stops[stops.partition_point(|&v| v <= start)];
                let offset_x = pos.x_offset as f32 * scale;
                let offset_y = -(pos.y_offset as f32) * scale;
                let mut advance = pos.x_advance as f32 * scale;
                if infos.get(j + 1).is_none_or(|n| n.cluster != g.cluster) {
                    advance += self.style.letter_spacing;
                    if matches!(&self.text[start..end], " " | "\u{a0}" | "\t") {
                        advance += self.style.word_spacing
                    }
                }
                glyphs.push(Glyph {
                    id: g.glyph_id as u16,
                    start,
                    end,
                    advance,
                    offset_x,
                    offset_y,
                    x: pen + offset_x,
                    y: offset_y,
                });
                pen += advance;
            }
            runs.push(Run {
                start: slice[0].start,
                end,
                rtl,
                script: key.script.short_name().into(),
                font: key.font,
                family: self.book.entries[key.font].info.family.clone(),
                level: key.level.number(),
                glyphs,
            });
        }
        if spans.is_empty() {
            let f = &self.faces[self.order[0]];
            let scale = size / f.units_per_em() as f32;
            up = f.ascender() as f32 * scale;
            down = -(f.descender() as f32) * scale
        }
        let height = self
            .style
            .line_height
            .unwrap_or((up + down).max(size * 1.2));
        let baseline = up + (height - up - down) * 0.5;
        Line {
            start,
            end: units.last().map_or(start, |u| u.end),
            left: 0.,
            width: pen.max(0.),
            top: 0.,
            height,
            baseline,
            rtl: base.is_rtl(),
            runs,
        }
    }
}
