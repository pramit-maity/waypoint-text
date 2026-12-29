use browser_text::*;
use std::sync::OnceLock;
use unicode_segmentation::UnicodeSegmentation;

fn fonts() -> &'static FontBook {
    static B: OnceLock<FontBook> = OnceLock::new();
    B.get_or_init(|| FontBook::bundled().unwrap())
}
fn shape(t: &str, s: Style) -> Layout {
    fonts().layout(t, &s).unwrap()
}
fn plain(t: &str) -> Layout {
    shape(t, Style::default())
}
fn wrapped(t: &str, width: f32) -> Layout {
    shape(
        t,
        Style {
            width: Some(width),
            ..Style::default()
        },
    )
}

#[test]
fn harfbuzz_reference() {
    #[derive(serde::Deserialize)]
    struct Case {
        font: String,
        text: String,
        units: i32,
        glyphs: Vec<[i32; 4]>,
    }
    let cases: Vec<Case> = serde_json::from_str(include_str!("data/harfbuzz.json")).unwrap();
    assert_eq!(cases.len(), 58);
    let mut count = 0;
    let mut book = FontBook::default();
    let mut last = String::new();
    for case in cases {
        if case.font != last {
            book = FontBook::default();
            book.add_file(format!("fonts/{}", case.font)).unwrap();
            last = case.font;
        }
        let l = book
            .layout(
                &case.text,
                &Style {
                    size: 48.,
                    ..Style::default()
                },
            )
            .unwrap();
        assert_eq!(l.missing, 0, "{}", case.text);
        let units = |v: f32| (v * case.units as f32 / 48.).round() as i32;
        let got: Vec<_> = l.lines[0]
            .runs
            .iter()
            .flat_map(|r| &r.glyphs)
            .map(|g| {
                [
                    g.id as i32,
                    units(g.advance),
                    units(g.offset_x),
                    units(-g.offset_y),
                ]
            })
            .collect();
        count += got.len();
        assert_eq!(got, case.glyphs, "{}", case.text);
    }
    assert_eq!(count, 272)
}

