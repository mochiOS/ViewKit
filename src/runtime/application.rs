#![allow(clippy::missing_const_for_thread_local)]

//! ViewKitアプリケーションとプラットフォームバックエンドをガッッッッタイ！します

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::accessibility::AccessibilityNode;
use crate::app::{App, ViewContext, WindowId};
use crate::appearance::AppearanceSettings;
use crate::command::CommandStatus;
use crate::components::{
    BorderStyle, Button, ButtonSize, ButtonStyle, Dialog, HStack, Icon, Padding, Rectangle,
    RectangleColor, Scroll,
    SymbolName, Text, VStack,
};
use crate::draw_command::{DisplayList, DrawCommand};
use crate::event::{ContextMenuRequest, EventContext, EventDispatcher, RedrawRequest};
use crate::geometry::{Point, Rect};
use crate::layout::{StackAlignment, StackDistribution, StackGap, ViewExt};
use crate::platform::{
    ButtonState, Key, PlatformApplication, PlatformEvent, PlatformWindow, PlatformWindowCommand,
    PointerButton, WindowConfig,
};
use crate::renderer::Viewport;
use crate::state::take_state_changed;
use crate::theme::{ShadowStyle, Theme};
use crate::typography::TextMeasurer;
use crate::view::{PaintContext, RedrawSchedule, View};

thread_local! {
    static EXIT_REQUESTED: Cell<bool> = const { Cell::new(false) };
    static WINDOW_REQUESTS: RefCell<Vec<WindowRequest>> = const { RefCell::new(Vec::new()) };
    static KEY_WINDOW: Cell<Option<WindowId>> = const { Cell::new(None) };
    static MAIN_WINDOW: Cell<Option<WindowId>> = const { Cell::new(None) };
}

static NEXT_WINDOW_ID: AtomicU64 = AtomicU64::new(WindowId::PRIMARY.raw() + 1);

enum WindowRequest {
    Open(WindowId),
    Alert {
        id: WindowId,
        title: String,
        message: String,
        on_dismiss: Box<dyn FnOnce()>,
    },
    Confirmation {
        id: WindowId,
        title: String,
        message: String,
        actions: Vec<RuntimeDialogAction>,
    },
    Close(WindowId),
    RequestClose(WindowId),
}

/// 現在のViewKitアプリケーションへ正常終了を要求します。
///
/// UIスレッドでApp::close_requestedの確認を通し、許可された場合に
/// WindowやSurfaceを破棄して[`run`]を返します。拒否時は要求を取り消し、
/// 処理完了後に自動終了しません。必要なら改めて要求してください。
pub fn request_exit() {
    EXIT_REQUESTED.with(|requested| requested.set(true));
}

/// Requests a new application window and returns its stable identity.
///
/// The application's [`App::window_for`] and [`App::body_for`] hooks provide
/// the configuration and content when the platform creates the window.
pub fn request_new_window() -> WindowId {
    let raw = NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed).max(2);
    let id = WindowId::from_raw(raw).expect("allocated window IDs are non-zero");
    WINDOW_REQUESTS.with(|requests| requests.borrow_mut().push(WindowRequest::Open(id)));
    id
}

/// Presents a compact, frontmost error window managed by the ViewKit runtime.
///
/// Unlike an application-defined window, this window does not require the
/// application's `Body` type to represent alert content.
pub fn request_alert_window(
    title: impl Into<String>,
    message: impl Into<String>,
    on_dismiss: impl FnOnce() + 'static,
) -> WindowId {
    let raw = NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed).max(2);
    let id = WindowId::from_raw(raw).expect("allocated window IDs are non-zero");
    WINDOW_REQUESTS.with(|requests| {
        requests.borrow_mut().push(WindowRequest::Alert {
            id,
            title: title.into(),
            message: message.into(),
            on_dismiss: Box::new(on_dismiss),
        });
    });
    id
}

/// Text for the three standard actions in a document confirmation.
pub struct DocumentConfirmationLabels {
    pub save: String,
    pub discard: String,
    pub cancel: String,
}

impl Default for DocumentConfirmationLabels {
    fn default() -> Self {
        Self {
            save: String::from("Save"),
            discard: String::from("Don't Save"),
            cancel: String::from("Cancel"),
        }
    }
}

/// Presents a frontmost unsaved-changes window with Save, Don't Save, and
/// Cancel actions. Closing the window is equivalent to choosing Cancel.
pub fn request_document_confirmation_window(
    title: impl Into<String>,
    message: impl Into<String>,
    on_save: impl FnOnce() + 'static,
    on_discard: impl FnOnce() + 'static,
    on_cancel: impl FnOnce() + 'static,
) -> WindowId {
    request_document_confirmation_window_with_labels(
        title,
        message,
        DocumentConfirmationLabels::default(),
        on_save,
        on_discard,
        on_cancel,
    )
}

/// Presents the standard document confirmation with labels supplied by the caller.
/// Enter keeps the Save action. Escape and closing the window invoke Cancel.
pub fn request_document_confirmation_window_with_labels(
    title: impl Into<String>,
    message: impl Into<String>,
    labels: DocumentConfirmationLabels,
    on_save: impl FnOnce() + 'static,
    on_discard: impl FnOnce() + 'static,
    on_cancel: impl FnOnce() + 'static,
) -> WindowId {
    queue_confirmation(
        title.into(),
        message.into(),
        vec![
            RuntimeDialogAction::new(labels.cancel, false, on_cancel),
            RuntimeDialogAction::new(labels.discard, false, on_discard),
            RuntimeDialogAction::new(labels.save, true, on_save),
        ],
    )
}

/// Requests a two-action warning. Enter confirms, Escape and closing cancel.
/// The selected callback runs once after the native window closes.
pub fn request_confirmation_window(
    title: impl Into<String>,
    message: impl Into<String>,
    confirm: impl Into<String>,
    cancel: impl Into<String>,
    on_confirm: impl FnOnce() + 'static,
    on_cancel: impl FnOnce() + 'static,
) -> WindowId {
    queue_confirmation(
        title.into(),
        message.into(),
        vec![
            RuntimeDialogAction::new(cancel.into(), false, on_cancel),
            RuntimeDialogAction::new(confirm.into(), true, on_confirm),
        ],
    )
}

fn queue_confirmation(
    title: String,
    message: String,
    actions: Vec<RuntimeDialogAction>,
) -> WindowId {
    let raw = NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed).max(2);
    let id = WindowId::from_raw(raw).expect("allocated window IDs are non-zero");
    WINDOW_REQUESTS.with(|requests| {
        requests.borrow_mut().push(WindowRequest::Confirmation {
            id,
            title,
            message,
            actions,
        });
    });
    id
}

/// Requests that a specific application window close.
pub fn request_close_window(window: WindowId) {
    WINDOW_REQUESTS.with(|requests| {
        requests
            .borrow_mut()
            .push(WindowRequest::RequestClose(window));
    });
}

/// Closes a window after the application has already approved the operation.
/// Most callers should use [`request_close_window`].
pub fn close_window(window: WindowId) {
    WINDOW_REQUESTS.with(|requests| requests.borrow_mut().push(WindowRequest::Close(window)));
}

/// Requests that the current key window close.
pub fn request_close_key_window() {
    if let Some(window) = key_window().or_else(main_window) {
        request_close_window(window);
    }
}

/// Returns the window currently receiving keyboard input.
pub fn key_window() -> Option<WindowId> {
    KEY_WINDOW.with(Cell::get)
}

/// Returns the application's main document window.
pub fn main_window() -> Option<WindowId> {
    MAIN_WINDOW.with(Cell::get)
}

fn exit_requested() -> bool {
    EXIT_REQUESTED.with(Cell::get)
}

fn reset_exit_request() {
    EXIT_REQUESTED.with(|requested| requested.set(false));
    WINDOW_REQUESTS.with(|requests| requests.borrow_mut().clear());
    KEY_WINDOW.with(|window| window.set(None));
    MAIN_WINDOW.with(|window| window.set(None));
}

/// `App`をプラットフォームバックエンド上で実行するランタイムです。
pub(crate) struct ApplicationRuntime<A>
where
    A: App,
{
    app: A,
    theme: Theme,
    appearance: AppearanceSettings,
    windows: BTreeMap<WindowId, WindowRuntime<A::Body>>,
    pending_window_commands: Vec<PlatformWindowCommand>,
    deferred_dialog_callbacks: Vec<Box<dyn FnOnce()>>,
}

struct WindowRuntime<Body> {
    environment: crate::environment::WindowEnvironment,
    root: Option<crate::components::DecoratedRoot<Body>>,
    root_invalid: bool,
    pending_window_drag: Option<(u64, Point)>,
    decoration_config: Option<(crate::decoration::DecorationConfig, f64, bool)>,
    decoration_layout: crate::decoration::DecorationLayout,
    retired_roots: Vec<(crate::components::DecoratedRoot<Body>, Rect)>,
    alert: Option<RuntimeAlert>,
    viewport: Option<Viewport>,
    text_measurer: TextMeasurer,
    accessibility_nodes: Vec<AccessibilityNode>,
    command_statuses: Vec<CommandStatus>,
    title: String,
    event_dispatcher: EventDispatcher,
    redraw_schedule: RedrawSchedule,
    pending_redraw: RedrawRequest,
    fallback_context_menu: Option<FallbackContextMenu>,
    window_active: bool,
}

struct RuntimeAlert {
    actions: Vec<RuntimeDialogAction>,
    view: Box<dyn View>,
    selected_action: Rc<Cell<Option<usize>>>,
    default_action: usize,
}

struct RuntimeDialogAction {
    label: String,
    prominent: bool,
    callback: Option<Box<dyn FnOnce()>>,
}

impl RuntimeDialogAction {
    fn new(label: String, prominent: bool, callback: impl FnOnce() + 'static) -> Self {
        Self {
            label,
            prominent,
            callback: Some(Box::new(callback)),
        }
    }
}

fn alert_size(theme: &Theme, scale: f32, message: &str, width: f32) -> crate::geometry::Size {
    use crate::view::{Constraints, MeasureContext};
    use crate::geometry::Size;
    let mut measurer = TextMeasurer::new();
    measurer.set_font_scale(scale);
    let padding = theme.dialog.padding * 2.0;
    let available = width - padding - 42.0 - theme.spacing.large;
    let text = Text::body(message.to_owned()).measure(
        Constraints::loose(Size::new(available, 300.0)),
        &mut MeasureContext { theme, typography: &theme.typography, text_measurer: &mut measurer },
    );
    let body = (text.height + theme.spacing.small).max(42.0);
    Size::new(width, (body + padding + theme.spacing.medium + theme.controls.touch_height).ceil())
}

