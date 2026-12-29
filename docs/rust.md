# Using ViewKit from Rust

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
