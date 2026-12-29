![Waypoint Text and fonts · component 04 · 0.5.0 · Unicode text → Shape glyphs → Glyph masks](media/route.svg)

[Waypoint Browser](https://github.com/pramit-maity/waypoint-browser)  ·  [Where this fits](https://github.com/pramit-maity/waypoint-browser/tree/main/components/browser-text)  ·  [Source](src/layout.rs)  ·  [Why Rust](#why-rust)  ·  [Try it](#try-it)  ·  [Contribute](CONTRIBUTING.md)  ·  [License](LICENSE)

# Text and fonts

**Shape and rasterize tab titles.** A title can mix Bengali, Arabic and Latin in one short line. This component chooses font faces, orders runs and places glyphs. The desktop shell uses a small embedded font set so that a tab can keep its title even when a site font fails to load.

![Multilingual specimen from the standalone text renderer](examples/text-specimen.png)

*Multilingual specimen from the standalone text renderer.*

## Why Rust

**Why can one visible character take several glyphs?**

A Bengali syllable may combine several Unicode code points. Arabic text may run in the opposite direction from a Latin name on the same line. [The layout code](src/layout.rs) records the source byte ranges, direction and positions of the glyphs it produces.

[The renderer](src/render.rs) borrows a font collection and a completed layout while it updates its own glyph cache. Rust lets the cache change without giving the drawing code permission to rewrite the input text or its layout.

### Why it matters

Repeated glyphs can reuse rasterized results. The layout also retains enough information to map a point on a line back to the corresponding text cluster.

## Try it

From this repository’s root, use Rust 1.100.1 with Cargo and the platform build tools. The first build needs registry access.

```sh
cargo run --locked --bin textpaint -- --demo --png sample.png --json sample.json
```

Open `sample.png` beside `sample.json`. Compare the visual positions with the glyph runs, especially where the renderer switches fonts.

Run the library tests with `cargo test --locked --lib`.

## Limits in 0.5.0

The standalone renderer focuses on horizontal text. Page text uses Parley through layout, and the tab strip embeds a subset of the supplied fonts. Their coverage and line breaks can differ.

## Read the code

Start with [`src/layout.rs`](src/layout.rs) and [`src/render.rs`](src/render.rs). The [original component guide](COMPONENT.md) preserves earlier examples and verification notes. Its references to bundled executables and previous version numbers describe the earlier distribution. This repository contains source.

## Contributing

Contributions are welcome. Add a mixed Bengali and Latin example. Check a hit near the start and end of a cluster, then include the expected byte ranges.

[Contribution guide](CONTRIBUTING.md) · [Report an issue](https://github.com/pramit-maity/waypoint-text/issues) · [License](LICENSE)

**[Waypoint Community License 1.0](LICENSE)** · You can build, modify, contribute and share original Waypoint code for free with credit. Identify your changes and keep the license. Selling copies or including them in a paid product requires separate written permission. You may only claim authorship of your own work. This is a source-available license. Separate licenses continue to govern third-party material.

See this component in the [Waypoint 0.5.0 source tree](https://github.com/pramit-maity/waypoint-browser/tree/main/components/browser-text).

[← CSS engine](https://github.com/pramit-maity/waypoint-css)  ·  [All twelve components](https://github.com/pramit-maity/waypoint-browser#components)  ·  [Image decoder →](https://github.com/pramit-maity/waypoint-image)