fn runtime_alert_view(
    title: &str,
    message: &str,
    symbol: SymbolName,
    actions: &[RuntimeDialogAction],
    selected_action: Rc<Cell<Option<usize>>>,
    escape_action: usize,
) -> Box<dyn View> {
    let button_row = actions.iter().enumerate().fold(
        HStack::new()
            .gap(StackGap::Small)
            .alignment(StackAlignment::Center)
            .distribution(StackDistribution::End),
        |row, (index, action)| {
            let selection = Rc::clone(&selected_action);
            let style = if action.prominent {
                ButtonStyle::Primary
            } else {
                ButtonStyle::Standard
            };
            row.child(
                Button::new(action.label.as_str())
                    .size(ButtonSize::Medium)
                    .style(style)
                    .on_click(move || selection.set(Some(index))),
            )
        },
    );

    let text_column = VStack::new()
        .alignment(StackAlignment::Stretch)
        .child(Text::body(message.to_owned()));

    let content = VStack::new()
        .gap(StackGap::Medium)
        .alignment(StackAlignment::Stretch)
        .child(
            HStack::new()
                .gap(StackGap::Large)
                .alignment(StackAlignment::Stretch)
                .child(
                    Icon::new(symbol)
                        .size(42.0)
                        .color(Theme::current().colors.destructive)
                        .frame(42.0, 42.0),
                )
                .child(
                    Scroll::vertical(
                        Padding::only(0.0, Theme::current().spacing.small, 0.0, 0.0)
                            .content(text_column),
                    )
                    .layout()
                    .flex_grow(1.0),
                )
                .layout()
                .flex_grow(1.0),
        )
        .child(button_row.layout().flex_shrink(0.0));

    let dismiss_selection = selected_action;
    Box::new(
        Dialog::new()
            .accessibility_label(title.to_owned())
            .on_dismiss(move || dismiss_selection.set(Some(escape_action)))
            .content(content),
    )
}

impl<Body> WindowRuntime<Body> {
    fn new(title: String, appearance: &AppearanceSettings) -> Self {
        let mut text_measurer = TextMeasurer::new();
        text_measurer.set_font_scale(appearance.font_scale());
        Self {
            root: None,
            root_invalid: false,
            pending_window_drag: None,
            decoration_config: None,
            decoration_layout: crate::decoration::DecorationLayout::default(),
            retired_roots: Vec::new(),
            alert: None,
            viewport: None,
            environment: crate::environment::WindowEnvironment {
                input_mode: crate::environment::InputMode::process_preference(),
                ..Default::default()
            },
            text_measurer,
            accessibility_nodes: Vec::new(),
            command_statuses: Vec::new(),
            title,
            event_dispatcher: EventDispatcher::new(),
            redraw_schedule: RedrawSchedule::new(),
            pending_redraw: RedrawRequest::None,
            fallback_context_menu: None,
            window_active: false,
        }
    }

    fn new_alert(
        title: String,
        message: String,
        on_dismiss: Box<dyn FnOnce()>,
        appearance: &AppearanceSettings,
    ) -> Self {
        let mut window = Self::new(title.clone(), appearance);
        let actions = vec![RuntimeDialogAction {
            label: String::from("OK"),
            prominent: true,
            callback: Some(on_dismiss),
        }];
        let selected_action = Rc::new(Cell::new(None));
        let view = runtime_alert_view(
            &title,
            &message,
            SymbolName::Error,
            &actions,
            Rc::clone(&selected_action),
            0,
        );
        window.alert = Some(RuntimeAlert {
            actions,
            view,
            selected_action,
            default_action: 0,
        });
        window
    }

    fn new_confirmation(
        title: String,
        message: String,
        actions: Vec<RuntimeDialogAction>,
        appearance: &AppearanceSettings,
    ) -> Self {
        let mut window = Self::new(title.clone(), appearance);
        let selected_action = Rc::new(Cell::new(None));
        let view = runtime_alert_view(
            &title,
            &message,
            SymbolName::Warning,
            &actions,
            Rc::clone(&selected_action),
            0,
        );
        window.alert = Some(RuntimeAlert {
            actions,
            view,
            selected_action,
            default_action: 0,
        });
        window
    }
}

struct FallbackContextMenu {
    request: ContextMenuRequest,
    pointer: Option<Point>,
}

impl<A> ApplicationRuntime<A>
where
    A: App,
{
    #[cfg(test)]
    pub(crate) fn new(app: A) -> Self {
        let window_title = app.window_for(WindowId::PRIMARY).title().to_owned();
        Self::with_startup_appearance(app, window_title, AppearanceSettings::load())
    }

    fn with_startup_appearance(
        app: A,
        window_title: String,
        appearance: AppearanceSettings,
    ) -> Self {
        reset_exit_request();
        let theme = appearance.resolve_theme(app.theme());
        Theme::set_current(theme);
        let mut windows = BTreeMap::new();
        windows.insert(
            WindowId::PRIMARY,
            WindowRuntime::new(window_title, &appearance),
        );
        MAIN_WINDOW.with(|window| window.set(Some(WindowId::PRIMARY)));
        Self {
            app,
            theme,
            appearance,
            windows,
            pending_window_commands: Vec::new(),
            deferred_dialog_callbacks: Vec::new(),
        }
    }

    fn ensure_window(&mut self, id: WindowId) {
        if self.windows.contains_key(&id) {
            return;
        }
        let title = self.app.window_for(id).title().to_owned();
        self.windows
            .insert(id, WindowRuntime::new(title, &self.appearance));
    }

    fn sync_title(&mut self, window: &dyn PlatformWindow, title: &str) {
        let state = self.windows.get_mut(&window.id()).expect("window was ensured");
        if state.alert.is_none() && state.title != title {
            window.set_title(title);
            title.clone_into(&mut state.title);
        }
    }

    fn sync_decoration(&mut self, window: &dyn PlatformWindow) {
        let id = window.id();
        self.ensure_window(id);
        let state = &self.windows[&id];
        if state.root.is_some()
            && !state.root_invalid
            && state.viewport == Some(window.viewport())
            && !crate::state::has_state_changed()
        {
            if let Some(layout) = window.decoration_layout() {
                if layout != state.decoration_layout {
                    let state = self.windows.get_mut(&id).unwrap();
                    state.decoration_layout = layout;
                    state.root_invalid = true;
                    state.pending_redraw = RedrawRequest::Full;
                    self.app.decoration_changed(id, layout);
                }
            }
            return;
        }
        self.theme = self.appearance.resolve_theme(self.app.theme());
        Theme::set_current(self.theme);
        if self.windows[&id].alert.is_some() {
            if self.windows[&id].decoration_config.is_none() {
                let config = crate::decoration::DecorationConfig {
                    mode: crate::decoration::DecorationMode::System,
                    height: crate::decoration::metrics::TITLE_BAR_HEIGHT as f32,
                    background: self.theme.shell.title_bar_background,
                    separator: true,
                    resizable: false,
                };
                if let Ok(layout) = window.configure_decoration(config) {
                    let state = self.windows.get_mut(&id).unwrap();
                    state.decoration_config = Some((config, 1.0, false));
                    state.decoration_layout = layout;
                }
            }
            return;
        }
        let options = self.app.window_for(id);
        // A document may finish loading between input events.
        self.sync_title(window, options.title());
        if options.is_fullscreen() || options.is_system_modal() || options.is_secure_overlay() {
            return;
        }
        if let Err(error) = options.validate() {
            eprintln!("[ViewKit] {error}");
            return;
        }
        let mut config = options
            .titlebar
            .as_ref()
            .map(|bar| bar.config(&self.theme))
            .unwrap_or(crate::decoration::DecorationConfig {
                mode: options.decoration(),
                height: crate::decoration::metrics::TITLE_BAR_HEIGHT as f32,
                background: self.theme.shell.title_bar_background,
                separator: true,
                resizable: options.is_resizable(),
            });
        config.resizable = options.is_resizable();
        let key = (
            config,
            window.viewport().scale_factor,
            self.theme.prominent_window_controls,
        );
        if self.windows[&id].decoration_config == Some(key) {
            if let Some(layout) = window.decoration_layout() {
                let state = self.windows.get_mut(&id).unwrap();
                if layout != state.decoration_layout {
                    state.decoration_layout = layout;
                    state.root_invalid = true;
                    state.pending_redraw = RedrawRequest::Full;
                    self.app.decoration_changed(id, layout);
                }
            }
            return;
        }
        match window.configure_decoration(config) {
            Ok(layout) => {
                let state = self.windows.get_mut(&id).unwrap();
                state.decoration_config = Some(key);
                state.decoration_layout = layout;
                state.root_invalid = true;
                state.pending_redraw = RedrawRequest::Full;
                self.app.decoration_changed(id, layout);
            }
            Err(error) => {
                self.windows.get_mut(&id).unwrap().decoration_config = Some(key);
                self.app.decoration_failed(id, error);
            }
        }
    }

    fn rebuild_root(&mut self, id: WindowId, viewport: Viewport) {
        self.rebuild_root_with_redraw(id, viewport, RedrawRequest::Full);
    }

    fn rebuild_root_with_redraw(
        &mut self,
        id: WindowId,
        viewport: Viewport,
        redraw: RedrawRequest,
    ) {
        self.ensure_window(id);
        if self
            .windows
            .get(&id)
            .is_some_and(|state| state.alert.is_some())
        {
            let state = self.windows.get_mut(&id).expect("window was ensured");
            state.viewport = Some(viewport);
            state.pending_redraw = redraw;
            return;
        }
        let options = self.app.window_for(id);
        if let Err(error) = options.validate() {
            self.app.decoration_failed(id, error);
            return;
        }
        let integrated = options.decoration() == crate::decoration::DecorationMode::Integrated;
        let titlebar = if options.is_fullscreen()
            || options.is_system_modal()
            || options.is_secure_overlay()
        {
            None
        } else {
            options
                .titlebar
                .or_else(|| integrated.then(crate::components::TitleBar::new))
        };
        let context = ViewContext::new(viewport).with_environment(
            self.windows
                .get(&id)
                .expect("window was ensured")
                .environment,
        );
        self.theme = self.appearance.resolve_theme(self.app.theme());
        Theme::set_current(self.theme);
        let root = self.app.body_for(id, &context);
        let state = self.windows.get_mut(&id).expect("window was ensured");
        if let Some(old) = state.root.take() {
            let old_bounds = state
                .viewport
                .map_or(viewport.logical_bounds(), |v| v.logical_bounds());
            // Keep the last painted tree until reconciliation. An event burst
            // must not cancel a surviving drag just because many transient
            // trees were constructed before the next frame.
            if state.retired_roots.len() == 64 {
                let (old, bounds) = state.retired_roots.remove(1);
                let mut cx = EventContext::new(
                    &self.theme,
                    &self.theme.typography,
                    &mut state.text_measurer,
                )
                .with_environment(state.environment);
                old.handle_event(
                    bounds,
                    &crate::event::ViewEvent::ReconcileComponents {
                        retained: state
                            .accessibility_nodes
                            .iter()
                            .filter_map(|node| node.identity)
                            .collect(),
                    },
                    &mut cx,
                );
            }
            state.retired_roots.push((old, old_bounds));
        }
        state.root = Some(crate::components::DecoratedRoot {
            body: root,
            titlebar,
            layout: state.decoration_layout,
        });
        state.root_invalid = false;
        state.viewport = Some(viewport);
        state.pending_redraw = redraw;

        let _ = take_state_changed();
    }

    fn ensure_root(&mut self, id: WindowId, viewport: Viewport) {
        self.ensure_window(id);
        let state = self.windows.get(&id).expect("window was ensured");
        if ((state.root.is_none() || state.root_invalid) && state.alert.is_none())
            || state.viewport != Some(viewport)
        {
            self.rebuild_root(id, viewport);
        }
    }

    fn invalidate_windows_except(&mut self, current: Option<WindowId>) {
        for (&id, state) in &mut self.windows {
            if Some(id) == current {
                continue;
            }
            state.root_invalid = true;
            state.pending_redraw = RedrawRequest::Full;
            self.pending_window_commands
                .push(PlatformWindowCommand::Redraw { id });
        }
    }
}

