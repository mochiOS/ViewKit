//! # ViewKit
//!
//! ```no_run
//! use viewkit::app::{
//!     App,
//!     ViewContext,
//!     WindowOptions,
//! };
//! use viewkit::components::Text;
//!
//! struct HelloApp;
//!
//! impl App for HelloApp {
//!     type Body = Text;
//!
//!     fn new() -> Self {
//!         Self
//!     }
//!
//!     fn window(&self) -> WindowOptions {
//!         WindowOptions::new("Hello, ViewKit")
//!             .resizable(true)
//!     }
//!
//!     fn body(
//!         &self,
//!         _context: &ViewContext,
//!     ) -> Self::Body {
//!         Text::new("Hello, ViewKit!")
//!     }
//! }
//!
//! fn main() -> Result<(), viewkit::ViewKitError> {
//!     viewkit::run::<HelloApp>()
//! }
//! ```
//!
//! ViewKitは、mochiOS、LinuxおよびWindowsで動作するGUIフレームワークです。
//!
//! 主にKome言語からの利用を想定していますが、Rustから直接利用することもできます。

use crate::geometry::Size;
use crate::renderer::Viewport;
use crate::theme::Theme;
use crate::view::View;

/// Stable identity for a window owned by a running application.
///
/// The initial compatibility window always uses [`WindowId::PRIMARY`]. New
/// windows receive their own IDs from the application runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct WindowId(u64);

impl WindowId {
    pub const PRIMARY: Self = Self(1);

    #[must_use]
    pub const fn from_raw(raw: u64) -> Option<Self> {
        if raw == 0 { None } else { Some(Self(raw)) }
    }

    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Preferred logical size at first launch. A restored window keeps its own bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowProfile {
    Workspace,
    WideTable,
    Sample,
    Schedule,
    Wizard,
    About,
    Message,
    Inspector,
    Desktop,
    ThreePane,
    SplitTable,
    Document,
    Keypad,
    History,
    Browser,
    Chooser,
    Gallery,
}

/// アプリケーションウィンドウの初期設定
///
/// ウィンドウのタイトル、初期サイズ、サイズ変更の可否を指定します。
/// この設定はアプリケーションの起動時にプラットフォームバックエンドへ渡されます。
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    pub(crate) title: String,
    pub(crate) size: Size,
    pub(crate) resizable: bool,
    pub(crate) fullscreen: bool,
    pub(crate) secure_overlay: bool,
    pub(crate) system_modal: bool,
    pub(crate) decoration: Option<crate::decoration::DecorationMode>,
    pub(crate) titlebar: Option<crate::components::TitleBar>,
}

