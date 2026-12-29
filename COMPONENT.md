# Browser Text · Component 4

A standalone Rust text shaping library and command-line renderer. Use it to measure and draw horizontal text, inspect glyph positions and make PNG previews. It works independently from the browser loader, DOM and CSS projects. You can pass in the JSON export of a computed style from component 3.

## Run on Windows x64

Extract the whole ZIP. Keep the fonts directory beside the executable. In the extracted browser-text directory open PowerShell and run

```powershell
.\textpaint.exe --demo --png .\sample.png --json .\sample.json
Start-Process .\sample.png
```

No Rust installation or separate font installation is needed to use the included Windows executable. It is an unsigned x64 build. With no arguments the command prints help. It writes output files only when requested. Existing output files with the same names will be replaced.

Try a few more inputs

```powershell
.\textpaint.exe --text "Hello বাংলা नमस्ते مرحبًا 🌏" --size 44 --width 720 --png mixed.png
.\textpaint.exe --text "বাংলায় স্বাগতম" --language bn --size 60 --background transparent --color "#294590" --png bangla.png
.\textpaint.exe --file .\examples\multilingual.txt --width 480 --png wrapped.png --json wrapped.json
.\textpaint.exe --text "Office and affinity" --feature liga=0 --styles .\examples\style.json --element 0 --width 660 --png styled.png
.\textpaint.exe --list-fonts --json fonts.json
.\textpaint.exe --help
```

Use UTF-8 or UTF-16 with a byte order mark for input files. In older PowerShell versions the file option avoids console encoding issues. The bundled demo is built into the executable. Use `--file -` to read stdin and `--json -` to print JSON to stdout. Diagnostics go to stderr.

To supply your own local font, add `--font "C:\Windows\Fonts\arial.ttf"`. Additional fonts go ahead of the bundled families and can be repeated. Use `--no-bundle` to restrict the search to supplied files. Select a family with `--family "Noto Serif"` or provide a comma-separated fallback list. Try `--language zh-Hans`, `zh-Hant`, `zh-HK`, `ja` or `ko` for regional CJK faces. A variable font can use `--variation wght=650`. OpenType options only affect faces supporting the requested features and axes.

## Use in a future Rust browser

Add a local dependency to the parent application, adjusting the path as needed.

```toml
[dependencies]
browser-text = { path = "../browser-text" }
```

```rust
use browser_text::{Canvas, FontBook, Renderer, Result, Style};

fn main() -> Result<()> {
    let fonts = FontBook::bundled()?;
    let style = Style {
        size: 34.0,
        width: Some(560.0),
        ..Style::default()
    };
    let layout = fonts.layout("Hello, বাংলা!", &style)?;
    let mut page = Canvas::new(640, 240, [255; 4])?;
    let mut painter = Renderer::default();
    painter.draw(&fonts, &layout, &mut page, 40, 24)?;
    let _cluster = layout.hit_test(15.0, 20.0);
    page.save("page.png")
}
```

Create the font book and renderer once, then reuse them across layouts. Ship the fonts folder next to your browser executable, or call `FontBook::add_bundle_from` with your own path. The Cargo source directory is a fallback for development. To add trusted application font data directly, call `FontBook::add_bytes`.

- `FontBook::layout` returns logical dimensions in pixels, lines, baselines, visual runs, font indices, glyph IDs, cluster bounds, advances and offsets. Source ranges are half-open UTF-8 byte ranges. Glyph X and Y include their positioning offsets. Positive Y points down. The missing count reports glyph ID zero.
- Use `Layout::hit_test` in layout-local coordinates to get a nearby cluster. For a page click, subtract the origin used in `Renderer::draw`. A cluster may cover multiple characters.
- `Renderer::draw` clips to an existing canvas. Use the same font book as for layout. Treat the layout as immutable and recompute after a style change. Read `Canvas::rgba()` for straight-alpha RGBA8 data in row-major order.
- `Renderer::render` creates a standalone canvas with ink overhangs and requested padding. The JSON coordinates describe the layout before image padding and overhang adjustments.
- `Style::from_css_json(bytes, index)` accepts a flat properties object or an elements array with numeric index and string-valued properties. See `examples/style.json`. CLI options override imported values.

Supported style fields include family, pixel size, numeric or normal/bold weight, italic or oblique style, line height in pixels or as a multiplier, pixel spacing, direction, alignment, nowrap, kerning, feature settings, variation settings and text color. Colors accept hex, numeric RGB/RGBA, black, white and transparent. Compute the cascade, relative units and remaining color names in the CSS component first. The available line width is an input from the layout caller.

## Implementation and limits

The application and library use Rust. Rustybuzz shapes text, Swash rasterizes outlines and bitmap/color glyphs, Wuff decodes web fonts and the Unicode crates handle graphemes, scripts, bidirectional ordering and break opportunities. PNG encoding runs in Rust. There is no runtime dependency on native HarfBuzz, FreeType, Python, Chromium or Firefox. Windows system libraries are used by the executable.

The 54 bundled Noto files contain 63 faces. Local fonts may use TTF, OTF, TTC, WOFF or WOFF2. Coverage depends on the fonts, script and glyph format. Font fallback tries to keep each grapheme intact. Unavailable glyphs can appear as missing boxes. There is no automatic search of installed fonts. This component handles one text style per layout. It preserves explicit line breaks, treats tabs as four spaces, and can break long words at shaping cluster boundaries. It does not implement full CSS whitespace rules, multi-style inline layout, vertical writing, hyphenation, complete emoji coverage or browser-wide font matching. It does not fetch URLs or parse raw CSS. Use trusted fonts here. Downloaded page fonts need a separate validation and isolation layer before integration.

Limits include 256 KiB of UTF-8 text per layout, 8192 lines, 1–512 px font size, a 64 MiB file/declared expanded font size limit and a maximum of 24 million output pixels with at most 32768 pixels per side. A rendering request outside these limits returns an error. Use smaller layout blocks for long pages.

## Build and verify

Use a recent stable Rust toolchain with Cargo. This release was built with Rust 1.100.1. Cargo downloads the locked dependencies on the first build if they are not already cached.

```powershell
cargo test --locked
cargo test --release --locked
cargo clippy --locked --all-targets -- -D warnings
cargo run --release --locked -- --demo --png check.png
cargo run --release --locked --example specimen
```

The integration tests include 58 comparison strings and 272 reference glyphs generated with HarfBuzz 10.2.0. The reference used face index 0 in each named bundled file, UTF-8 input, language und, guessed segment properties, default features and font design units. The four numbers per glyph are ID, horizontal advance, X offset and Y offset. The Rust test converts the Y-axis convention and checks all four values. This covers those fixtures only. It does not measure overall browser compatibility.

The painting tests cover PNG decoding, source-over alpha, clipping, overhangs, color emoji and cache reuse. The WOFF and WOFF2 fixtures repackage Noto Sans Regular using fontTools 4.61.1. The tests compare glyphs and rendered pixels with the bundled TTF. The CLI tests exercise UTF-16 input, invalid options and the demo. See `fonts/LICENSE.txt` and `notices/THIRD-PARTY.txt` for third-party credits and terms.

The Windows executable and test binaries were cross-compiled for x86_64-pc-windows-gnu. The runtime checks used Linux x86-64. Native Windows execution remains unverified.