impl<A> PlatformApplication for ApplicationRuntime<A>
where
    A: App,
{
    fn protected_presentation(
        &self,
        window: WindowId,
    ) -> Option<crate::platform::ProtectedPresentation> {
        self.app.protected_presentation_for_window(window)
    }
    fn protected_presentation_failed(&mut self, window: WindowId) {
        self.app.protected_presentation_failed(window);
        if let Some(state) = self.windows.get_mut(&window) {
            state.pending_redraw = RedrawRequest::Full;
        }
    }
    fn process_ui_notifications(&mut self) -> bool {
        if !crate::dispatch::drain() {
            return false;
        }
        self.invalidate_windows_except(None);
        true
    }

    fn reopen(&mut self) {
        self.app.reopened();
        if self.windows.is_empty() {
            self.ensure_window(WindowId::PRIMARY);
            MAIN_WINDOW.with(|window| window.set(Some(WindowId::PRIMARY)));
            self.pending_window_commands
                .push(PlatformWindowCommand::Open {
                    id: WindowId::PRIMARY,
                    config: window_config(self.app.window_for(WindowId::PRIMARY)),
                });
        }
    }

    fn handle_platform_message(&mut self, message: &[u8]) -> bool {
        let handled = self.app.handle_platform_message(message);
        if handled && take_state_changed() {
            self.invalidate_windows_except(None);
        }
        handled
    }

    fn handle_platform_message_with_handles(
        &mut self,
        message: &[u8],
        handles: &mut [crate::platform::PlatformFileHandle],
    ) -> bool {
        let handled = self
            .app
            .handle_platform_message_with_handles(message, handles);
        if handled && take_state_changed() {
            self.invalidate_windows_except(None);
        }
        handled
    }

    fn first_frame_presented(&mut self) {
        self.app.first_frame_presented();
    }

    fn take_window_commands(&mut self) -> Vec<PlatformWindowCommand> {
        // A dialog action may open a blocking system panel. Run it only after
        // the backend has consumed the dialog's Close command and destroyed
        // its native surface.
        if self.pending_window_commands.is_empty() && !self.deferred_dialog_callbacks.is_empty() {
            for callback in std::mem::take(&mut self.deferred_dialog_callbacks) {
                callback();
            }
            // No input event follows a deferred action. Refresh the surviving
            // windows so state changes also reach paint-driven autosave.
            if take_state_changed() {
                self.invalidate_windows_except(None);
            }
        }
        let requests =
            WINDOW_REQUESTS.with(|requests| requests.borrow_mut().drain(..).collect::<Vec<_>>());
        for request in requests {
            match request {
                WindowRequest::Open(id) => {
                    if let Err(error) = self.app.window_for(id).validate() {
                        request_alert_window("Cannot Open Window", error.to_string(), || {});
                        continue;
                    }
                    self.ensure_window(id);
                    self.pending_window_commands
                        .push(PlatformWindowCommand::Open {
                            id,
                            config: window_config(self.app.window_for(id)),
                        });
                }
                WindowRequest::Alert {
                    id,
                    title,
                    message,
                    on_dismiss,
                } => {
                    let size = alert_size(&self.theme, self.appearance.font_scale(), &message, 520.0);
                    let window_title = title.to_owned();
                    self.windows.insert(
                        id,
                        WindowRuntime::new_alert(title, message, on_dismiss, &self.appearance),
                    );
                    self.pending_window_commands
                        .push(PlatformWindowCommand::Open {
                            id,
                            config: WindowConfig {
                                title: window_title,
                                size,
                                resizable: false,
                                fullscreen: false,
                                secure_overlay: false,
                                system_modal: false,
                            },
                        });
                }
                WindowRequest::Confirmation {
                    id,
                    title,
                    message,
                    actions,
                } => {
                    let size = alert_size(&self.theme, self.appearance.font_scale(), &message, 560.0);
                    let window_title = title.to_owned();
                    self.windows.insert(
                        id,
                        WindowRuntime::new_confirmation(
                            title,
                            message,
                            actions,
                            &self.appearance,
                        ),
                    );
                    self.pending_window_commands
                        .push(PlatformWindowCommand::Open {
                            id,
                            config: WindowConfig {
                                title: window_title,
                                size,
                                resizable: false,
                                fullscreen: false,
                                secure_overlay: false,
                                system_modal: false,
                            },
                        });
                }
                WindowRequest::Close(id) => {
                    self.remove_window(id);
                    self.pending_window_commands
                        .push(PlatformWindowCommand::Close { id });
                }
                WindowRequest::RequestClose(id) => {
                    if self.windows.contains_key(&id) {
                        self.pending_window_commands
                            .push(PlatformWindowCommand::RequestClose { id });
                    }
                }
            }
        }
        std::mem::take(&mut self.pending_window_commands)
    }

    fn handle_event(&mut self, mut event: PlatformEvent, window: &dyn PlatformWindow) {
        self.sync_decoration(window);
        let window_id = window.id();
        if matches!(
            event,
            PlatformEvent::Touch {
                phase: crate::platform::TouchPhase::Started,
                ..
            }
        ) {
            self.ensure_window(window_id);
            let state = self
                .windows
                .get_mut(&window_id)
                .expect("window was ensured");
            if state.environment.input_mode != crate::environment::InputMode::Touch {
                state.environment.input_mode = crate::environment::InputMode::Touch;
                self.rebuild_root(window_id, window.viewport());
                window.request_redraw();
            }
        }
        let alert_window = self
            .windows
            .get(&window_id)
            .is_some_and(|state| state.alert.is_some());
        if let PlatformEvent::Focused(focused) = event {
            if focused {
                KEY_WINDOW.with(|key| key.set(Some(window_id)));
                if !alert_window {
                    MAIN_WINDOW.with(|main| main.set(Some(window_id)));
                }
            } else {
                KEY_WINDOW.with(|key| {
                    if key.get() == Some(window_id) {
                        key.set(None);
                    }
                });
            }
        }
        match &event {
            PlatformEvent::EnvironmentChanged { environment } => {
                self.ensure_window(window_id);
                self.windows
                    .get_mut(&window_id)
                    .expect("window was ensured")
                    .environment = *environment;
                self.rebuild_root(window_id, window.viewport());
                window.request_redraw();
                return;
            }
            PlatformEvent::Resumed { viewport }
            | PlatformEvent::Resized { viewport }
            | PlatformEvent::ScaleFactorChanged { viewport } => {
                self.rebuild_root(window_id, *viewport);
                return;
            }

            PlatformEvent::CloseRequested => {
                let _ = self.should_close_window(window);
                return;
            }

            PlatformEvent::RedrawRequested => {
                return;
            }

            _ => {}
        }

        let viewport = window.viewport();

        self.ensure_root(window_id, viewport);
        if let PlatformEvent::Focused(active) = event {
            let state = self
                .windows
                .get_mut(&window_id)
                .expect("window was ensured");
            if state.window_active != active {
                state.window_active = active;
                state.pending_redraw = RedrawRequest::Full;
                window.request_redraw();
            }
        }

        if alert_window {
            if let Some(state) = self.windows.get_mut(&window_id) {
                state.pending_window_drag = None;
            }
            self.handle_alert_event(window_id, &event, window);
            return;
        }

        let state = self
            .windows
            .get_mut(&window_id)
            .expect("window was ensured");
        if let Some(menu) = state.fallback_context_menu.as_mut() {
            match event.clone() {
                PlatformEvent::PointerMoved { x, y } => {
                    menu.pointer = Some(Point::new(x, y));
                    state.pending_redraw = RedrawRequest::Full;
                    window.request_redraw();
                    return;
                }
                PlatformEvent::PointerButton {
                    button: PointerButton::Primary,
                    state: ButtonState::Pressed,
                } => return,
                PlatformEvent::PointerButton {
                    button: PointerButton::Primary,
                    state: ButtonState::Released,
                } => {
                    let request_id = menu.request.request_id;
                    let command_id = menu.pointer.and_then(|position| {
                        fallback_menu_command_at(
                            &menu.request,
                            position,
                            viewport.logical_bounds(),
                            &self.theme,
                        )
                    });
                    state.fallback_context_menu = None;
                    event = PlatformEvent::ContextMenuResult {
                        request_id,
                        command_id,
                    };
                }
                PlatformEvent::KeyPressed {
                    key: Key::Escape, ..
                }
                | PlatformEvent::Focused(false) => {
                    let request_id = menu.request.request_id;
                    state.fallback_context_menu = None;
                    event = PlatformEvent::ContextMenuResult {
                        request_id,
                        command_id: None,
                    };
                }
                _ => return,
            }
        }

        let (redraw_request, cursor_icon, context_menu_request) = {
            let root = state
                .root
                .as_ref()
                .expect("root view must exist after ensure_root");

            let mut context = EventContext::new(
                &self.theme,
                &self.theme.typography,
                &mut state.text_measurer,
            )
            .with_environment(state.environment);
            // A deferred move retains only the authenticated press, never an
            // application-created token. Release/focus loss invalidate it.
            let release = matches!(
                event,
                PlatformEvent::PointerButton {
                    button: PointerButton::Primary,
                    state: ButtonState::Released
                }
            );
            let cancel = matches!(event, PlatformEvent::Focused(false));
            if release || cancel {
                state.pending_window_drag = None;
            }
            if let (Some((serial, origin)), PlatformEvent::PointerMoved { x, y }) =
                (state.pending_window_drag, &event)
            {
                if (*x - origin.x).hypot(*y - origin.y) >= self.theme.spacing.small {
                    state.pending_window_drag = None;
                    if window.begin_window_interaction(
                        serial,
                        crate::decoration::WindowInteraction::Move,
                    ) {
                        root.handle_event(
                            viewport.logical_bounds(),
                            &crate::event::ViewEvent::FocusChanged { focused: false },
                            &mut context,
                        );
                        root.handle_event(
                            viewport.logical_bounds(),
                            &crate::event::ViewEvent::PointerLeft,
                            &mut context,
                        );
                        context.request_redraw();
                    }
                }
            }
            context.input_serial = window.input_serial();
            context.set_pane_container(Some(viewport.logical_bounds()));
            context.set_command_context(
                &state.command_statuses,
                state.event_dispatcher.command_target(),
            );

            state
                .event_dispatcher
                .dispatch(root, viewport.logical_bounds(), &event, &mut context);

            if let Some((serial, operation)) = context.take_window_interaction() {
                if context.window_move_on_drag {
                    state.pending_window_drag = state
                        .event_dispatcher
                        .pointer_position()
                        .map(|position| (serial, position));
                } else {
                    state.pending_window_drag = None;
                    window.begin_window_interaction(serial, operation);
                }
            }

            let mut commands = context.take_command_requests();
            let mut dispatched = 0usize;
            while let Some(command) = commands.pop() {
                if dispatched == 64 {
                    break;
                }
                dispatched += 1;
                state.event_dispatcher.dispatch_command(
                    root,
                    viewport.logical_bounds(),
                    command,
                    &mut context,
                );
                commands.extend(context.take_command_requests());
            }

            apply_keyboard_capture(window, root, viewport.logical_bounds(), &mut context);

            (
                context.redraw_request(),
                context.cursor_icon(),
                context.take_context_menu_request(),
            )
        };

        if let Some(cursor_icon) = cursor_icon {
            window.set_cursor(cursor_icon);
        }
        if let Some(request) = context_menu_request {
            if !window.show_context_menu(&request) {
                state.fallback_context_menu = Some(FallbackContextMenu {
                    request,
                    pointer: state.event_dispatcher.pointer_position(),
                });
                state.pending_redraw = RedrawRequest::Full;
                window.request_redraw();
            }
        }

        let state_changed = take_state_changed();
        let redraw_request = redraw_after_event(state_changed, redraw_request);

        if state_changed {
            self.rebuild_root_with_redraw(window_id, viewport, redraw_request);
            self.invalidate_windows_except(Some(window_id));
        } else {
            state.pending_redraw = state.pending_redraw.merge(redraw_request);
        }

        if state_changed || redraw_request.is_requested() {
            window.request_redraw();
        }

        self.sync_title(window, self.app.window_for(window.id()).title());
    }

    fn draw(&mut self, window: &dyn PlatformWindow, display_list: &mut DisplayList) -> Rect {
        self.sync_decoration(window);
        let window_id = window.id();
        let viewport = window.viewport();
        self.ensure_root(window_id, viewport);
        if take_state_changed() {
            self.rebuild_root(window_id, viewport);
            self.invalidate_windows_except(Some(window_id));
        }

        let state = self
            .windows
            .get_mut(&window_id)
            .expect("window was ensured");
        let viewport_bounds = viewport.logical_bounds();
        let scheduled_redraw = state.redraw_schedule.take_due(Instant::now());
        state.pending_redraw = state.pending_redraw.merge(scheduled_redraw);

        let dirty_bounds = match std::mem::take(&mut state.pending_redraw) {
            RedrawRequest::Region(bounds) => bounds
                .intersection(viewport_bounds)
                .unwrap_or(viewport_bounds),

            RedrawRequest::None | RedrawRequest::Full => viewport_bounds,
        };

        display_list.push(DrawCommand::Clear {
            color: self.theme.colors.background,
        });

        state.redraw_schedule.clear();
        state.accessibility_nodes.clear();
        state.command_statuses.clear();

        let mut context = PaintContext::new(
            display_list,
            &self.theme,
            &self.theme.typography,
            &mut state.text_measurer,
        )
        .with_window_active(state.window_active)
        .with_environment(state.environment)
        .with_viewport_bounds(viewport_bounds)
        .with_scale_factor(viewport.scale_factor)
        .with_redraw_schedule(&mut state.redraw_schedule)
        .with_accessibility_nodes(&mut state.accessibility_nodes)
        .with_command_statuses(&mut state.command_statuses);

        context.set_pane_container(Some(viewport_bounds));

        if let Some(alert) = state.alert.as_ref() {
            context.paint_window_content(viewport_bounds, alert.view.as_ref());
        } else {
            let root = state
                .root
                .as_ref()
                .expect("root view must exist after ensure_root");
            context.paint_window_content(viewport_bounds, root);
        }
        state.event_dispatcher.candidate_panel = context.finish_candidates();
        if state.alert.is_none() && let Some(menu) = &state.fallback_context_menu {
            paint_fallback_context_menu(menu, viewport_bounds, &mut context);
        }
        drop(context);
        state
            .event_dispatcher
            .set_accessibility_nodes(&state.accessibility_nodes);
        if !state.retired_roots.is_empty() {
            let retained = state
                .accessibility_nodes
                .iter()
                .filter_map(|n| n.identity)
                .collect::<Vec<_>>();
            let mut cx = EventContext::new(
                &self.theme,
                &self.theme.typography,
                &mut state.text_measurer,
            )
            .with_environment(state.environment);
            let event = crate::event::ViewEvent::ReconcileComponents { retained };
            for (root, bounds) in state.retired_roots.drain(..) {
                root.handle_event(bounds, &event, &mut cx);
            }
            if cx.take_keyboard_capture_request() == Some(false) {
                window.set_keyboard_capture(false);
            }
        }
        // The platform may have delivered the key release before this frame.
        // Apply the resolved target now so the focus cue can repaint without input.
        if state.event_dispatcher.has_pending_keyboard_focus() {
            let mut cx = EventContext::new(
                &self.theme,
                &self.theme.typography,
                &mut state.text_measurer,
            )
            .with_environment(state.environment);
            let focus_view: &dyn View = match state.alert.as_ref() {
                Some(alert) => alert.view.as_ref(),
                None => state.root.as_ref().expect("root view must exist after ensure_root"),
            };
            state.event_dispatcher.deliver_pending_keyboard_focus(focus_view, viewport_bounds, &mut cx);
            apply_keyboard_capture(window, focus_view, viewport_bounds, &mut cx);
            let redraw = redraw_after_event(crate::state::has_state_changed(), cx.redraw_request());
            if redraw.is_requested() {
                state.pending_redraw = state.pending_redraw.merge(redraw);
                window.request_redraw();
            }
        }
        window.update_accessibility(&state.accessibility_nodes);
        window.set_text_input_active(state.accessibility_nodes.iter().any(|node| {
            node.role == crate::accessibility::AccessibilityRole::TextField
                && node.focused
                && node.enabled
        }));

        dirty_bounds
    }

    fn next_update_at(&self, window: WindowId) -> Option<Instant> {
        self.windows.get(&window)?;
        self.app.next_update_at(window)
    }

    fn update_if_due(&mut self, window: WindowId, now: Instant) -> bool {
        if self.next_update_at(window).is_none_or(|deadline| deadline > now) {
            return false;
        }

        if !self.app.update_window(window) {
            return false;
        }

        if let Some(state) = self.windows.get_mut(&window) {
            state.pending_redraw = RedrawRequest::Full;
        }
        true
    }

    fn next_redraw_at(&self, window: WindowId) -> Option<Instant> {
        self.windows
            .get(&window)
            .and_then(|state| state.redraw_schedule.deadline())
    }

    fn accessibility_nodes(&self, window: WindowId) -> &[AccessibilityNode] {
        self.windows
            .get(&window)
            .map_or(&[], |state| state.accessibility_nodes.as_slice())
    }

    fn reload_appearance(&mut self) -> bool {
        let appearance = AppearanceSettings::load();
        if appearance == self.appearance {
            return false;
        }
        let font_scale = appearance.font_scale();
        self.appearance = appearance;
        Theme::set_current(self.appearance.theme());
        self.app.appearance_changed();
        self.theme = self.appearance.resolve_theme(self.app.theme());
        Theme::set_current(self.theme);
        for (&id, state) in &mut self.windows {
            state.text_measurer.set_font_scale(font_scale);
            state.root_invalid = true;
            state.pending_redraw = RedrawRequest::Full;
            self.pending_window_commands
                .push(PlatformWindowCommand::Redraw { id });
        }
        true
    }

    fn interface_scale_factor(&self) -> f64 {
        self.appearance.ui_scale()
    }

    fn exit_requested(&self) -> bool {
        exit_requested()
    }

    fn should_exit(&mut self) -> bool {
        if !EXIT_REQUESTED.with(|requested| requested.replace(false)) {
            return false;
        }
        if self.app.close_requested() {
            return true;
        }
        // A close guard may present an asynchronous confirmation. Rebuild it
        // without removing windows or spinning on the rejected quit request.
        self.invalidate_windows_except(None);
        false
    }

    fn should_close_window(&mut self, window: &dyn PlatformWindow) -> bool {
        if self
            .windows
            .get(&window.id())
            .is_some_and(|state| state.alert.is_some())
        {
            self.remove_window(window.id());
            return true;
        }
        if self.app.close_requested_for_window(window.id()) {
            self.remove_window(window.id());
            true
        } else {
            self.ensure_window(window.id());
            self.windows
                .get_mut(&window.id())
                .expect("window was ensured")
                .pending_redraw = RedrawRequest::Full;
            window.request_redraw();
            false
        }
    }
}