impl WindowOptions {
    /// 指定されたタイトルでウィンドウ設定を作成します。
    ///
    /// 初期サイズはFigma layout foundationから取得し、サイズ変更は有効です。
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        let layout = Theme::current().layout;
        Self {
            title: title.into(),
            size: Size::new(layout.standard_window_width, layout.standard_window_height),
            resizable: true,
            fullscreen: false,
            secure_overlay: false,
            system_modal: false,
            decoration: None,
            titlebar: None,
        }
    }

    /// Select an initial footprint by content role.
    #[must_use]
    pub fn size_profile(self, profile: WindowProfile) -> Self {
        match profile {
            WindowProfile::Workspace => self.size(1040.0, 700.0),
            WindowProfile::WideTable => self.size(1120.0, 669.0),
            WindowProfile::Sample => self.size(720.0, 520.0),
            WindowProfile::Schedule => self.size(1100.0, 730.0),
            WindowProfile::Wizard => self.size(1040.0, 760.0),
            WindowProfile::About => self.size(420.0, 300.0),
            WindowProfile::Message => self.size(360.0, 220.0),
            WindowProfile::Inspector => self.size(880.0, 620.0),
            WindowProfile::Desktop => self.size(1280.0, 800.0),
            WindowProfile::ThreePane => self.size(1080.0, 720.0),
            WindowProfile::SplitTable => self.size(960.0, 640.0),
            WindowProfile::Document => self.size(860.0, 640.0),
            WindowProfile::Keypad => self.size(360.0, 540.0),
            WindowProfile::History => self.size(340.0, 500.0),
            WindowProfile::Browser => self.size(920.0, 640.0),
            WindowProfile::Chooser => self.size(560.0, 280.0),
            WindowProfile::Gallery => self.size(1000.0, 700.0),
        }
    }

    /// ウィンドウの初期サイズを論理ピクセル単位で設定します。
    #[must_use]
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = Size::new(width, height);
        self
    }

    /// Figma layout foundationに基づくコンパクトな初期サイズを使用します。
    #[must_use]
    pub fn compact(mut self) -> Self {
        let layout = Theme::current().layout;
        self.size = Size::new(layout.compact_window_width, layout.compact_window_height);
        self
    }

    /// ユーザーによるウィンドウサイズの変更を許可するか設定します。
    #[must_use]
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// ウィンドウを全画面として扱うか設定します。
    #[must_use]
    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        if fullscreen {
            self.system_modal = false;
        }
        self
    }

    /// mochiOSのsecure overlayとして表示します。
    ///
    /// この指定には`window.secure-overlay` capabilityが必要です。
    #[must_use]
    pub fn secure_overlay(mut self, secure_overlay: bool) -> Self {
        self.secure_overlay = secure_overlay;
        if secure_overlay {
            self.fullscreen = true;
            self.system_modal = false;
        }
        self
    }

    /// mochiOSのシステムモーダルウィンドウとして表示します。
    ///
    /// システム所有のパネル向けで、`window.overlay` capabilityが必要です。
    #[must_use]
    pub fn system_modal(mut self, system_modal: bool) -> Self {
        self.system_modal = system_modal;
        if system_modal {
            self.secure_overlay = false;
            self.fullscreen = false;
        }
        self
    }

    /// Selects system or integrated chrome. An explicit System selection
    /// conflicts with `titlebar`, regardless of builder call order.
    #[must_use]
    pub fn decoration_mode(mut self, mode: crate::decoration::DecorationMode) -> Self {
        self.decoration = Some(mode);
        self
    }

    /// Places normal ViewKit components in the title bar. This implicitly
    /// selects Integrated unless an explicit System selection conflicts.
    #[must_use]
    pub fn titlebar(mut self, bar: crate::components::TitleBar) -> Self {
        self.titlebar = Some(bar);
        self
    }

    /// Returns the effective mode; fullscreen is a separate property.
    pub fn decoration(&self) -> crate::decoration::DecorationMode {
        self.decoration.unwrap_or(if self.titlebar.is_some() {
            crate::decoration::DecorationMode::Integrated
        } else {
            crate::decoration::DecorationMode::System
        })
    }

    /// Validates decoration settings before a native window is created.
    /// Returns ConflictingMode for explicit System with a title bar, or
    /// InvalidHeight for a non-finite or out-of-range title bar height.
    pub fn validate(&self) -> Result<(), crate::decoration::DecorationError> {
        if let Some(bar) = &self.titlebar {
            if self.decoration == Some(crate::decoration::DecorationMode::System) {
                return Err(crate::decoration::DecorationError::ConflictingMode);
            }
            bar.validate()?;
        }
        Ok(())
    }

    /// ウィンドウのタイトルを返します。
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// ウィンドウの初期サイズを返します。
    ///
    /// 戻り値は論理ピクセル単位です。
    #[must_use]
    pub const fn initial_size(&self) -> Size {
        self.size
    }

    /// ユーザーによるウィンドウサイズの変更が許可されているか返します。
    #[must_use]
    pub const fn is_resizable(&self) -> bool {
        self.resizable
    }

    /// 全画面表示を要求しているか返します。
    #[must_use]
    pub const fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    #[must_use]
    pub const fn is_secure_overlay(&self) -> bool {
        self.secure_overlay
    }

    #[must_use]
    pub const fn is_system_modal(&self) -> bool {
        self.system_modal
    }
}

/// Actionの処理中にアプリケーションから
/// ViewKitランタイムへ要求を送るためのコンテキストです。
#[derive(Debug, Default)]
pub struct AppContext {
    rebuild_requested: bool,
    redraw_requested: bool,
    exit_requested: bool,
}

#[allow(unused)]
impl AppContext {
    pub(crate) const fn new() -> Self {
        Self {
            rebuild_requested: false,
            redraw_requested: false,
            exit_requested: false,
        }
    }

