#[cfg(any(test, target_os = "mochios"))]
mod clip_mask;
pub mod clipboard;
mod event;
mod font;
#[cfg(any(test, target_os = "windows", target_os = "mochios"))]
mod software_text;
#[cfg(any(test, target_os = "mochios"))]
mod touch;
pub mod input_method;
mod window;

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "mochios")]
pub mod mochios;

#[cfg(target_os = "macos")]
pub mod macos;

pub use event::{ButtonState, Key, KeyModifiers, PlatformEvent, PointerButton, TouchPhase};
pub(crate) use font::{DEFAULT_MONOSPACE_FONT_FAMILY, DEFAULT_UI_FONT_FAMILY, load_platform_fonts};
pub use window::{
    CursorIcon, PlatformApplication, PlatformFileHandle, PlatformWindow, PlatformWindowCommand,
    ProtectedPresentation,
    WindowConfig,
};