impl<A> ApplicationRuntime<A>
where
    A: App,
{
    fn handle_alert_event(
        &mut self,
        id: WindowId,
        event: &PlatformEvent,
        window: &dyn PlatformWindow,
    ) {
        if matches!(event, PlatformEvent::Focused(false)) {
            window.activate();
            return;
        }

        let action = match event {
            PlatformEvent::KeyPressed {
                key: Key::Enter, ..
            } => self.windows.get(&id).and_then(|state| {
                state
                    .alert
                    .as_ref()
                    .map(|alert| alert.actions.len().saturating_sub(1))
            }),
            _ => {
                let bounds = window.viewport().logical_bounds();
                let Some(state) = self.windows.get_mut(&id) else {
                    return;
                };
                let Some(alert) = state.alert.as_ref() else {
                    return;
                };
                let mut context = EventContext::new(
                    &self.theme,
                    &self.theme.typography,
                    &mut state.text_measurer,
                )
                .with_environment(state.environment);
                context.set_pane_container(Some(bounds));
                state
                    .event_dispatcher
                    .dispatch(alert.view.as_ref(), bounds, event, &mut context);
                let action = alert.selected_action.take();
                let redraw = context.redraw_request();
                if let Some(cursor) = context.cursor_icon() {
                    window.set_cursor(cursor);
                }
                drop(context);
                state.pending_redraw = state.pending_redraw.merge(redraw);
                if redraw.is_requested() {
                    window.request_redraw();
                }
                action
            }
        };

        if let Some(action) = action {
            self.dismiss_alert(id, action);
            self.pending_window_commands
                .push(PlatformWindowCommand::Close { id });
        }
    }

    fn dismiss_alert(&mut self, id: WindowId, action: usize) {
        let callback = self
            .windows
            .get_mut(&id)
            .and_then(|state| state.alert.as_mut())
            .and_then(|alert| {
                let callback = alert
                    .actions
                    .get_mut(action)
                    .and_then(|action| action.callback.take());
                for action in &mut alert.actions {
                    action.callback.take();
                }
                callback
            });
        self.remove_window(id);
        if let Some(callback) = callback {
            self.deferred_dialog_callbacks.push(callback);
        }
    }

    fn remove_window(&mut self, id: WindowId) {
        let callback = self.windows.get_mut(&id).and_then(|state| {
            state.alert.as_mut().and_then(|alert| {
                alert
                    .actions
                    .get_mut(alert.default_action)
                    .and_then(|action| action.callback.take())
            })
        });
        self.windows.remove(&id);
        KEY_WINDOW.with(|key| {
            if key.get() == Some(id) {
                key.set(None);
            }
        });
        MAIN_WINDOW.with(|main| {
            if main.get() == Some(id) {
                main.set(self.windows.keys().next_back().copied());
            }
        });
        if let Some(callback) = callback {
            self.deferred_dialog_callbacks.push(callback);
        }
    }
}

