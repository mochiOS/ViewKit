pub mod accessibility;
pub mod animation;
pub mod app;
pub mod appearance;
mod backdrop;
pub mod command;
pub mod components;
pub mod continuous_corner;
mod contour;
pub mod dispatch;
pub mod draw_command;
pub mod edge_insets;
pub mod environment;
pub mod event;
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub mod ffi;
pub mod font;
pub mod geometry;
#[cfg(any(target_os = "linux", target_os = "mochios", test))]
mod gpu_clip;
pub mod image;
mod image_sampling;
pub mod layout;
pub mod omochi;
pub mod platform;
pub mod prelude;
pub mod renderer;
pub mod runtime;
pub mod software_keyboard;
pub mod state;
pub mod svg;
pub mod system_icon;
pub mod theme;
pub mod typography;
pub mod view;

pub use runtime::{
    DocumentConfirmationLabels, ViewKitError, close_window, key_window, main_window,
    request_alert_window, request_close_key_window, request_close_window,
    request_confirmation_window, request_document_confirmation_window,
    request_document_confirmation_window_with_labels, request_exit, request_new_window, run,
};

/// Platform-protected window decoration configuration and gestures.
pub mod decoration;