    /// Viewツリーの再構築を要求します。
    pub fn request_rebuild(&mut self) {
        self.rebuild_requested = true;
        self.redraw_requested = true;
    }

    /// 現在のViewツリーの再描画を要求します。
    pub fn request_redraw(&mut self) {
        self.redraw_requested = true;
    }

    /// アプリケーションの終了を要求します。
    pub fn exit(&mut self) {
        self.exit_requested = true;
    }

    pub(crate) fn take_rebuild_requested(&mut self) -> bool {
        std::mem::take(&mut self.rebuild_requested)
    }

    pub(crate) fn take_redraw_requested(&mut self) -> bool {
        std::mem::take(&mut self.redraw_requested)
    }

    pub(crate) fn take_exit_requested(&mut self) -> bool {
        std::mem::take(&mut self.exit_requested)
    }
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self::new("ViewKit")
    }
}

/// Viewツリーを構築するときに利用できるコンテキストです。
///
/// 現在のウィンドウサイズや表示倍率など、Viewの構築に必要な
/// 実行環境の情報を提供します。
///
/// `ViewContext`はViewKitランタイムによって生成されます。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewContext {
    viewport: Viewport,
    environment: crate::environment::WindowEnvironment,
}

impl ViewContext {
    /// Viewコンテキストを作成します。
    ///
    /// この関数はViewKitランタイムからのみ使用されます。
    pub(crate) const fn new(viewport: Viewport) -> Self {
        Self {
            viewport,
            environment: crate::environment::WindowEnvironment {
                input_mode: crate::environment::InputMode::Pointer,
                safe_area: crate::edge_insets::EdgeInsets::ZERO,
                keyboard_occlusion: None,
            },
        }
    }

    pub(crate) fn with_environment(
        mut self,
        environment: crate::environment::WindowEnvironment,
    ) -> Self {
        self.environment = environment;
        self
    }
    /// アプリが明示的な適応に使用できるウィンドウ環境。
    pub const fn environment(&self) -> crate::environment::WindowEnvironment {
        self.environment
    }

    /// ウィンドウの論理サイズを返します。
    ///
    /// 戻り値は表示倍率適用前の論理ピクセル単位です。
    #[must_use]
    pub const fn size(&self) -> Size {
        self.viewport.logical_size
    }

    /// ウィンドウの表示倍率を返します。
    ///
    /// たとえば、論理ピクセルと物理ピクセルが同じ場合は`1.0`です。
    #[must_use]
    pub const fn scale_factor(&self) -> f64 {
        self.viewport.scale_factor
    }

    /// 現在のViewportを返します。
    ///
    /// ViewKit内部のレイアウト処理およびイベント配送で使用されます。
    #[allow(unused)]
    pub(crate) const fn viewport(&self) -> Viewport {
        self.viewport
    }
}