fn fallback_menu_bounds(request: &ContextMenuRequest, viewport: Rect, theme: &Theme) -> Rect {
    let inset = theme.spacing.extra_small;
    let height = request.items.iter().fold(inset * 2.0, |height, item| {
        height
            + if item.separator {
                theme.spacing.small
            } else {
                theme.layout.compact_control_height
            }
    });
    let width = theme.layout.popover_width.min(viewport.size.width);
    let preferred_x = request.position.x;
    let preferred_y = request.position.y;
    let x = preferred_x.clamp(
        viewport.origin.x,
        (viewport.origin.x + viewport.size.width - width).max(viewport.origin.x),
    );
    let below_y = preferred_y;
    let above_y = preferred_y - height;
    let y = if below_y + height <= viewport.origin.y + viewport.size.height {
        below_y
    } else {
        above_y.max(viewport.origin.y)
    };
    Rect::new(x, y, width, height.min(viewport.size.height))
}

fn fallback_menu_rows(
    request: &ContextMenuRequest,
    viewport: Rect,
    theme: &Theme,
) -> Vec<(usize, Rect)> {
    let menu = fallback_menu_bounds(request, viewport, theme);
    let inset = theme.spacing.extra_small;
    let mut y = menu.origin.y + inset;
    request
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let height = if item.separator {
                theme.spacing.small
            } else {
                theme.layout.compact_control_height
            };
            let row = Rect::new(
                menu.origin.x + inset,
                y,
                (menu.size.width - inset * 2.0).max(0.0),
                height,
            );
            y += height;
            (index, row)
        })
        .collect()
}

fn fallback_menu_command_at(
    request: &ContextMenuRequest,
    position: Point,
    viewport: Rect,
    theme: &Theme,
) -> Option<u32> {
    fallback_menu_rows(request, viewport, theme)
        .into_iter()
        .find_map(|(index, bounds)| {
            let item = request.items.get(index)?;
            (bounds.contains(position) && item.enabled && !item.separator)
                .then_some(item.command_id)
        })
}

fn paint_fallback_context_menu(
    menu: &FallbackContextMenu,
    viewport: Rect,
    context: &mut PaintContext<'_>,
) {
    let bounds = fallback_menu_bounds(&menu.request, viewport, context.theme);
    Rectangle::new()
        .color(RectangleColor::Custom(context.theme.card.background))
        .radius(context.theme.menu.surface_radius)
        .shadow(ShadowStyle::Card)
        .border(BorderStyle::custom(
            context.theme.card.border,
            context.theme.menu.surface_stroke_width,
        ))
        .paint(bounds, context);

    for (index, row) in fallback_menu_rows(&menu.request, viewport, context.theme) {
        let Some(item) = menu.request.items.get(index) else {
            continue;
        };
        if item.separator {
            Rectangle::new()
                .color(RectangleColor::Custom(context.theme.colors.border))
                .paint(
                    Rect::new(
                        row.origin.x,
                        row.origin.y + row.size.height * 0.5,
                        row.size.width,
                        context.theme.divider.thickness,
                    ),
                    context,
                );
            continue;
        }

        let hovered = menu.pointer.is_some_and(|position| row.contains(position));
        let background = if item.checked {
            context.theme.colors.accent_soft
        } else if hovered && item.enabled {
            context.theme.menu.item_hovered_background
        } else {
            context.theme.menu.item_background
        };
        Rectangle::new()
            .color(RectangleColor::Custom(background))
            .radius(context.theme.menu.item_radius)
            .paint(row, context);
        let foreground = if item.enabled {
            context.theme.menu.foreground
        } else {
            context.theme.menu.disabled_foreground
        };
        Text::label(item.label.clone()).color(foreground).paint(
            Rect::new(
                row.origin.x + context.theme.menu.item_horizontal_padding,
                row.origin.y,
                (row.size.width - context.theme.menu.item_horizontal_padding * 2.0).max(0.0),
                row.size.height,
            ),
            context,
        );
    }
}

fn apply_keyboard_capture(
    window: &dyn PlatformWindow,
    root: &dyn View,
    bounds: Rect,
    context: &mut EventContext<'_>,
) {
    if let Some(captured) = context.take_keyboard_capture_request()
        && !window.set_keyboard_capture(captured)
        && captured
    {
        root.handle_event(bounds, &crate::event::ViewEvent::KeyboardCaptureDenied, context);
        // A denied panel may close itself. Apply its release without retrying acquisition.
        if context.take_keyboard_capture_request() == Some(false) {
            window.set_keyboard_capture(false);
        }
    }
}

fn redraw_after_event(state_changed: bool, redraw_request: RedrawRequest) -> RedrawRequest {
    if state_changed {
        RedrawRequest::Full
    } else {
        redraw_request
    }
}

/// ViewKitアプリケーションを起動します.
///
/// アプリケーションの初期状態とウィンドウを作成し、
/// 現在のプラットフォームに対応するイベントループを開始します。
pub fn run<A>() -> Result<(), ViewKitError>
where
    A: App,
{
    let appearance = AppearanceSettings::load();
    Theme::set_current(appearance.theme());
    let app = A::new();
    let options = app.window_for(WindowId::PRIMARY);
    options.validate()?;

    let runtime =
        ApplicationRuntime::with_startup_appearance(app, options.title().to_owned(), appearance);

    #[cfg(target_os = "linux")]
    {
        use crate::platform::linux::LinuxBackend;

        if let Some(socket) = std::env::var_os(crate::platform::linux::preview::SOCKET_ENV) {
            crate::platform::linux::preview::run(runtime, window_config(options), &socket)
                .map_err(crate::platform::linux::LinuxBackendError::Preview)?;
            return Ok(());
        }
        if options.decoration() == crate::decoration::DecorationMode::Integrated {
            return Err(crate::decoration::DecorationError::Unsupported.into());
        }
        let backend = LinuxBackend::new(runtime, window_config(options));

        backend.run()?;

        Ok(())
    }

    #[cfg(target_os = "mochios")]
    {
        use crate::platform::mochios::MochiOsBackend;

        let backend = MochiOsBackend::new(runtime, window_config(options));

        backend.run()?;

        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use crate::platform::windows::WindowsBackend;

        if options.decoration() == crate::decoration::DecorationMode::Integrated {
            return Err(crate::decoration::DecorationError::Unsupported.into());
        }
        let backend = WindowsBackend::new(runtime, window_config(options));

        backend.run()?;

        Ok(())
    }

    #[cfg(not(any(target_os = "linux", target_os = "mochios", target_os = "windows")))]
    {
        let _ = runtime;
        let _ = options;

        Err(ViewKitError::UnsupportedPlatform)
    }
}

fn window_config(options: crate::app::WindowOptions) -> WindowConfig {
    WindowConfig {
        title: options.title().to_owned(),
        size: options.initial_size(),
        resizable: options.is_resizable(),
        fullscreen: options.is_fullscreen(),
        secure_overlay: options.is_secure_overlay(),
        system_modal: options.is_system_modal(),
    }
}

