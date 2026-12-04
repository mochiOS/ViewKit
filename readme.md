# ViewKit

The shared mochiOS component language is documented in [omochi](docs/omochi.md).

ViewKit provides the same Rust and C UI runtime on mochiOS, Linux, and Windows.
The repository is self-contained for desktop builds. Linux uses the shared
`winit`/`wgpu` GPU backend, while Windows uses a `winit` backend with a GPU
renderer powered by `wgpu`/DirectX 12 and falls back to `softbuffer` when a
display list command is not implemented by the GPU path yet. Linux and Windows
load the configured mochiOS UI fonts and may also load fonts installed on the host. Linux supports both Wayland and X11.

## Use from Rust

Add ViewKit directly from its Git repository:

```toml
[dependencies]
viewkit = { git = "https://github.com/mochiOS/ViewKit.git" }
```

Then create an application:

```rust
use viewkit::prelude::*;

struct Hello;

impl App for Hello {
    type Body = Text;

    fn new() -> Self {
        Self
    }

    fn window(&self) -> WindowOptions {
        WindowOptions::new("Hello ViewKit").size(640.0, 400.0)
    }

    fn body(&self, _context: &ViewContext) -> Self::Body {
        Text::new("Hello from ViewKit")
    }
}

fn main() -> Result<(), ViewKitError> {
    viewkit::run::<Hello>()
}
```

Run it normally on Linux or Windows:

```sh
cargo run
```

## Build this repository

```sh
cargo build --release
cargo run --example button
```

Generating the C header additionally requires `cbindgen`:

```sh
cargo install --force cbindgen
./scripts/generate.sh
```

### Button design and symbol providers

`Theme::with_button_design` selects button presentation and
`Theme::with_symbols` selects the tintable icon family. The choices apply
independently. Existing themes use omochi buttons and VK Symbols.

```rust
use viewkit::prelude::*;

let theme = Theme::LIGHT
    .with_button_design(ButtonDesign::Material3Expressive)
    .with_symbols(SymbolSet::MaterialSymbols);
let search = Button::new("Search").leading_symbol(SymbolName::Search);
```

Run `cargo run --example design_providers` to compare the four combinations in
light and dark. The example uses the same button and symbol APIs in every
combination. The bundled Material Symbols subset covers Search, Back and
Expand. VK Symbols supply the other semantic names.

## VK Symbols

ViewKit embeds its standard monochrome symbols from `resources/symbols`. Each
SVG filename is its stable, lowercase, dot-separated identifier, such as
`chevron.left.svg` or `folder.fill.svg`. Symbols use a 24 by 24 canvas and are
automatically validated and exposed as `SymbolName` variants during the build.

```rust
Icon::new(SymbolName::Search)
IconButton::new(SymbolName::ChevronLeft)
    .accessibility_label("Back")
```

Text buttons can include a standard VK Symbol without assembling their own
layout:

```rust
Button::new("New Message")
    .size(ButtonSize::Small)
    .leading_symbol(SymbolName::Pencil)
```

Button owns the icon size, label metrics, padding, spacing, alignment and state
colors. Constrained labels stay on one line and use an ellipsis. Custom `.content()`
remains available for rows and other layouts that supply their own appearance.

`IconName` remains as a deprecated compatibility alias. New code should use
`SymbolName`.

## mochiOS builds

mochiOS has no system font service, so its build supplies font files explicitly
through `VIEWKIT_UI_FONT_PATH` and `VIEWKIT_MONOSPACE_FONT_PATH`. Desktop users do
not need these variables or the surrounding mochiOS source tree.

## License

Please see the [LICENSE](license) file.
