//! A type specimen drawn through the public API, including the labels.
use browser_text::{Align, Canvas, FontBook, Renderer, Result, Style};
const BLUE: [u8; 4] = [43, 66, 201, 255];
const INK: [u8; 4] = [25, 35, 52, 255];
fn style(family: &str, size: f32) -> Style {
    Style {
        family: family.into(),
        size,
        color: INK,
        ..Style::default()
    }
}
fn label() -> Style {
    Style {
        color: BLUE,
        weight: 700,
        letter_spacing: 1.9,
        ..style("monospace", 18.)
    }
}
fn right() -> Style {
    Style {
        width: Some(1216.),
        align: Align::Right,
        ..label()
    }
}
fn main() -> Result<()> {
    let book = FontBook::bundled()?;
    let mut painter = Renderer::default();
    let mut page = Canvas::new(1360, 1010, [251, 249, 244, 255])?;
    for y in [90, 286, 448, 610, 772] {
        for x in 72..1288 {
            let p = (y * 1360 + x) * 4;
            page.rgba_mut()[p..p + 4].copy_from_slice(&[204, 205, 204, 255]);
        }
    }
    let mut draw = |x, y, text: &str, s: Style| -> Result<()> {
        let l = book.layout(text, &s)?;
        if l.missing > 0 {
            return Err(format!("missing glyph in {text}"));
        }
        painter.draw(&book, &l, &mut page, x, y)
    };
    draw(72, 43, "04   /   BROWSER TEXT", label())?;
    draw(72, 43, "TYPE SPECIMEN    01", right())?;
    draw(68, 105, "Hello, world.", style("serif", 114.))?;
    draw(
        812,
        137,
        "Aa",
        Style {
            italic: true,
            color: BLUE,
            ..style("serif", 82.)
        },
    )?;
    draw(
        967,
        146,
        "অ  क  あ",
        Style {
            color: BLUE,
            ..style("sans-serif", 71.)
        },
    )?;
    let samples = [
        ("BENGALI", "বাংলায় স্বাগতম", "Noto Sans Bengali", 57.),
        ("DEVANAGARI", "नमस्ते दुनिया", "Noto Sans Devanagari", 59.),
        ("ARABIC", "مرحبًا بالعالم", "Noto Naskh Arabic", 64.),
        ("HEBREW", "שלום עולם", "Noto Sans Hebrew", 57.),
        ("JAPANESE", "こんにちは世界", "Noto Sans CJK JP", 51.),
        ("KOREAN", "안녕하세요 세계", "Noto Sans CJK KR", 51.),
    ];
    for (i, (name, t, family, size)) in samples.into_iter().enumerate() {
        let x = [72, 695][i % 2];
        let y = [314, 476, 638][i / 2];
        draw(x, y, name, label())?;
        draw(
            x,
            y + 37,
            t,
            Style {
                line_height: Some(85.),
                ..style(family, size)
            },
        )?;
    }
    draw(
        72,
        807,
        "LIGATURES    /    ACCENTS    /    COLOR EMOJI",
        label(),
    )?;
    draw(
        72,
        851,
        "office   affinity   café   naïve",
        Style {
            italic: true,
            ..style("serif", 55.)
        },
    )?;
    draw(
        72,
        857,
        "🇮🇳   🌏   🚀   👩‍💻",
        Style {
            width: Some(1216.),
            align: Align::Right,
            ..style("sans-serif", 48.)
        },
    )?;
    draw(
        72,
        947,
        "Noto font family    ·    Shaped with Rustybuzz    ·    Rasterized with Swash",
        Style {
            color: [92, 100, 112, 255],
            ..style("sans-serif", 18.)
        },
    )?;
    page.save("text-specimen.png")
}
