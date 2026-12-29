use crate::{Result, Style};
use rustybuzz::{Face, ttf_parser as ttf};
use serde::Serialize;
use std::{fs::File, io::Read, path::Path, sync::Arc};
use swash::{CacheKey, FontRef};

#[derive(Debug, Clone, Serialize)]
pub struct FontInfo {
    pub family: String,
    pub index: u32,
    pub weight: u16,
    pub italic: bool,
    pub color: bool,
    pub variable: bool,
}
pub(crate) struct Entry {
    pub data: Arc<[u8]>,
    pub offset: u32,
    pub key: CacheKey,
    pub info: FontInfo,
    custom: bool,
}
impl Entry {
    pub fn raster(&self) -> FontRef<'_> {
        FontRef {
            data: &self.data,
            offset: self.offset,
            key: self.key,
        }
    }
}
#[derive(Default)]
pub struct FontBook {
    pub(crate) entries: Vec<Entry>,
}
const MAX: usize = 64 * 1024 * 1024;
impl FontBook {
    pub fn bundled() -> Result<Self> {
        let mut book = Self::default();
        book.add_bundle()?;
        Ok(book)
    }
    pub fn add_bundle(&mut self) -> Result<()> {
        let adjacent = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("fonts")));
        let dir = adjacent
            .filter(|p| p.is_dir())
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts"));
        self.add_bundle_from(dir)
    }
    pub fn add_bundle_from(&mut self, dir: impl AsRef<Path>) -> Result<()> {
        let mut b = Self::default();
        for name in include_str!("../fonts/families.txt").lines() {
            b.load(&dir.as_ref().join(name), false)?
        }
        self.entries.extend(b.entries);
        Ok(())
    }
    pub fn fonts(&self) -> impl ExactSizeIterator<Item = &FontInfo> {
        self.entries.iter().map(|e| &e.info)
    }
    pub fn add_file(&mut self, path: impl AsRef<Path>) -> Result<()> {
        self.load(path.as_ref(), true)
    }
    fn load(&mut self, path: &Path, custom: bool) -> Result<()> {
        let mut data = Vec::new();
        File::open(path)
            .and_then(|f| f.take(MAX as u64 + 1).read_to_end(&mut data))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        self.parse(data, custom)
            .map_err(|e| format!("{}: {e}", path.display()))
    }
    /// Add a trusted local or application-supplied font.
    pub fn add_bytes(&mut self, data: Vec<u8>) -> Result<()> {
        self.parse(data, true)
    }
    fn parse(&mut self, mut data: Vec<u8>, custom: bool) -> Result<()> {
        if data.len() > MAX || data.len() < 12 {
            return Err("invalid font size".into());
        }
        if data.starts_with(b"wOFF") || data.starts_with(b"wOF2") {
            if data.len() < 48
                || u32::from_be_bytes(data[16..20].try_into().unwrap()) as usize > MAX
            {
                return Err("invalid web font header or expanded size".into());
            }
            data = if data.starts_with(b"wOFF") {
                wuff::decompress_woff1(&data)
            } else {
                wuff::decompress_woff2(&data)
            }
            .map_err(|e| format!("web font decode failed: {e:?}"))?;
            if data.len() > MAX {
                return Err("expanded font too large".into());
            }
        }
        let count = ttf::fonts_in_collection(&data).unwrap_or(1);
        if !(1..=256).contains(&count) {
            return Err("invalid face count".into());
        }
        let data: Arc<[u8]> = data.into();
        let mut entries = Vec::new();
        for index in 0..count {
            let f = ttf::Face::parse(&data, index).map_err(|e| format!("invalid font: {e:?}"))?;
            let name = |id| {
                f.names()
                    .into_iter()
                    .filter(|n| n.name_id == id)
                    .filter_map(|n| n.to_string().map(|s| (n.language_id != 0x0409, s)))
                    .min_by_key(|v| v.0)
                    .map(|v| v.1)
            };
            let family = name(ttf::name_id::TYPOGRAPHIC_FAMILY)
                .or_else(|| name(ttf::name_id::FAMILY))
                .unwrap_or_else(|| format!("Unnamed {index}"));
            let t = f.tables();
            let info = FontInfo {
                family,
                index,
                weight: f.weight().to_number(),
                italic: f.is_italic(),
                variable: f.is_variable(),
                color: t.cbdt.is_some() || t.sbix.is_some() || t.colr.is_some(),
            };
            let face = FontRef::from_index(&data, index as usize).ok_or("invalid raster face")?;
            entries.push(Entry {
                data: data.clone(),
                offset: face.offset,
                key: face.key,
                info,
                custom,
            });
        }
        self.entries.extend(entries);
        Ok(())
    }
    pub(crate) fn faces(&self, style: &Style) -> Result<Faces<'_>> {
        if self.entries.is_empty() {
            return Err("no fonts loaded".into());
        }
        Ok(Faces {
            entries: &self.entries,
            axes: style.axes(),
            parsed: self
                .entries
                .iter()
                .map(|_| std::cell::OnceCell::new())
                .collect(),
        })
    }
    pub(crate) fn order(&self, s: &Style) -> Vec<usize> {
        let names: Vec<_> = s
            .family
            .split(',')
            .map(|v| {
                match v
                    .trim()
                    .trim_matches(['\'', '"'])
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "sans-serif" | "system-ui" | "ui-sans-serif" => "noto sans".to_owned(),
                    "serif" | "ui-serif" => "noto serif".to_owned(),
                    "monospace" | "ui-monospace" => "noto sans mono".to_owned(),
                    other => other.to_owned(),
                }
            })
            .collect();
        let lang = s.language.to_ascii_lowercase();
        let region = if lang.starts_with("ko") {
            "kr"
        } else if lang.starts_with("zh") {
            if lang.contains("-hk") || lang.contains("-mo") {
                "hk"
            } else if lang.contains("-tw") || lang.contains("-hant") {
                "tc"
            } else {
                "sc"
            }
        } else {
            "jp"
        };
        let mut order: Vec<_> = (0..self.entries.len()).collect();
        order.sort_by_cached_key(|&i| {
            let e = &self.entries[i];
            let f = &e.info;
            let name = f.family.to_ascii_lowercase();
            let rank = if e.custom {
                0
            } else {
                1 + names.iter().position(|s| s == &name).unwrap_or(names.len())
            };
            let category = if name.contains("mono cjk") {
                6
            } else if f.color {
                5
            } else if name.contains("cjk") {
                if name.ends_with(region) { 3 } else { 4 }
            } else if name.contains("math") || name.contains("symbols") || name.contains("mono") {
                2
            } else if name.contains("serif")
                != names.first().is_some_and(|v| v.starts_with("noto serif"))
            {
                1
            } else {
                0
            };
            (
                rank,
                category,
                f.italic != s.italic,
                f.weight.abs_diff(s.weight),
            )
        });
        order
    }
}

// Build OpenType layout tables only for faces reached during fallback.
// A simple Latin run need not initialize the full CJK collection.
pub(crate) struct Faces<'a> {
    entries: &'a [Entry],
    axes: Vec<rustybuzz::Variation>,
    parsed: Vec<std::cell::OnceCell<Face<'a>>>,
}
impl<'a> std::ops::Index<usize> for Faces<'a> {
    type Output = Face<'a>;
    fn index(&self, i: usize) -> &Self::Output {
        self.parsed[i].get_or_init(|| {
            let e = &self.entries[i];
            // Loading already parsed this exact immutable data and face index
            // with the same ttf-parser that Rustybuzz uses.
            let mut f = Face::from_slice(&e.data, e.info.index).expect("validated font");
            if e.info.variable {
                f.set_variations(&self.axes)
            }
            f
        })
    }
}
