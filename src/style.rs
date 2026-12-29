use crate::Result;
use rustybuzz::{Feature, Variation, ttf_parser::Tag};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::str::FromStr;

macro_rules! choice {
 ($ty:ident,$($v:ident=$s:literal),+) => {
 #[derive(Serialize,Clone,Copy,Debug,PartialEq,Eq)]
 #[serde(rename_all="lowercase")]
 pub enum $ty {$($v),+}
 impl FromStr for $ty { type Err=String;
 fn from_str(s:&str)->Result<Self>{ match s {$($s=>Ok(Self::$v),)+_=>Err(format!("invalid {} '{s}'",stringify!($ty)))} }
 }
 };
}
choice!(
    Align,
    Start = "start",
    End = "end",
    Left = "left",
    Right = "right",
    Center = "center"
);
choice!(Direction, Auto = "auto", Ltr = "ltr", Rtl = "rtl");

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Style {
    pub family: String,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
    pub language: String,
    pub direction: Direction,
    pub align: Align,
    pub width: Option<f32>,
    pub wrap: bool,
    pub line_height: Option<f32>,
    pub letter_spacing: f32,
    pub word_spacing: f32,
    pub color: [u8; 4],
    pub features: BTreeMap<String, u32>,
    pub variations: BTreeMap<String, f32>,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            family: "sans-serif".into(),
            size: 32.,
            weight: 400,
            italic: false,
            language: "und".into(),
            direction: Direction::Auto,
            align: Align::Start,
            width: None,
            wrap: true,
            line_height: None,
            letter_spacing: 0.,
            word_spacing: 0.,
            color: [22, 35, 52, 255],
            features: BTreeMap::new(),
            variations: BTreeMap::new(),
        }
    }
}

pub fn color(s: &str) -> Result<[u8; 4]> {
    let err = || format!("invalid color '{s}'");
    let s = s.trim();
    match s {
        "black" => return Ok([0, 0, 0, 255]),
        "white" => return Ok([255; 4]),
        "transparent" => return Ok([0; 4]),
        _ => (),
    }
    if let Some(args) = s
        .strip_prefix("rgb(")
        .or_else(|| s.strip_prefix("rgba("))
        .and_then(|v| v.strip_suffix(')'))
    {
        let (channels, alpha) = if args.contains(',') {
            let mut c: Vec<_> = args.split(',').map(str::trim).collect();
            let a = if c.len() == 4 { c.pop() } else { None };
            (c, a)
        } else {
            let (rgb, a) = args
                .split_once('/')
                .map_or((args, None), |(c, a)| (c, Some(a.trim())));
            (rgb.split_whitespace().collect(), a)
        };
        if channels.len() != 3 {
            return Err(err());
        }
        let mut out = [255; 4];
        for (i, part) in channels.into_iter().chain(alpha).enumerate() {
            let scaled = if let Some(v) = part.strip_suffix('%') {
                number(v)? / 100.0 * 255.0
            } else if i == 3 {
                number(part)? * 255.0
            } else {
                number(part)?
            };
            if !scaled.is_finite() {
                return Err(err());
            }
            out[i] = scaled.clamp(0., 255.).round() as u8;
        }
        return Ok(out);
    }
    let h = s.strip_prefix('#').ok_or_else(err)?;
    if !matches!(h.len(), 3 | 4 | 6 | 8) || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(err());
    }
    let n = if h.len() <= 4 { 1 } else { 2 };
    let mut out = [255; 4];
    for (i, b) in out.iter_mut().take(h.len() / n).enumerate() {
        *b = u8::from_str_radix(&h[i * n..(i + 1) * n], 16).map_err(|_| err())?
            * if n == 1 { 17 } else { 1 };
    }
    Ok(out)
}

