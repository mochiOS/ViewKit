# ViewKit

The shared mochiOS component language is documented in [omochi](docs/omochi.md).

ViewKit provides the same Rust and C UI runtime on mochiOS, Linux, and Windows.
The repository is self-contained for desktop builds. Linux uses the shared
`winit`/`wgpu` GPU backend, while Windows uses a `winit` backend with a GPU
renderer powered by `wgpu`/DirectX 12 and falls back to `softbuffer` when a
display list command is not implemented by the GPU path yet. Linux and Windows
load the configured mochiOS UI fonts and may also load fonts installed on the host. Linux supports both Wayland and X11.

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

## mochiOS builds

mochiOS has no system font service, so its build supplies font files explicitly
through `VIEWKIT_UI_FONT_PATH` and `VIEWKIT_MONOSPACE_FONT_PATH`. Desktop users do
not need these variables or the surrounding mochiOS source tree.

## Guides

- [Using ViewKit from Rust](docs/rust.md)
- [Resize diagnostics and design providers](docs/rendering.md)
- [VK Symbols](docs/symbols.md)
- [License](license)
