#![forbid(unsafe_code)]
use browser_text::{FontBook, Renderer, Result, Style, color};
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    process::ExitCode,
};
const HELP: &str = r##"textpaint 0.5.0    Browser component 4

  textpaint --demo --png sample.png
  textpaint --text "Hello" --size 40 --width 500 --json layout.json
  textpaint --file input.txt --styles computed.json --element 0 --png result.png

Input      --text STRING | --file PATH (or - for stdin) | --demo
Output     --png PATH    --json PATH (or - for stdout)   --list-fonts
Fonts      --font PATH (repeatable)  --no-bundle  --family NAME  --language TAG
Style      --size PX  --weight 1..1000  --italic  --line-height PX
Layout     --width PX  --no-wrap  --dir auto|ltr|rtl  --align start|end|left|right|center
Spacing    --letter-spacing PX  --word-spacing PX
OpenType   --feature liga=0  --variation wght=650  (repeatable)
Paint      --color "#163050"  --background transparent  --padding 16
CSS JSON   --styles PATH  --element INDEX  (CLI options take precedence)
"##;

fn read(p: &str, max: u64) -> Result<String> {
    let r: Box<dyn Read> = if p == "-" {
        Box::new(io::stdin())
    } else {
        Box::new(File::open(p).map_err(|e| format!("{p}: {e}"))?)
    };
    let mut b = Vec::new();
    r.take(max + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() as u64 > max {
        return Err(format!("{p}: input too large"));
    }
    if b.starts_with(&[255, 254]) || b.starts_with(&[254, 255]) {
        let (pairs, extra) = b[2..].as_chunks::<2>();
        if !extra.is_empty() {
            return Err("truncated UTF-16".into());
        }
        let words: Vec<_> = pairs
            .iter()
            .map(|&p| {
                if b[0] == 255 {
                    u16::from_le_bytes(p)
                } else {
                    u16::from_be_bytes(p)
                }
            })
            .collect();
        String::from_utf16(&words).map_err(|e| e.to_string())
    } else {
        String::from_utf8(b)
            .map(|s| s.trim_start_matches('\u{feff}').to_owned())
            .map_err(|e| e.to_string())
    }
}
fn output(v: &impl serde::Serialize, path: &str) -> Result<()> {
    let mut b = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    b.push(b'\n');
    if path == "-" {
        io::stdout().lock().write_all(&b)
    } else {
        std::fs::write(path, b)
    }
    .map_err(|e| e.to_string())
}
fn parse<T: std::str::FromStr>(v: &str, flag: &str) -> Result<T> {
    v.parse()
        .map_err(|_| format!("invalid value for {flag}: {v}"))
}
fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() {
        println!("{HELP}");
        return Ok(());
    }
    let (mut bundle, mut list, mut padding, mut bg) = (true, false, 16, [255; 4]);
    let (mut input, mut png, mut json, mut css, mut index) = (None, None, None, None, 0usize);
    let mut custom = Vec::new();
    let mut flags = Vec::new();
    let mut it = args.iter().map(String::as_str);
    while let Some(k) = it.next() {
        let v = match k {
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(());
            }
            "--no-bundle" => {
                bundle = false;
                continue;
            }
            "--list-fonts" => {
                list = true;
                continue;
            }
            "--demo" | "--no-wrap" | "--italic" => "",
            _ => it
                .next()
                .ok_or_else(|| format!("unknown or incomplete argument: {k}"))?,
        };
        match k {
            "--text" | "--file" | "--demo" => {
                if input.replace((k, v)).is_some() {
                    return Err("choose only one input".into());
                }
            }
            "--png" => png = Some(v),
            "--json" => json = Some(v),
            "--styles" => css = Some(v),
            "--element" => index = parse(v, k)?,
            "--font" => custom.push(v),
            "--padding" => padding = parse(v, k)?,
            "--background" => bg = color(v)?,
            _ => flags.push((k, v)),
        }
    }
    if png.is_some() && png == json {
        return Err("use different paths for PNG and JSON".into());
    }
    let mut s = if let Some(p) = css {
        Style::from_css_json(read(p, 16 * 1024 * 1024)?.as_bytes(), index)?
    } else {
        Style::default()
    };
    for (k, v) in flags {
        match k {
            "--size" => s.size = parse(v, k)?,
            "--weight" => s.weight = parse(v, k)?,
            "--italic" => s.italic = true,
            "--width" => s.width = Some(parse(v, k)?),
            "--no-wrap" => s.wrap = false,
            "--line-height" => s.line_height = Some(parse(v, k)?),
            "--letter-spacing" => s.letter_spacing = parse(v, k)?,
            "--word-spacing" => s.word_spacing = parse(v, k)?,
            "--align" => s.align = v.parse()?,
            "--dir" => s.direction = v.parse()?,
            "--color" => s.color = color(v)?,
            "--language" => s.language = v.into(),
            "--family" => s.family = v.into(),
            "--feature" => s.feature(v)?,
            "--variation" => s.variation(v)?,
            _ => return Err(format!("unknown option {k}")),
        }
    }
    s.validate()?;
    let mut book = FontBook::default();
    for p in custom {
        book.add_file(p)?
    }
    if bundle {
        book.add_bundle()?
    }
    if list {
        return output(&book.fonts().collect::<Vec<_>>(), json.unwrap_or("-"));
    }
    let t = match input {
        Some(("--demo", _)) => include_str!("../examples/multilingual.txt")
            .trim_end()
            .into(),
        Some(("--file", p)) => read(p, 524288)?,
        Some((_, v)) => v.into(),
        None => return Err("choose --demo, --text or --file".into()),
    };
    let l = book.layout(&t, &s)?;
    if let Some(p) = png {
        let canvas = Renderer::default().render(&book, &l, padding, bg)?;
        canvas.save(p)?;
        eprintln!("Wrote {p} ({} x {})", canvas.width(), canvas.height())
    }
    if let Some(p) = json {
        output(&l, p)?
    }
    eprintln!(
        "{} lines, {} glyphs, {} missing, {:.2} x {:.2} px",
        l.lines.len(),
        l.glyph_count,
        l.missing,
        l.width,
        l.height
    );
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("textpaint: {e}");
            ExitCode::FAILURE
        }
    }
}