fn tag(s: &str) -> Tag {
    Tag::from_bytes_lossy(s.as_bytes())
}
fn checked_tag(s: &str) -> Result<()> {
    if s.len() != 4 || !s.bytes().all(|b| b.is_ascii_graphic() || b == b' ') {
        return Err(format!("expected a four-byte OpenType tag, got {s:?}"));
    }
    Ok(())
}
fn number(s: &str) -> Result<f32> {
    s.parse().map_err(|_| format!("invalid number '{s}'"))
}
fn px(s: &str) -> Result<f32> {
    if s == "0" {
        return Ok(0.);
    }
    number(
        s.strip_suffix("px")
            .ok_or_else(|| format!("expected px for '{s}'"))?,
    )
}
impl Style {
    pub fn validate(&self) -> Result<()> {
        if !(1.0..=512.).contains(&self.size) || !(1..=1000).contains(&self.weight) {
            return Err("size must be 1..512 and weight 1..1000".into());
        }
        if self.width.is_some_and(|w| !(1.0..=1_000_000.).contains(&w))
            || self
                .line_height
                .is_some_and(|v| !(0.01..=4096.).contains(&v))
            || [self.letter_spacing, self.word_spacing]
                .iter()
                .any(|v| !(-512.0..=4096.).contains(v))
        {
            return Err("invalid width, line height or spacing".into());
        }
        if self.language.is_empty()
            || self.language.len() > 64
            || !self
                .language
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return Err("expected a language tag such as en or bn-IN".into());
        }
        for k in self.features.keys().chain(self.variations.keys()) {
            checked_tag(k)?
        }
        if self.variations.values().any(|v| !v.is_finite()) {
            return Err("non-finite variation value".into());
        }
        Ok(())
    }
    pub fn feature(&mut self, s: &str) -> Result<()> {
        let (k, v) = s.split_once('=').unwrap_or((s, "1"));
        checked_tag(k)?;
        let value = match v {
            "on" => 1,
            "off" => 0,
            _ => v
                .parse::<u32>()
                .map_err(|_| format!("invalid feature '{s}'"))?,
        };
        self.features.insert(k.into(), value);
        Ok(())
    }
    pub fn variation(&mut self, s: &str) -> Result<()> {
        let (k, v) = s.split_once('=').ok_or("expected axis=value")?;
        checked_tag(k)?;
        self.variations.insert(k.into(), number(v)?);
        Ok(())
    }
    pub(crate) fn substitutions(&self) -> Vec<Feature> {
        let mut f = self.features.clone();
        if self.letter_spacing != 0. {
            for t in ["liga", "clig"] {
                f.entry(t.into()).or_insert(0);
            }
        }
        f.into_iter()
            .map(|(k, v)| Feature::new(tag(&k), v, ..))
            .collect()
    }
    pub(crate) fn axes(&self) -> Vec<Variation> {
        let mut a = self.variations.clone();
        a.entry("wght".into()).or_insert(self.weight as f32);
        if self.italic {
            a.entry("ital".into()).or_insert(1.);
        }
        a.into_iter()
            .map(|(k, value)| Variation {
                tag: tag(&k),
                value,
            })
            .collect()
    }

    /// Read one computed-style record from the CSS component's JSON export.
    /// No stylesheet parsing, inheritance or cascade happens here.
    pub fn from_css_json(bytes: &[u8], index: usize) -> Result<Self> {
        let root: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let item = if let Some(a) = root.get("elements").and_then(Value::as_array) {
            a.iter()
                .enumerate()
                .find(|(i, e)| {
                    e.get("index").and_then(Value::as_u64).unwrap_or(*i as u64) == index as u64
                })
                .map(|(_, e)| e)
                .ok_or_else(|| format!("no style for element {index}"))?
        } else if index == 0 {
            &root
        } else {
            return Err("no indexed elements".into());
        };
        let p = item
            .get("properties")
            .unwrap_or(item)
            .as_object()
            .ok_or("expected a style object")?;
        let get = |k: &str| p.get(k).and_then(Value::as_str).map(str::trim);
        let mut s = Self::default();
        if let Some(v) = get("font-family") {
            s.family = v.into()
        }
        if let Some(v) = get("font-size") {
            s.size = px(v)?
        }
        if let Some(v) = get("font-weight") {
            s.weight = match v {
                "normal" => 400,
                "bold" => 700,
                _ => v.parse().map_err(|_| "invalid weight")?,
            }
        }
        if let Some(v) = get("font-style") {
            s.italic = v == "italic" || v.starts_with("oblique")
        }
        if let Some(v) = get("color") {
            s.color = color(v)?
        }
        if let Some(v) = get("direction") {
            s.direction = v.parse()?
        }
        if let Some(v) = get("text-align") {
            s.align = v.parse()?
        }
        if let Some(v) = get("line-height").filter(|&s| s != "normal") {
            s.line_height = Some(if v.ends_with("px") {
                px(v)?
            } else {
                number(v)? * s.size
            })
        }
        for (k, slot) in [
            ("letter-spacing", &mut s.letter_spacing),
            ("word-spacing", &mut s.word_spacing),
        ] {
            if let Some(v) = get(k).filter(|&s| s != "normal") {
                *slot = px(v)?
            }
        }
        s.wrap = !matches!(get("white-space"), Some("nowrap" | "pre"));
        if get("font-kerning") == Some("none") {
            s.feature("kern=0")?
        }
        if get("font-variant-ligatures") == Some("none") {
            for v in ["liga=0", "clig=0", "dlig=0", "hlig=0"] {
                s.feature(v)?
            }
        }
        for k in ["font-feature-settings", "font-variation-settings"] {
            if let Some(items) = get(k).filter(|&v| v != "normal") {
                for item in items.split(',') {
                    let mut it = item.split_whitespace();
                    let t = it.next().ok_or("missing tag")?.trim_matches(['\'', '"']);
                    let val = it.next();
                    if it.next().is_some() {
                        return Err(format!("invalid setting '{item}'"));
                    }
                    if k == "font-feature-settings" {
                        s.feature(&format!("{t}={}", val.unwrap_or("1")))?
                    } else {
                        s.variation(&format!("{t}={}", val.ok_or("no axis value")?))?
                    }
                }
            }
        }
        s.validate()?;
        Ok(s)
    }
}
