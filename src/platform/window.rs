//! プラットフォームウィンドウの共通インターフェースを定義

use crate::accessibility::AccessibilityNode;
use crate::app::WindowId;
use crate::draw_command::DisplayList;
use crate::event::ContextMenuRequest;
use crate::geometry::{Rect, Size};
use crate::platform::event::PlatformEvent;
use crate::renderer::Viewport;
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub enum CursorIcon {
    #[default]
    Default,
    Pointer,
    Text,
    EwResize,
    NsResize,
    NwseResize,
    NeswResize,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub struct WindowConfig {
    pub title: String,
    pub size: Size,
    pub resizable: bool,
    pub fullscreen: bool,
    pub secure_overlay: bool,
    pub system_modal: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlatformWindowCommand {
    Open { id: WindowId, config: WindowConfig },
    Close { id: WindowId },
    RequestClose { id: WindowId },
    Redraw { id: WindowId },
}

/// A broker-issued request to bind this window to a protected presentation.
/// These fields identify the request; they do not authorize or prove display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtectedPresentation {
    pub ticket: u64,
    pub challenge: [u8; 32],
    pub display: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PlatformFileHandle {
    handle: u32,
    rights: u64,
}

impl PlatformFileHandle {
    pub(crate) const fn from_raw(handle: u32, rights: u64) -> Self {
        Self { handle, rights }
    }

    pub const fn handle(&self) -> u32 {
        self.handle
    }

    pub const fn rights(&self) -> u64 {
        self.rights
    }

    /// Moves this received handle out of its delivery batch.
    ///
    /// Handles left in the batch are closed automatically when dispatch ends.
    pub fn take(&mut self) -> Option<Self> {
        (self.handle != 0).then(|| core::mem::take(self))
    }
}

impl Default for PlatformFileHandle {
    fn default() -> Self {
        Self {
            handle: 0,
            rights: 0,
        }
    }
}

impl Drop for PlatformFileHandle {
    fn drop(&mut self) {
        if self.handle == 0 {
            return;
        }
        #[cfg(target_os = "mochios")]
        {
            let _ = mochi_user_platform::handle::close(self.handle);
        }
        self.handle = 0;
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: String::from("ViewKit"),
            size: Size::new(800.0, 600.0),
            resizable: true,
            fullscreen: false,
            secure_overlay: false,
            system_modal: false,
        }
    }
}

pub trait PlatformWindow {
    /// Negotiates chrome only when mode, dimensions, scale or theme changes.
    /// Unsupported integrated chrome fails closed, preserving system controls.
    fn configure_decoration(
        &self,
        config: crate::decoration::DecorationConfig,
    ) -> Result<crate::decoration::DecorationLayout, crate::decoration::DecorationError> {
        if config.mode == crate::decoration::DecorationMode::System {
            Ok(crate::decoration::DecorationLayout::default())
        } else {
            Err(crate::decoration::DecorationError::Unsupported)
        }
    }

    /// Current platform geometry, updated by state or scale notifications.
    fn decoration_layout(&self) -> Option<crate::decoration::DecorationLayout> {
        None
    }

    /// Returns the token for the primary press currently being dispatched.
    /// Backends must clear it immediately after dispatch, including releases.
    fn input_serial(&self) -> u64 {
        0
    }

    /// Starts a gesture after validating the current platform input token.
    fn begin_window_interaction(
        &self,
        _serial: u64,
        _operation: crate::decoration::WindowInteraction,
    ) -> bool {
        false
    }

    fn id(&self) -> WindowId;

    fn request_redraw(&self);

    fn set_title(&self, title: &str);

    /// Requests that this window become the frontmost key window.
    fn activate(&self) {}

    /// Temporarily gives a privileged panel keyboard ownership, or releases
    /// its existing capture. Unsupported acquisition fails closed.
    fn set_keyboard_capture(&self, captured: bool) -> bool {
        !captured
    }

    fn viewport(&self) -> Viewport;

    fn set_cursor(&self, cursor: CursorIcon) {
        let _ = cursor;
    }

    fn show_context_menu(&self, request: &ContextMenuRequest) -> bool {
        let _ = request;
        false
    }

    /// Publishes the complete accessibility snapshot for this window.
    /// Platform bridges may translate it to their native accessibility API.
    fn update_accessibility(&self, nodes: &[AccessibilityNode]) {
        let _ = nodes;
    }

    /// Reports whether a focused editable control can receive software keys.
    fn set_text_input_active(&self, _active: bool) {}
}

pub trait PlatformApplication {
    /// Returns the current broker-issued binding before presenting a frame.
    fn protected_presentation(&self, _window: WindowId) -> Option<ProtectedPresentation> {
        None
    }
    fn protected_presentation_failed(&mut self, _window: WindowId) {}
    /// ワーカーから予約されたUI処理を、イベントループの所有スレッドで実行します。
    ///
    /// 処理があればtrueを返します。バックエンドは描画前と待機前に呼びます。
    /// このメソッドはブロックするワーカーの終了待ちを行いません。
    fn process_ui_notifications(&mut self) -> bool {
        false
    }

    fn handle_event(&mut self, event: PlatformEvent, window: &dyn PlatformWindow);

    /// Asks the application whether the platform window may close.
    ///
    /// Closing a window is deliberately separate from terminating the
    /// application. Multi-window backends remove only the accepted window;
    /// [`Self::exit_requested`] remains the application-wide termination path.
    fn should_close_window(&mut self, window: &dyn PlatformWindow) -> bool {
        self.handle_event(PlatformEvent::CloseRequested, window);
        true
    }

    fn take_window_commands(&mut self) -> Vec<PlatformWindowCommand> {
        Vec::new()
    }

    fn handle_platform_message(&mut self, _message: &[u8]) -> bool {
        false
    }

    fn handle_platform_message_with_handles(
        &mut self,
        message: &[u8],
        _handles: &mut [PlatformFileHandle],
    ) -> bool {
        self.handle_platform_message(message)
    }

    fn first_frame_presented(&mut self) {}

    /// Reopens the application's main window after external activation.
    fn reopen(&mut self) {}

    fn draw(&mut self, window: &dyn PlatformWindow, display_list: &mut DisplayList) -> Rect {
        let _ = display_list;
        window.viewport().logical_bounds()
    }

    fn next_update_at(&self, _window: WindowId) -> Option<Instant> {
        None
    }

    fn update_if_due(&mut self, _window: WindowId, _now: Instant) -> bool {
        false
    }

    fn next_redraw_at(&self, _window: WindowId) -> Option<Instant> {
        None
    }

    fn accessibility_nodes(&self, _window: WindowId) -> &[AccessibilityNode] {
        &[]
    }

    fn reload_appearance(&mut self) -> bool {
        false
    }

    fn interface_scale_factor(&self) -> f64 {
        1.0
    }

    fn exit_requested(&self) -> bool {
        false
    }

    /// UIスレッドでアプリ全体の終了要求を確認し、今回終了してよい場合にtrueを返します。
    ///
    /// バックエンドはイベント処理後、終了する直前に呼びます。既定では
    /// exit_requestedに従います。確認を保留する実装はfalseを返してください。
    fn should_exit(&mut self) -> bool {
        self.exit_requested()
    }
}
