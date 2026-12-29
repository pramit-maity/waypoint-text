![Waypoint Text and fonts · component 04 · 0.5.0 · Unicode text → Shape glyphs → Glyph masks](media/route.svg)

[Waypoint Browser](https://github.com/pramit-maity/waypoint-browser)  ·  [Where this fits](https://github.com/pramit-maity/waypoint-browser/tree/v0.5.0/components/browser-text)  ·  [Source](src/layout.rs)  ·  [Try it](#try-it)

# Text and fonts

**Shape and rasterize tab titles.** A title can mix Bengali, Arabic and Latin in one short line. This component chooses font faces, orders runs and places glyphs. The desktop shell uses a small embedded font set so that a tab can keep its title even when a site font fails to load.

![Multilingual specimen from the standalone text renderer](examples/text-specimen.png)

*Multilingual specimen from the standalone text renderer.*

## Try it

From this repository’s root, use Rust 1.100.1 with Cargo and the platform build tools. The first build needs registry access.

```sh
cargo run --locked --bin textpaint -- --demo --png sample.png --json sample.json
```

Open `sample.png` beside `sample.json`. Compare the visual positions with the glyph runs, especially where the renderer switches fonts.

Run the library tests with `cargo test --locked --lib`.

## Why Rust here

Rust lets the font collection own the font data while shaping code borrows it across many runs. The renderer can reuse glyph data without handing out pointers to temporary font buffers.

## Limits in 0.5.0

The standalone renderer focuses on horizontal text. Page text uses Parley through layout, and the tab strip embeds a subset of the supplied fonts. Their coverage and line breaks can differ.

## Read the code

Start with [`src/layout.rs`](src/layout.rs) and [`src/render.rs`](src/render.rs). The [original component guide](COMPONENT.md) preserves earlier examples and verification notes. Its references to bundled executables and previous version numbers describe the earlier distribution. This repository contains source.

**AI-assisted development** · Waypoint used AI assistance for implementation, integration and documentation. This component is the `v0.5.0` snapshot of the matching folder in the browser repository.

[← CSS engine](https://github.com/pramit-maity/waypoint-css)  ·  [All twelve components](https://github.com/pramit-maity/waypoint-browser#components)  ·  [Image decoder →](https://github.com/pramit-maity/waypoint-image)
