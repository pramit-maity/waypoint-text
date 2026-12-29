use browser_text::*;
use std::sync::OnceLock;
fn fonts() -> &'static FontBook {
    static B: OnceLock<FontBook> = OnceLock::new();
    B.get_or_init(|| FontBook::bundled().unwrap())
}
fn paint(t: &str, s: Style, bg: [u8; 4]) -> Canvas {
    let book = fonts();
    let l = book.layout(t, &s).unwrap();
    Renderer::default().render(book, &l, 10, bg).unwrap()
}
#[test]
fn anti_alias_transparency() {
    let c = paint(
        "A",
        Style {
            color: [132, 27, 80, 127],
            ..Style::default()
        },
        [0; 4],
    );
    let ps: Vec<_> = c
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] != 0)
        .collect();
    assert!(!ps.is_empty());
    assert!(ps.iter().all(|p| p[..3] == [132, 27, 80] && p[3] <= 127));
    assert!(ps.iter().any(|p| p[3] < 127));
    assert!(ps.iter().any(|p| p[3] == 127))
}
#[test]
fn source_over() {
    let c = paint(
        "H",
        Style {
            color: [255, 0, 0, 128],
            ..Style::default()
        },
        [0, 0, 255, 255],
    );
    assert!(c.rgba().as_chunks::<4>().0.contains(&[128, 0, 127, 255]));
    assert!(c.rgba().as_chunks::<4>().0.iter().all(|p| p[3] == 255))
}
#[test]
fn emoji_pixels_have_color() {
    let c = paint(
        "🌏 🚀 👩‍💻",
        Style {
            color: [0, 0, 0, 255],
            ..Style::default()
        },
        [0; 4],
    );
    let colored = c
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] > 0 && p[0].abs_diff(p[2]) > 32)
        .count();
    assert!(colored > 80);
}
#[test]
fn round_trip_png_with_overhangs() {
    let c = paint(
        "jÁf",
        Style {
            italic: true,
            size: 74.,
            line_height: Some(15.),
            ..Style::default()
        },
        [0; 4],
    );
    let width = c.width() as usize;
    for (p, v) in c.rgba().as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (p % width, p / width);
        if x < 10 || y < 10 || x + 10 >= width || y + 10 >= c.height() as usize {
            assert_eq!(v[3], 0)
        }
    }
    let bytes = c.png().unwrap();
    let mut decoder = png::Decoder::new(std::io::Cursor::new(&bytes))
        .read_info()
        .unwrap();
    let mut buf = vec![0; decoder.output_buffer_size().unwrap()];
    let frame = decoder.next_frame(&mut buf).unwrap();
    assert_eq!((frame.width, frame.height), (c.width(), c.height()));
    assert_eq!(&buf[..frame.buffer_size()], c.rgba());
}
#[test]
fn cache_is_reusable_and_size_sensitive() {
    let book = fonts();
    let mut r = Renderer::default();
    for size in [48., 12., 48.] {
        let l = book
            .layout(
                "Hello",
                &Style {
                    size,
                    ..Style::default()
                },
            )
            .unwrap();
        let c = r.render(book, &l, 0, [0; 4]).unwrap();
        let count = r.cached_glyphs();
        assert!(count > 0);
        let d = r.render(book, &l, 0, [0; 4]).unwrap();
        assert_eq!(count, r.cached_glyphs());
        assert_eq!(c.rgba(), d.rgba());
        assert_eq!(
            c.rgba(),
            Renderer::default()
                .render(book, &l, 0, [0; 4])
                .unwrap()
                .rgba()
        );
    }
    r.clear();
    assert_eq!(r.cached_glyphs(), 0);
}
#[test]
fn rejects_wrong_font_book() {
    let mut b = FontBook::default();
    b.add_file("fonts/NotoSerif-Regular.ttf").unwrap();
    let l = b.layout("Font", &Style::default()).unwrap();
    assert!(Renderer::default().render(fonts(), &l, 0, [0; 4]).is_err());
}
#[test]
fn clipping_and_dimension_limits() {
    let mut c = Canvas::new(7, 7, [0; 4]).unwrap();
    let mut r = Renderer::default();
    let l = fonts().layout("ABC", &Style::default()).unwrap();
    for (x, y) in [(i32::MIN, 0), (i32::MAX, 0), (0, -1000), (7, 7)] {
        r.draw(fonts(), &l, &mut c, x, y).unwrap()
    }
    assert!(c.rgba().iter().all(|&b| b == 0));
    r.draw(fonts(), &l, &mut c, -5, -14).unwrap();
    assert!(c.rgba().iter().any(|&b| b != 0));
    assert!(Canvas::new(0, 10, [0; 4]).is_err());
    assert!(Canvas::new(30000, 30000, [0; 4]).is_err());
    assert!(r.render(fonts(), &l, u32::MAX, [0; 4]).is_err())
}
#[test]
fn empty_image() {
    let c = paint("", Style::default(), [7, 8, 9, 10]);
    assert!(
        c.rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [7, 8, 9, 10])
    );
}

#[test]
fn web_fonts_match_original_face() {
    let mut results = Vec::new();
    for source in [
        "fonts/NotoSans-Regular.ttf",
        "tests/data/NotoSans-Regular.woff",
        "tests/data/NotoSans-Regular.woff2",
    ] {
        let mut b = FontBook::default();
        b.add_file(source).unwrap();
        let l = b.layout("AV office café", &Style::default()).unwrap();
        assert_eq!(l.missing, 0);
        let image = Renderer::default().render(&b, &l, 0, [0; 4]).unwrap();
        results.push((
            l.lines[0].runs[0]
                .glyphs
                .iter()
                .map(|g| (g.id, g.advance))
                .collect::<Vec<_>>(),
            image,
        ));
    }
    for (g, image) in results.iter().skip(1) {
        assert_eq!(results[0].0, *g);
        assert!(
            results[0].1.rgba() == image.rgba(),
            "web font raster differs"
        );
    }
}
