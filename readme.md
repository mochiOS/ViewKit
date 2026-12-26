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

For the Linux C shared library, run `cargo rustc --lib --crate-type cdylib --release`. Normal Rust builds only produce the rlib.

Generating the C header additionally requires `cbindgen`:

```sh
cargo install --force cbindgen
./scripts/generate.sh
```

### Native resize diagnostics

Set `VIEWKIT_RENDERER_DIAGNOSTICS` in the application's environment or
pass `--viewkit-renderer-diagnostics` as a launch argument on mochiOS.
ViewKit sends diagnostics to the existing application logger and falls back
to standard error when a logger endpoint is unavailable. Each submitted resize reports the final
coalesced size and renderer mode. It records elapsed guest ticks for the event
queue, buffer creation, layout and frame submission. Draw, render, attach
and commit counters divide the submission work further. The capture includes
numeric timing and geometry. Measure actual screen presentation separately on
the same run to account for compositor and display latency. Normal launches
keep these diagnostics disabled.

### Design and symbol providers

The system appearance selects a `DesignSystem` before constructing a native
application and reapplies it when appearance changes. The default is omochi
with Material Symbols. Settings asks for confirmation before switching to the
in-development Material 3 Expressive design. `Theme::with_symbols` can override
the default symbol family independently. Explicit `Theme::LIGHT` and
`Theme::DARK` retain the legacy appearance for existing callers.

```rust
use viewkit::prelude::*;

let theme = DesignSystem::Material3Expressive.theme(false)
    .with_symbols(SymbolSet::MaterialSymbols);
let search = Button::new("Search").leading_symbol(SymbolName::Search);
```

Run `cargo run --example design_providers` to compare the designs and symbols in
light and dark. Both icon families resolve every public `SymbolName`.

The Material 3 desktop palette uses Material Color Utilities 0.3.0 with a muted blue seed
and neutral grayscale surfaces. Spring parameters are based on the AndroidX
Material 3 tokens at revision `66ea9cc404a424fed77dbc050d7e6d3143ec8a6f`. ViewKit maps
type roles onto the system font stack and uses 28, 36 and 40 logical units for
desktop controls. The touch control height is 48 units. Window chrome and
desktop density are mochiOS adaptations.

Single-choice controls use the shape and spacing of
[Material 3 connected button groups](https://developer.android.com/develop/ui/compose/components/button-group).
The selected option uses a visible check and its own rounded shape. Keyboard
navigation and the radio-group semantics remain common to both design providers.

Run `python3 scripts/check-material3.py --offline` to check the desktop
profile. The report identifies the official reference and test result for
each requirement. Missing evidence makes the command fail. To include guest
checks, supply the built image, its candidate revisions, and the Product Lab
output using `--image`, `--candidate`, and `--lab-evidence`. These inputs
must identify the same clean ViewKit revision and both appearance runs.
The profile and its remaining evidence requirements are in
[`docs/material3-conformance.toml`](docs/material3-conformance.toml).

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