#[test]
fn multilingual_sample() {
    assert_eq!(fonts().fonts().len(), 63);
    let l = plain(include_str!("../examples/multilingual.txt").trim_end());
    assert_eq!((l.lines.len(), l.glyph_count, l.missing), (8, 191, 0));
    assert!(l.lines[3].rtl && l.lines[4].rtl);
    assert!(!l.lines[0].rtl);
}
#[test]
fn optional_features() {
    let mut s = Style::default();
    s.feature("liga=off").unwrap();
    assert_eq!(plain("office").glyph_count, 4);
    assert_eq!(shape("office", s.clone()).glyph_count, 6);
    s.feature("kern=0").unwrap();
    assert!(plain("AV").width < shape("AV", s).width)
}
#[test]
fn rtl_visual_order_and_hit_testing() {
    let t = "אבג 123";
    let l = plain(t);
    let row = &l.lines[0];
    assert!(row.rtl);
    let digits = &row.runs[0];
    assert!(!digits.rtl);
    assert_eq!(&t[digits.start..digits.end], "123");
    let gs = &row.runs.last().unwrap().glyphs;
    assert!(gs.first().unwrap().start > gs.last().unwrap().start);
    let g = gs.last().unwrap();
    assert_eq!(l.hit_test(g.x + 0.5 * g.advance, 2.), Some(0..2));
    assert!(l.hit_test(f32::NAN, 0.).is_none())
}
#[test]
fn direction_and_alignment() {
    let mut s = Style {
        direction: Direction::Rtl,
        width: Some(430.),
        ..Style::default()
    };
    let l = shape("abc", s.clone());
    let row = &l.lines[0];
    assert!((row.left + row.width - 430.).abs() < 0.001);
    assert!(row.rtl);
    s.align = Align::Center;
    let l = shape("אבג", s);
    assert!((l.lines[0].left * 2. + l.lines[0].width - 430.).abs() < 0.001)
}
#[test]
fn mixed_scripts_and_missing_glyphs() {
    let l = plain("A বাংলা हिन्दी سلام 🚀");
    assert_eq!(l.missing, 0);
    assert!(l.lines[0].runs.iter().any(|r| r.rtl));
    assert_eq!(plain("\u{10ffff}").missing, 1);
    assert_eq!(plain("\u{200d}\u{200b}").glyph_count, 0)
}
#[test]
fn cjk_locales() {
    for (language, region) in [
        ("ja", "JP"),
        ("ko", "KR"),
        ("zh-Hans", "SC"),
        ("zh-TW", "TC"),
        ("zh-HK", "HK"),
    ] {
        let l = shape(
            "世界",
            Style {
                language: language.into(),
                ..Style::default()
            },
        );
        assert_eq!(l.lines[0].runs[0].family, format!("Noto Sans CJK {region}"))
    }
}
#[test]
fn css_export() {
    let s = Style::from_css_json(include_bytes!("../examples/style.json"), 0).unwrap();
    assert_eq!(s.color, [41, 69, 144, 255]);
    assert_eq!(s.features["liga"], 1);
    let l = shape("Test", s);
    assert_eq!(l.height, 63.);
    let font = fonts().fonts().nth(l.lines[0].runs[0].font).unwrap();
    assert_eq!(font.weight, 700);
    assert_eq!(font.family, "Noto Serif");
    assert!(Style::from_css_json(include_bytes!("../examples/style.json"), 99).is_err());
}
#[test]
fn css_spacing() {
    let s=Style::from_css_json(br#"{"font-size":"32px","word-spacing":"5px","letter-spacing":"1px","white-space":"nowrap","font-variation-settings":"\"wght\" 450"}"#,0).unwrap();
    assert_eq!(s.variations["wght"], 450.);
    assert!(!s.wrap);
    assert!((shape("a b", s).width - plain("a b").width - 8.).abs() < 0.001)
}
#[test]
fn hard_breaks() {
    let l = plain("a\r\n\rβ\n");
    assert_eq!(
        l.lines.iter().map(|l| (l.start, l.end)).collect::<Vec<_>>(),
        [(0, 1), (3, 3), (4, 6), (7, 7)]
    );
    assert_eq!(plain("").lines.len(), 1);
    assert_eq!(plain("").glyph_count, 0);
    assert_eq!(plain("a\u{2028}b\u{2029}c").lines.len(), 3);
}
#[test]
fn soft_break_spaces() {
    let l = wrapped("Hello world", 90.);
    assert_eq!(l.lines.len(), 2);
    assert_eq!(l.lines[0].end, 6);
    assert_eq!(l.lines[1].start, 6);
    assert!(l.lines.iter().all(|l| l.width > 0. && l.width <= 90.001));
}
#[test]
fn reshapes_arabic_after_break() {
    let t = "العربيةالعربية";
    let l = wrapped(t, 88.);
    assert!(l.lines.len() > 1);
    for r in l.lines {
        assert!(r.width <= 88.001 && r.rtl);
        assert!((plain(&t[r.start..r.end]).width - r.width).abs() < 0.001)
    }
}
#[test]
fn never_splits_clusters() {
    for t in ["a\u{301}", "👩‍💻", "क्षि", "ক্ষ", "🇮🇳", "ffi"] {
        let l = wrapped(t, 1.);
        assert_eq!(l.lines.len(), 1, "{t}");
        assert_eq!(l.missing, 0, "{t}");
        assert_eq!(l.hit_test(0., 0.), Some(0..t.len()), "{t}");
    }
}
#[test]
fn varied_cluster_boundaries() {
    let parts = ["a\u{301}", "ক্ষ", "🚀", "אב", "क्षि", "女", "💪🏽", "👩‍💻"];
    for (i, a) in parts.iter().enumerate() {
        for (j, b) in parts.iter().enumerate() {
            let t = format!("{a} {b} {a}{b}");
            let l = wrapped(&t, (11 + i * 5 + j * 7) as f32);
            let boundaries: Vec<_> = t
                .grapheme_indices(true)
                .map(|(i, _)| i)
                .chain([t.len()])
                .collect();
            let mut last = 0;
            for line in l.lines {
                assert_eq!(last, line.start);
                last = line.end;
                assert!(boundaries.contains(&line.end));
                for g in line.runs.iter().flat_map(|r| &r.glyphs) {
                    assert!(
                        boundaries.contains(&g.start)
                            && boundaries.contains(&g.end)
                            && g.start < g.end
                    )
                }
            }
            assert_eq!(last, t.len());
        }
    }
}
#[test]
fn validation() {
    for s in [
        Style {
            size: f32::NAN,
            ..Style::default()
        },
        Style {
            width: Some(0.),
            ..Style::default()
        },
        Style {
            weight: 0,
            ..Style::default()
        },
    ] {
        assert!(fonts().layout("a", &s).is_err())
    }
    assert!(
        fonts()
            .layout(&"a".repeat(262145), &Style::default())
            .is_err()
    );
    assert!(Style::default().feature("x=1").is_err());
    assert!(color("#éa").is_err());
    assert_eq!(color("#abc8").unwrap(), [170, 187, 204, 136]);
}
#[test]
fn invalid_fonts() {
    let mut b = FontBook::default();
    for bytes in [
        vec![],
        vec![0; 32],
        b"wOF2xxxx".to_vec(),
        b"wOFFabcd".to_vec(),
    ] {
        assert!(b.add_bytes(bytes).is_err())
    }
    assert_eq!(b.fonts().len(), 0);
    assert!(b.layout("hi", &Style::default()).is_err())
}

#[test]
fn computed_colors() {
    assert_eq!(color("rgba(25, 80, 190, 0.5)").unwrap(), [25, 80, 190, 128]);
    assert_eq!(color("rgb(100% 0% 50% / 75%)").unwrap(), [255, 0, 128, 191]);
    assert_eq!(color("rgb(-1,22,333)").unwrap(), [0, 22, 255, 255]);
    for invalid in [
        "rgb(1,,3)",
        "rgba(5 3/1)",
        "rgb(1 2 3 / NaN)",
        "rgb(1 2/3/4)",
    ] {
        assert!(color(invalid).is_err())
    }
}