/// ViewKitアプリケーションの起動中に発生するエラーです。
#[derive(Debug, thiserror::Error)]
pub enum ViewKitError {
    /// Invalid or unsupported window decoration configuration.
    #[error(transparent)]
    Decoration(#[from] crate::decoration::DecorationError),
    #[cfg(target_os = "linux")]
    #[error(transparent)]
    Linux(#[from] crate::platform::linux::LinuxBackendError),

    #[cfg(target_os = "mochios")]
    #[error(transparent)]
    MochiOs(#[from] crate::platform::mochios::MochiOsBackendError),

    #[cfg(target_os = "windows")]
    #[error(transparent)]
    Windows(#[from] crate::platform::windows::WindowsBackendError),

    #[error("ViewKit does not support the current platform")]
    UnsupportedPlatform,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::WindowOptions;
    use crate::geometry::Size;
    use crate::platform::PlatformWindow;
    use crate::state::State;
    use crate::view::{Constraints, MeasureContext};
    use std::rc::Rc;

    #[test]
    fn window_environment_reaches_body_paint_and_events_without_crossing_windows() {
        use crate::environment::{InputMode, WindowEnvironment};
        #[derive(Clone)]
        struct Probe(Rc<Cell<WindowEnvironment>>);
        impl View for Probe {
            fn paint(&self, _: Rect, context: &mut PaintContext<'_>) {
                self.0.set(context.environment());
            }
            fn handle_event(
                &self,
                _: Rect,
                _: &crate::event::ViewEvent,
                context: &mut EventContext<'_>,
            ) -> crate::event::EventResult {
                self.0.set(context.environment());
                crate::event::EventResult::Consumed
            }
        }
        struct ProbeApp(Rc<Cell<WindowEnvironment>>);
        impl App for ProbeApp {
            type Body = Probe;
            fn new() -> Self {
                unreachable!()
            }
            fn body(&self, context: &ViewContext) -> Probe {
                self.0.set(context.environment());
                Probe(self.0.clone())
            }
        }
        let observed = Rc::new(Cell::new(WindowEnvironment::default()));
        let mut runtime = ApplicationRuntime::new(ProbeApp(observed.clone()));
        let first = TestWindow(WindowId::PRIMARY);
        let second = TestWindow(WindowId::from_raw(2).unwrap());
        let pointer = WindowEnvironment::default();
        runtime.handle_event(
            PlatformEvent::EnvironmentChanged {
                environment: pointer,
            },
            &second,
        );
        let touch = WindowEnvironment {
            input_mode: InputMode::Touch,
            safe_area: crate::edge_insets::EdgeInsets::new(8., 0., 4., 0.),
            keyboard_occlusion: Some(Rect::new(0., 70., 100., 30.)),
        };
        runtime.handle_event(
            PlatformEvent::EnvironmentChanged { environment: touch },
            &first,
        );
        assert_eq!(observed.get(), touch);
        observed.set(pointer);
        runtime.draw(&first, &mut DisplayList::new());
        assert_eq!(observed.get(), touch);
        observed.set(pointer);
        runtime.handle_event(PlatformEvent::PointerMoved { x: 50., y: 50. }, &first);
        assert_eq!(observed.get(), touch);
        assert_eq!(runtime.windows[&second.id()].environment, pointer);
    }

    #[test]
    fn state_change_expands_component_redraw_to_full_window() {
        let region = RedrawRequest::Region(Rect::new(10.0, 20.0, 30.0, 40.0));
        assert_eq!(redraw_after_event(true, region), RedrawRequest::Full);
    }

    #[test]
    fn component_redraw_stays_regional_without_state_change() {
        let region = RedrawRequest::Region(Rect::new(10.0, 20.0, 30.0, 40.0));
        assert_eq!(redraw_after_event(false, region), region);
    }

    #[test]
    fn keyboard_capture_denial_reaches_the_view_and_applies_its_release_once() {
        struct CaptureView(Rc<Cell<bool>>);
        impl View for CaptureView {
            fn measure(&self, c: Constraints, _: &mut MeasureContext<'_>) -> crate::geometry::Size {
                c.maximum
            }
            fn paint(&self, _: Rect, _: &mut PaintContext<'_>) {}
            fn handle_event(
                &self,
                _: Rect,
                event: &crate::event::ViewEvent,
                c: &mut EventContext<'_>,
            ) -> crate::event::EventResult {
                match event {
                    crate::event::ViewEvent::KeyPressed {
                        key: Key::Space, ..
                    } => c.set_keyboard_capture(true),
                    crate::event::ViewEvent::KeyboardCaptureDenied => {
                        self.0.set(true);
                        c.set_keyboard_capture(false);
                    }
                    _ => {}
                }
                crate::event::EventResult::Consumed
            }
        }
        struct CaptureApp(Rc<Cell<bool>>);
        impl App for CaptureApp {
            type Body = CaptureView;
            fn new() -> Self {
                unreachable!()
            }
            fn body(&self, _: &ViewContext) -> Self::Body {
                CaptureView(self.0.clone())
            }
        }
        struct CaptureWindow(RefCell<Vec<bool>>);
        impl PlatformWindow for CaptureWindow {
            fn id(&self) -> WindowId {
                WindowId::PRIMARY
            }
            fn request_redraw(&self) {}
            fn set_title(&self, _: &str) {}
            fn viewport(&self) -> Viewport {
                TestWindow(WindowId::PRIMARY).viewport()
            }
            fn set_keyboard_capture(&self, captured: bool) -> bool {
                self.0.borrow_mut().push(captured);
                !captured
            }
        }
        let denied = Rc::new(Cell::new(false));
        let mut runtime = ApplicationRuntime::new(CaptureApp(denied.clone()));
        let window = CaptureWindow(RefCell::new(Vec::new()));
        runtime.handle_event(
            PlatformEvent::KeyPressed {
                key: Key::Space,
                modifiers: Default::default(),
            },
            &window,
        );
        assert!(denied.get());
        assert_eq!(*window.0.borrow(), [true, false]);
    }

    #[test]
    fn application_exit_request_can_be_reset() {
        reset_exit_request();
        assert!(!exit_requested());
        request_exit();
        assert!(exit_requested());
        reset_exit_request();
        assert!(!exit_requested());
    }

    #[test]
    fn application_quit_respects_the_close_guard_and_requires_a_new_request_after_rejection() {
        struct GuardedApp {
            busy: Rc<Cell<bool>>,
            checks: Rc<Cell<u32>>,
        }
        impl App for GuardedApp {
            type Body = PaintMutationView;
            fn new() -> Self {
                unreachable!()
            }
            fn body(&self, _: &ViewContext) -> Self::Body {
                PaintMutationView {
                    state: State::new(false),
                }
            }
            fn close_requested(&mut self) -> bool {
                self.checks.set(self.checks.get() + 1);
                !self.busy.get()
            }
        }
        reset_exit_request();
        let busy = Rc::new(Cell::new(true));
        let checks = Rc::new(Cell::new(0));
        let mut runtime = ApplicationRuntime::new(GuardedApp {
            busy: busy.clone(),
            checks: checks.clone(),
        });
        let window = TestWindow(WindowId::PRIMARY);
        runtime.handle_event(
            PlatformEvent::Resumed {
                viewport: window.viewport(),
            },
            &window,
        );
        request_exit();
        assert!(!runtime.should_exit());
        assert!(!runtime.exit_requested());
        assert!(runtime.windows.contains_key(&WindowId::PRIMARY));
        assert!(
            runtime
                .take_window_commands()
                .iter()
                .any(|command| matches!(
                    command,
                    PlatformWindowCommand::Redraw {
                        id: WindowId::PRIMARY
                    }
                ))
        );
        assert_eq!(checks.get(), 1);
        busy.set(false);
        assert!(!runtime.should_exit());
        assert_eq!(checks.get(), 1);
        request_exit();
        assert!(runtime.should_exit());
        assert_eq!(checks.get(), 2);
        reset_exit_request();
    }

    #[test]
    fn accepted_platform_close_is_window_scoped() {
        reset_exit_request();
        let app = PaintMutationApp {
            state: State::new(false),
            builds: Rc::new(Cell::new(0)),
        };
        let mut runtime = ApplicationRuntime::new(app);
        let window = TestWindow(WindowId::PRIMARY);

        assert!(runtime.should_close_window(&window));

        assert!(!runtime.exit_requested());
        assert!(!runtime.windows.contains_key(&WindowId::PRIMARY));
        reset_exit_request();
    }

    #[test]
    fn activation_changes_repaint_selection_through_the_runtime_context() {
        struct SelectionApp;
        impl App for SelectionApp {
            type Body = crate::components::ListRow;
            fn new() -> Self {
                Self
            }
            fn body(&self, _: &ViewContext) -> Self::Body {
                crate::components::ListRow::new("Selected row").selected(true)
            }
            fn theme(&self) -> Option<Theme> {
                let mut theme = Theme::LIGHT;
                theme.motion = theme.motion.reduced();
                Some(theme)
            }
        }
        reset_exit_request();
        let mut runtime = ApplicationRuntime::new(SelectionApp);
        let window = TestWindow(WindowId::PRIMARY);
        for active in [true, false, true] {
            runtime.handle_event(PlatformEvent::Focused(active), &window);
            let mut list = DisplayList::new();
            runtime.draw(&window, &mut list);
            let color = list
                .commands()
                .iter()
                .find_map(|command| match command {
                    DrawCommand::DrawText { command } if command.text == "Selected row" => {
                        Some(command.color)
                    }
                    _ => None,
                })
                .unwrap();
            assert_eq!(
                color,
                if active {
                    runtime.theme.list.selected_foreground
                } else {
                    runtime.theme.list.inactive_selected_foreground
                }
            );
            assert!(
                runtime.windows[&WindowId::PRIMARY]
                    .accessibility_nodes
                    .iter()
                    .any(|node| node.selected)
            );
        }
        reset_exit_request();
    }

    #[test]
    fn focus_tracks_key_and_main_windows_independently() {
        reset_exit_request();
        let app = PaintMutationApp {
            state: State::new(false),
            builds: Rc::new(Cell::new(0)),
        };
        let mut runtime = ApplicationRuntime::new(app);
        let window = TestWindow(WindowId::PRIMARY);

        assert!(!runtime.windows[&WindowId::PRIMARY].window_active);
        assert_eq!(key_window(), None);
        assert_eq!(main_window(), Some(WindowId::PRIMARY));
        runtime.handle_event(PlatformEvent::Focused(true), &window);
        assert!(runtime.windows[&WindowId::PRIMARY].window_active);
        assert_eq!(
            runtime.windows[&WindowId::PRIMARY].pending_redraw,
            RedrawRequest::Full
        );
        assert_eq!(key_window(), Some(WindowId::PRIMARY));
        assert_eq!(main_window(), Some(WindowId::PRIMARY));
        runtime.handle_event(PlatformEvent::Focused(false), &window);
        assert!(!runtime.windows[&WindowId::PRIMARY].window_active);
        assert_eq!(
            runtime.windows[&WindowId::PRIMARY].pending_redraw,
            RedrawRequest::Full
        );
        assert_eq!(key_window(), None);
        assert_eq!(main_window(), Some(WindowId::PRIMARY));
        reset_exit_request();
    }

    #[test]
    fn requested_close_waits_for_application_approval() {
        reset_exit_request();
        let app = PaintMutationApp {
            state: State::new(false),
            builds: Rc::new(Cell::new(0)),
        };
        let mut runtime = ApplicationRuntime::new(app);

        request_close_window(WindowId::PRIMARY);
        let commands = runtime.take_window_commands();
        assert!(matches!(
            commands.as_slice(),
            [PlatformWindowCommand::RequestClose { id }] if *id == WindowId::PRIMARY
        ));
        assert!(runtime.windows.contains_key(&WindowId::PRIMARY));

        close_window(WindowId::PRIMARY);
        let commands = runtime.take_window_commands();
        assert!(matches!(
            commands.as_slice(),
            [PlatformWindowCommand::Close { id }] if *id == WindowId::PRIMARY
        ));
        assert!(!runtime.windows.contains_key(&WindowId::PRIMARY));
        reset_exit_request();
    }

    #[test]
    fn external_activation_reopens_the_primary_window() {
        reset_exit_request();
        let app = PaintMutationApp {
            state: State::new(false),
            builds: Rc::new(Cell::new(0)),
        };
        let mut runtime = ApplicationRuntime::new(app);
        let window = TestWindow(WindowId::PRIMARY);
        assert!(runtime.should_close_window(&window));
        assert!(runtime.windows.is_empty());

        runtime.reopen();
        let commands = runtime.take_window_commands();
        assert!(matches!(
            commands.as_slice(),
            [PlatformWindowCommand::Open { id, .. }] if *id == WindowId::PRIMARY
        ));
        assert!(runtime.windows.contains_key(&WindowId::PRIMARY));
        assert_eq!(main_window(), Some(WindowId::PRIMARY));
        reset_exit_request();
    }

    #[test]
    fn application_can_defer_a_platform_close_request() {
        reset_exit_request();
        let requested = Rc::new(Cell::new(false));
        let app = DeferredCloseApp {
            requested: Rc::clone(&requested),
        };
        let mut runtime = ApplicationRuntime::new(app);
        let window = TestWindow(WindowId::PRIMARY);

        assert!(!runtime.should_close_window(&window));

        assert!(requested.get());
        assert!(!runtime.exit_requested());
        reset_exit_request();
    }

    #[test]
    fn new_windows_receive_independent_runtime_state() {
        reset_exit_request();
        let app = PaintMutationApp {
            state: State::new(false),
            builds: Rc::new(Cell::new(0)),
        };
        let mut runtime = ApplicationRuntime::new(app);
        let second = request_new_window();

        let commands = runtime.take_window_commands();
        assert!(matches!(
            commands.as_slice(),
            [PlatformWindowCommand::Open { id, .. }] if *id == second
        ));

        let window = TestWindow(second);
        let viewport = window.viewport();
        runtime.handle_event(PlatformEvent::Resumed { viewport }, &window);

        assert!(runtime.windows.contains_key(&WindowId::PRIMARY));
        assert!(runtime.windows.contains_key(&second));
        assert!(runtime.windows[&WindowId::PRIMARY].root.is_none());
        assert!(runtime.windows[&second].root.is_some());
        reset_exit_request();
    }

    #[test]
    fn alert_windows_have_runtime_owned_content_and_dismissal() {
        reset_exit_request();
        let app = PaintMutationApp {
            state: State::new(false),
            builds: Rc::new(Cell::new(0)),
        };
        let mut runtime = ApplicationRuntime::new(app);
        let dismissed = Rc::new(Cell::new(false));
        let dismissed_callback = Rc::clone(&dismissed);
        let alert = request_alert_window("Could not save", "The disk is full.", move || {
            dismissed_callback.set(true);
        });

        let commands = runtime.take_window_commands();
        assert!(matches!(
            commands.as_slice(),
            [PlatformWindowCommand::Open { id, config }]
                if *id == alert && !config.resizable && config.title == "Could not save"
        ));
        assert!(runtime.windows[&alert].alert.is_some());
        assert!(runtime.windows[&alert].root.is_none());

        assert!(runtime.should_close_window(&TestWindow(alert)));
        let _ = runtime.take_window_commands();
        assert!(dismissed.get());
        assert!(!runtime.windows.contains_key(&alert));
        assert_eq!(main_window(), Some(WindowId::PRIMARY));
        reset_exit_request();
    }

    #[test]
    fn warning_requires_confirmation_and_cancels_on_escape_or_close() {
        for key in [None, Some(Key::Escape), Some(Key::Enter)] {
            reset_exit_request();
            let selection = State::new(false);
            let mut runtime = ApplicationRuntime::new(PaintMutationApp {
                state: selection.clone(),
                builds: Rc::new(Cell::new(0)),
            });
            let result = Rc::new(RefCell::new(Vec::new()));
            let accepted = Rc::clone(&result);
            let cancelled = Rc::clone(&result);
            let id = request_confirmation_window(
                "開発中のデザイン",
                "切り替えますか？",
                "切り替える",
                "キャンセル",
                move || {
                    selection.set(true);
                    accepted.borrow_mut().push(true);
                },
                move || cancelled.borrow_mut().push(false),
            );
            let _ = runtime.take_window_commands();
            let dialog = runtime.windows[&id].alert.as_ref().unwrap();
            assert_eq!(dialog.actions.len(), 2);
            assert_eq!(dialog.actions[0].label, "キャンセル");
            assert_eq!(dialog.actions[1].label, "切り替える");
            let accepted = key == Some(Key::Enter);
            if let Some(key) = key {
                runtime.handle_alert_event(
                    id,
                    &PlatformEvent::KeyPressed {
                        key,
                        modifiers: crate::platform::KeyModifiers::default(),
                    },
                    &TestWindow(id),
                );
            } else {
                assert!(runtime.should_close_window(&TestWindow(id)));
            }
            assert!(result.borrow().is_empty());
            let commands = runtime.take_window_commands();
            let after_close = runtime.take_window_commands();
            if accepted {
                assert!(matches!(commands.as_slice(), [PlatformWindowCommand::Close { .. }]));
                assert!(matches!(
                    after_close.as_slice(),
                    [PlatformWindowCommand::Redraw { id: WindowId::PRIMARY }]
                ));
            }
            assert_eq!(*result.borrow(), [accepted]);
            reset_exit_request();
        }
    }

    #[test]
    fn document_confirmation_uses_standard_actions_and_cancel_on_close() {
        reset_exit_request();
        let app = PaintMutationApp {
            state: State::new(false),
            builds: Rc::new(Cell::new(0)),
        };
        let mut runtime = ApplicationRuntime::new(app);
        let saved = Rc::new(Cell::new(false));
        let discarded = Rc::new(Cell::new(false));
        let cancelled = Rc::new(Cell::new(false));
        let confirmation = request_document_confirmation_window(
            "Save changes?",
            "Unsaved changes will be lost.",
            {
                let saved = Rc::clone(&saved);
                move || saved.set(true)
            },
            {
                let discarded = Rc::clone(&discarded);
                move || discarded.set(true)
            },
            {
                let cancelled = Rc::clone(&cancelled);
                move || cancelled.set(true)
            },
        );

        let commands = runtime.take_window_commands();
        assert!(matches!(
            commands.as_slice(),
            [PlatformWindowCommand::Open { id, config }]
                if *id == confirmation && !config.resizable && config.title == "Save changes?"
        ));
        let dialog = runtime.windows[&confirmation].alert.as_ref().unwrap();
        assert_eq!(
            dialog
                .actions
                .iter()
                .map(|action| action.label.as_str())
                .collect::<Vec<_>>(),
            ["Cancel", "Don't Save", "Save"]
        );

        assert!(runtime.should_close_window(&TestWindow(confirmation)));
        let _ = runtime.take_window_commands();
        assert!(cancelled.get());
        assert!(!saved.get());
        assert!(!discarded.get());
        reset_exit_request();
    }

    #[test]
    fn document_confirmation_enter_runs_save_after_native_close() {
        reset_exit_request();
        let app = PaintMutationApp {
            state: State::new(false),
            builds: Rc::new(Cell::new(0)),
        };
        let mut runtime = ApplicationRuntime::new(app);
        let saved = Rc::new(Cell::new(false));
        let saved_callback = Rc::clone(&saved);
        let confirmation = request_document_confirmation_window_with_labels(
            "変更を保存しますか？",
            "保存していない変更は失われます。",
            DocumentConfirmationLabels {
                save: String::from("保存"),
                discard: String::from("保存しない"),
                cancel: String::from("キャンセル"),
            },
            move || saved_callback.set(true),
            || {},
            || {},
        );
        let commands = runtime.take_window_commands();
        assert!(matches!(
            commands.as_slice(),
            [PlatformWindowCommand::Open { id, config }]
                if *id == confirmation && config.title == "変更を保存しますか？"
        ));
        let dialog = runtime.windows[&confirmation].alert.as_ref().unwrap();
        assert_eq!(
            dialog
                .actions
                .iter()
                .map(|action| action.label.as_str())
                .collect::<Vec<_>>(),
            ["キャンセル", "保存しない", "保存"]
        );

        runtime.handle_alert_event(
            confirmation,
            &PlatformEvent::KeyPressed {
                key: Key::Enter,
                modifiers: crate::platform::KeyModifiers::default(),
            },
            &TestWindow(confirmation),
        );
        assert!(!saved.get());
        assert!(matches!(
            runtime.take_window_commands().as_slice(),
            [PlatformWindowCommand::Close { id }] if *id == confirmation
        ));
        let _ = runtime.take_window_commands();
        assert!(saved.get());
        reset_exit_request();
    }

    #[test]
    fn alert_height_tracks_body_and_limits_long_messages() {
        let short = alert_size(&Theme::LIGHT, 1.0, "Save?", 560.0);
        let long = alert_size(&Theme::LIGHT, 1.0, &"Save? ".repeat(300), 560.0);
        assert!(short.height < 180.0 && short.height < long.height && long.height < 420.0);
    }

    #[test]
    fn long_document_confirmation_scrolls_without_moving_actions() {
        use crate::accessibility::AccessibilityRole;

        let actions = ["キャンセル", "保存しない", "保存"].map(|label| RuntimeDialogAction {
            label: label.to_owned(),
            prominent: label == "保存",
            callback: None,
        });
        let message = format!(
            "「{}」の変更は、保存しないと失われます。",
            "設計とアクセシビリティの検証".repeat(32)
        );
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for (width, scale) in [(560.0, 1.0), (560.0, 24.0 / 13.0), (420.0, 24.0 / 13.0)] {
                let bounds = Rect::new(0.0, 0.0, width, 220.0);
                let view = runtime_alert_view(
                    "変更を保存しますか？",
                    &message,
                    SymbolName::Warning,
                    &actions,
                    Rc::new(Cell::new(None)),
                    0,
                );
                let mut measurer = TextMeasurer::new();
                measurer.set_font_scale(scale);
                let paint = |measurer: &mut TextMeasurer| {
                    let mut display = DisplayList::new();
                    let mut nodes = Vec::new();
                    let mut context =
                        PaintContext::new(&mut display, &theme, &theme.typography, measurer)
                            .with_viewport_bounds(bounds)
                            .with_accessibility_nodes(&mut nodes);
                    view.paint(bounds, &mut context);
                    let message_bounds = display.commands().iter().find_map(|command| match command {
                        DrawCommand::DrawText { command } if command.text == message => {
                            Some(command.bounds)
                        }
                        _ => None,
                    }).expect("the unsaved message was laid out");
                    let buttons: Vec<_> = nodes.iter()
                        .filter(|node| node.role == AccessibilityRole::Button)
                        .map(|node| (node.label.clone().expect("button label"), node.bounds))
                        .collect();
                    (message_bounds, buttons)
                };
                let (top, initial_actions) = paint(&mut measurer);
                assert_eq!(initial_actions.len(), actions.len());
                for (label, rect) in &initial_actions {
                    let full_height = crate::components::ButtonSize::Small.height(&theme);
                    assert!(rect.size.height >= full_height, "{label}: {rect:?}");
                    assert!(rect.origin.x >= bounds.origin.x && rect.origin.y >= bounds.origin.y
                        && rect.origin.x + rect.size.width <= bounds.size.width + 0.01
                        && rect.origin.y + rect.size.height <= bounds.size.height + 0.01,
                        "{label} clipped: {rect:?}");
                }

                let mut context = EventContext::new(&theme, &theme.typography, &mut measurer);
                assert_eq!(
                    view.handle_event(
                        bounds,
                        &crate::event::ViewEvent::KeyPressed {
                            key: Key::End,
                            modifiers: Default::default(),
                        },
                        &mut context
                    ),
                    crate::event::EventResult::Consumed
                );
                let (end, scrolled_actions) = paint(&mut measurer);
                assert!(end.origin.y < top.origin.y, "the message must scroll");
                assert_eq!(scrolled_actions, initial_actions, "actions must stay in place");
            }
        }
    }

    #[test]
    fn fallback_menu_clamps_to_the_window_and_ignores_disabled_items() {
        let request = ContextMenuRequest {
            request_id: 7,
            position: Point::new(90.0, 90.0),
            items: vec![
                crate::event::ContextMenuItem {
                    command_id: 1,
                    label: String::from("Enabled"),
                    enabled: true,
                    checked: false,
                    destructive: false,
                    separator: false,
                },
                crate::event::ContextMenuItem {
                    command_id: 2,
                    label: String::from("Disabled"),
                    enabled: false,
                    checked: false,
                    destructive: false,
                    separator: false,
                },
            ],
        };
        let viewport = Rect::new(0.0, 0.0, 200.0, 120.0);
        let bounds = fallback_menu_bounds(&request, viewport, &Theme::LIGHT);
        assert!(bounds.origin.x >= viewport.origin.x);
        assert!(bounds.origin.y >= viewport.origin.y);
        assert!(bounds.origin.x + bounds.size.width <= viewport.size.width);
        assert!(bounds.origin.y + bounds.size.height <= viewport.size.height);
        let rows = fallback_menu_rows(&request, viewport, &Theme::LIGHT);
        assert_eq!(
            fallback_menu_command_at(
                &request,
                Point::new(rows[0].1.origin.x + 1.0, rows[0].1.origin.y + 1.0),
                viewport,
                &Theme::LIGHT,
            ),
            Some(1)
        );
        assert_eq!(
            fallback_menu_command_at(
                &request,
                Point::new(rows[1].1.origin.x + 1.0, rows[1].1.origin.y + 1.0),
                viewport,
                &Theme::LIGHT,
            ),
            None
        );
    }

    #[test]
    fn state_changed_during_paint_rebuilds_before_the_next_draw() {
        let _ = take_state_changed();
        let builds = Rc::new(Cell::new(0));
        let state = State::new(false);
        let app = PaintMutationApp {
            state: state.clone(),
            builds: Rc::clone(&builds),
        };
        let mut runtime = ApplicationRuntime::new(app);
        let mut display_list = DisplayList::default();

        let _ = runtime.draw(&TestWindow(WindowId::PRIMARY), &mut display_list);
        assert!(state.get());
        assert_eq!(builds.get(), 1);

        let _ = runtime.draw(&TestWindow(WindowId::PRIMARY), &mut display_list);
        assert_eq!(builds.get(), 2);
        assert_eq!(runtime.windows[&WindowId::PRIMARY].title, "loaded");
    }


    #[test]
    fn drawing_delivers_layout_focus_without_another_input_event() {
        use crate::components::{Button, ButtonInteractionState};
        use crate::event::{EventResult, ViewEvent};
        use crate::platform::{Key, KeyModifiers, PlatformEvent};

        #[derive(Clone)]
        struct MonthView {
            current: ButtonInteractionState,
            next: ButtonInteractionState,
            advanced: Rc<Cell<bool>>,
        }

        impl MonthView {
            fn selected_button(&self) -> Button {
                if self.advanced.get() {
                    Button::with_interaction_and_label(self.next.clone(), "February 15")
                } else {
                    Button::with_interaction_and_label(self.current.clone(), "January 15")
                }
            }
        }

        impl View for MonthView {
            fn measure(&self, constraints: Constraints, _: &mut MeasureContext<'_>) -> Size {
                constraints.constrain(Size::new(100.0, 100.0))
            }

            fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
                self.selected_button().paint(bounds, context);
            }

            fn handle_event(&self, bounds: Rect, event: &ViewEvent, cx: &mut EventContext<'_>) -> EventResult {
                if matches!(event, ViewEvent::KeyPressed { key: Key::PageDown, .. }) {
                    self.advanced.set(true);
                    cx.request_keyboard_focus_after_layout(self.next.identity());
                    cx.request_redraw_in(bounds);
                    return EventResult::Consumed;
                }
                self.selected_button().handle_event(bounds, event, cx)
            }
        }

        impl App for MonthView {
            type Body = MonthView;

            fn new() -> Self {
                Self {
                    current: ButtonInteractionState::new(),
                    next: ButtonInteractionState::new(),
                    advanced: Rc::new(Cell::new(false)),
                }
            }

            fn window(&self) -> WindowOptions {
                WindowOptions::new("Layout focus test")
            }

            fn body(&self, _: &ViewContext) -> Self::Body {
                self.clone()
            }
        }

        let app = MonthView::new();
        let next = app.next.clone();
        let current = app.current.clone();
        let mut runtime = ApplicationRuntime::new(app);
        let window = TestWindow(WindowId::PRIMARY);
        let modifiers = KeyModifiers::default();
        runtime.handle_event(PlatformEvent::Focused(true), &window);
        runtime.draw(&window, &mut DisplayList::new());
        runtime.handle_event(PlatformEvent::KeyPressed { key: Key::Tab, modifiers }, &window);
        assert!(current.is_focused());
        runtime.handle_event(PlatformEvent::KeyPressed { key: Key::PageDown, modifiers }, &window);
        runtime.handle_event(PlatformEvent::KeyReleased { key: Key::PageDown, modifiers }, &window);

        runtime.draw(&window, &mut DisplayList::new());
        assert!(next.is_focused(), "resolved focus must be delivered during the draw");
        runtime.draw(&window, &mut DisplayList::new());
        assert!(runtime.accessibility_nodes(window.id()).iter().any(|node|
            node.label.as_deref() == Some("February 15") && node.focused));
    }

    #[test]
    fn window_updates_only_request_frames_for_visible_changes() {
        struct TimedApp {
            deadline: Option<Instant>,
            changed: bool,
        }
        impl App for TimedApp {
            type Body = Text;
            fn new() -> Self {
                Self { deadline: Some(Instant::now()), changed: false }
            }
            fn body(&self, _: &ViewContext) -> Text {
                Text::new("timer")
            }
            fn next_update_at(&self, _: WindowId) -> Option<Instant> {
                self.deadline
            }
            fn update_window(&mut self, _: WindowId) -> bool {
                self.deadline = None;
                self.changed
            }
        }

        let mut runtime = ApplicationRuntime::new(TimedApp::new());
        let id = WindowId::PRIMARY;
        runtime.ensure_window(id);
        let now = Instant::now();
        let later = now + std::time::Duration::from_secs(1);
        runtime.app.deadline = Some(later);
        runtime.windows.get_mut(&id).unwrap().pending_redraw = RedrawRequest::None;
        assert!(!runtime.update_if_due(id, now));
        assert!(!runtime.update_if_due(WindowId::from_raw(2).unwrap(), later));
        assert_eq!(runtime.next_update_at(id), Some(later));
        assert!(!runtime.update_if_due(id, later));
        assert!(!runtime.windows[&id].pending_redraw.is_requested());
        assert_eq!(runtime.next_update_at(id), None);

        runtime.app.deadline = Some(later);
        runtime.app.changed = true;
        assert!(runtime.update_if_due(id, later));
        assert!(matches!(runtime.windows[&id].pending_redraw, RedrawRequest::Full));
        assert!(!runtime.update_if_due(id, later));
    }

    struct PaintMutationApp {
        state: State<bool>,
        builds: Rc<Cell<usize>>,
    }

    struct DeferredCloseApp {
        requested: Rc<Cell<bool>>,
    }

    struct TestWindow(WindowId);

    impl PlatformWindow for TestWindow {
        fn id(&self) -> WindowId {
            self.0
        }

        fn request_redraw(&self) {}

        fn set_title(&self, _title: &str) {}

        fn viewport(&self) -> Viewport {
            Viewport::new(Size::new(100.0, 100.0), 100, 100, 1.0)
        }
    }

    impl App for PaintMutationApp {
        type Body = PaintMutationView;

        fn new() -> Self {
            Self {
                state: State::new(false),
                builds: Rc::new(Cell::new(0)),
            }
        }

        fn window(&self) -> WindowOptions {
            WindowOptions::new(if self.state.get() { "loaded" } else { "loading" })
        }

        fn body(&self, _context: &ViewContext) -> Self::Body {
            self.builds.set(self.builds.get() + 1);
            PaintMutationView {
                state: self.state.clone(),
            }
        }
    }

    impl App for DeferredCloseApp {
        type Body = PaintMutationView;

        fn new() -> Self {
            Self {
                requested: Rc::new(Cell::new(false)),
            }
        }

        fn body(&self, _context: &ViewContext) -> Self::Body {
            PaintMutationView {
                state: State::new(true),
            }
        }

        fn close_requested(&mut self) -> bool {
            self.requested.set(true);
            false
        }
    }

    struct PaintMutationView {
        state: State<bool>,
    }

    impl View for PaintMutationView {
        fn measure(&self, constraints: Constraints, _context: &mut MeasureContext<'_>) -> Size {
            constraints.constrain(Size::new(100.0, 100.0))
        }

        fn paint(&self, _bounds: Rect, context: &mut PaintContext<'_>) {
            if !self.state.get() {
                self.state.set(true);
                context.request_redraw_at(Instant::now());
            }
        }
    }
}

#[cfg(test)]
#[path = "decoration_tests.rs"]
mod decoration_tests;