/// ViewKitアプリケーションを定義するトレイトです。
///
/// アプリケーションは[`new`](App::new)で初期状態を作成し、
/// [`body`](App::body)で表示するViewツリーを宣言します。
///
/// プラットフォーム固有のイベントループ、レイアウト、描画処理は
/// ViewKitによって管理されます。
pub trait App: Sized + 'static {
    /// アプリケーションが構築するルートViewの型です。
    type Body: View + 'static;

    /// アプリケーションの初期状態を作成します。
    fn new() -> Self;

    /// アプリケーションウィンドウの初期設定を返します。
    fn window(&self) -> WindowOptions {
        WindowOptions::default()
    }

    /// Returns the configuration for a specific application window.
    ///
    /// Existing single-window apps can continue implementing [`Self::window`].
    fn window_for(&self, _window: WindowId) -> WindowOptions {
        self.window()
    }

    /// Receives the platform's protected control geometry and window state.
    /// Called on negotiation or actual state/scale changes, never for an
    /// ordinary title bar component update with unchanged chrome properties.
    fn decoration_changed(
        &mut self,
        _window: WindowId,
        _layout: crate::decoration::DecorationLayout,
    ) {
    }

    /// Reports a failed decoration negotiation. The previous protected chrome
    /// remains in effect. Change the window options before retrying.
    fn decoration_failed(&mut self, _window: WindowId, error: crate::decoration::DecorationError) {
        eprintln!("[ViewKit] decoration: {error}");
    }

    /// Binds a window to an existing broker-issued presentation request.
    /// The compositor independently checks ownership, focus and scanout.
    /// The property is read for each frame. Dismiss a retired broker request
    /// before clearing or replacing its binding; these fields are not grants.
    fn protected_presentation_for_window(
        &self,
        _window: WindowId,
    ) -> Option<crate::platform::ProtectedPresentation> {
        None
    }

    /// A revoked or expired binding could not be installed. Retire the
    /// question; a rendered frame alone must never authorize its actions.
    fn protected_presentation_failed(&mut self, _window: WindowId) {}

    /// Overrides the system appearance theme for this application.
    ///
    /// Returning `None` follows the platform Light/Dark preference. Because
    /// this method is consulted during rebuilds, a theme stored in [`crate::state::State`]
    /// can drive an in-app appearance picker without bypassing design tokens.
    fn theme(&self) -> Option<Theme> {
        None
    }

    /// 現在のアプリケーション状態からルートViewを構築します。
    fn body(&self, context: &ViewContext) -> Self::Body;

    /// Builds the view hierarchy for a specific application window.
    ///
    /// Existing single-window apps can continue implementing [`Self::body`].
    fn body_for(&self, _window: WindowId, context: &ViewContext) -> Self::Body {
        self.body(context)
    }

    /// Platform固有の補助messageを処理します。
    fn handle_platform_message(&mut self, _message: &[u8]) -> bool {
        false
    }

    /// Handles a platform message carrying explicitly delegated file handles.
    fn handle_platform_message_with_handles(
        &mut self,
        message: &[u8],
        _handles: &mut [crate::platform::PlatformFileHandle],
    ) -> bool {
        self.handle_platform_message(message)
    }

    /// Returns the next UI-thread update deadline for this window, without
    /// requesting a frame. Return a stable deadline, or None to stop updates.
    fn next_update_at(&self, _window: WindowId) -> Option<std::time::Instant> {
        None
    }

    /// Runs once when the deadline is due. Advance or clear the deadline
    /// before returning. Return true only when the window needs repainting.
    fn update_window(&mut self, _window: WindowId) -> bool {
        false
    }

    /// Called once after the platform successfully presents the first frame.
    fn first_frame_presented(&mut self) {}

    /// ウィンドウを閉じる要求、またはアプリ全体の終了要求を受け入れるか返します。
    ///
    /// 未保存のDocumentなどがあるアプリケーションは`false`を返し、確認UIを
    /// 表示できます。処理中の終了を保留する場合にも使えます。
    /// 全体終了を拒否した要求は自動再試行しません。既定はtrueです。
    fn close_requested(&mut self) -> bool {
        true
    }

    /// Asks whether a specific application window may close.
    ///
    /// Returning `false` keeps that window alive, allowing a document or
    /// controller to present an asynchronous save confirmation.
    fn close_requested_for_window(&mut self, _window: WindowId) -> bool {
        self.close_requested()
    }

    /// Called when the user activates a running application with no windows.
    fn reopened(&mut self) {}

    /// Called after the persisted system appearance has changed.
    fn appearance_changed(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::{WindowOptions, WindowProfile};

    #[test]
    fn window_profiles_only_set_initial_bounds() {
        let options = WindowOptions::default().system_modal(true)
            .size_profile(WindowProfile::Workspace);
        assert!(options.is_system_modal());
        assert_eq!(options.initial_size(), super::Size::new(1040.0, 700.0));
        assert_eq!(options.size(500.0, 300.0).initial_size(), super::Size::new(500.0, 300.0));
    }

    #[test]
    fn exclusive_system_window_roles_follow_the_last_builder_call() {
        let modal = WindowOptions::default()
            .secure_overlay(true)
            .system_modal(true);
        assert!(modal.is_system_modal());
        assert!(!modal.is_secure_overlay());
        assert!(!modal.is_fullscreen());

        let fullscreen = WindowOptions::default().system_modal(true).fullscreen(true);
        assert!(fullscreen.is_fullscreen());
        assert!(!fullscreen.is_system_modal());
    }
}
