use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::Instant;

use cosmic_text::{
    Buffer, Color as CosmicColor, FontSystem, SwashCache,
};
use mochi_user_platform::memory_object;
use mochi_user_syscall as syscall;
use mochios_viewkit_gpu_protocol::window_management::{EVENT_TOUCH_CONTACT, TouchContact};
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint,
    Rect as SkiaRect, Stroke, Transform,
};

use crate::draw_command::{
    DisplayList, DrawCommand, ImageCommand, ImageSampling, SvgCommand, TextCommand,
};
use crate::font::create_font_system;
use crate::geometry::{Rect, Size};
use crate::image::ImageData;
use crate::platform::{
    ButtonState, CursorIcon, Key, KeyModifiers, PlatformApplication, PlatformEvent, PlatformWindow,
    PlatformWindowCommand, PointerButton, WindowConfig,
};
use crate::renderer::Viewport;
use crate::svg::SvgData;
use crate::theme::Color;

const OP_ACTIVATE_SURFACE: u32 = 11;

mod buffer;
mod connection;
mod event_source;
mod gpu_renderer;
mod present;
mod pressed_keys;
mod renderer;
mod surface;
mod window;

use buffer::{PhysicalDirtyRect, SharedBuffer};
use connection::*;
use gpu_renderer::GpuSceneRenderer;
use present::damage_token_request;
use renderer::render_display_list;
use crate::typography::layout::TextLayoutKey;
use crate::platform::software_text::GlyphCache;
pub use renderer::{render_offscreen_xrgb, render_offscreen_xrgb_with_text};
use surface::{
    CompositorSurface, attach_buffer, attach_gpu_scene, renderer_caps, set_cursor_image,
    set_cursor_position, simple_token_request,
};
use window::{MochiOsWindow, checked_surface_size};

const COMPOSITOR_SERVICE_NAME: &str = "compositor.service";
const DISPLAY_SERVICE_NAME: &str = "display.driver";
const INPUT_SERVICE_NAME: &str = "input.service";
const WINDOW_OVERLAY_CAPABILITY: &str = "window.overlay";
const WINDOW_SECURE_OVERLAY_CAPABILITY: &str = "window.secure-overlay";
const DISPLAY_GET_INFO_OPCODE: u32 = 1;
const OP_CREATE_SURFACE: u32 = 1;
const OP_ATTACH_BUFFER: u32 = 2;
const OP_DAMAGE: u32 = 3;
const OP_COMMIT: u32 = 4;
const OP_DESTROY_SURFACE: u32 = 6;
const OP_SET_CURSOR_POSITION: u32 = 7;
const OP_SET_CURSOR_IMAGE: u32 = 8;
const OP_GET_RENDERER_CAPS: u32 = 9;
const OP_SET_TITLE: u32 = 10;
const OP_SET_INPUT_REGIONS: u32 = 12;
const OP_SET_KEYBOARD_CAPTURE: u32 = 13;
const OP_CONTEXT_MENU_SHOW: u32 = 121;
const OP_APPEARANCE_CHANGED: u32 = 123;
const ROLE_TOPLEVEL: u32 = 1;
const ROLE_BACKGROUND: u32 = 3;
const ROLE_PANEL: u32 = 4;
const ROLE_SECURE_OVERLAY: u32 = 5;
const ROLE_SYSTEM_MODAL: u32 = 6;
const PIXEL_FORMAT_XRGB8888: u32 = 1;
const PIXEL_FORMAT_ARGB8888_PREMULTIPLIED: u32 = 2;
const PIXEL_FORMAT_GPU_SCENE: u32 = 3;
const RENDERER_CAP_GPU_SCENE: u32 = 1;
const PAGE_SIZE: usize = 4096;
const MAX_SURFACE_EXTENT: u32 = 16_384;
const MAX_WINDOW_TITLE_BYTES: usize = 64;
const EVENT_POINTER_ENTER: u32 = 2;
const EVENT_POINTER_LEAVE: u32 = 3;
const EVENT_POINTER_MOTION: u32 = 4;
const EVENT_POINTER_BUTTON: u32 = 5;
const EVENT_KEY: u32 = 6;
const EVENT_CLOSE_REQUESTED: u32 = 7;
const EVENT_FOCUS_GAINED: u32 = 8;
const EVENT_FOCUS_LOST: u32 = 9;
const EVENT_FRAME_DONE: u32 = 10;
const EVENT_CONFIGURE: u32 = 11;
const EVENT_POINTER_SCROLL: u32 = 12;
const EVENT_CONTEXT_MENU_RESULT: u32 = 13;
const EVENT_APPEARANCE_CHANGED: u32 = 14;

fn surface_token_from_event(event: &[u8], len: usize) -> Option<u64> {
    if len < 24 || event.len() < len {
        return None;
    }
    let kind = u32::from_le_bytes(event.get(0..4)?.try_into().ok()?);
    let offset = if kind == EVENT_CONTEXT_MENU_RESULT {
        if len < 32 {
            return None;
        }
        24
    } else if matches!(
        kind,
        EVENT_POINTER_ENTER
            | EVENT_POINTER_LEAVE
            | EVENT_POINTER_MOTION
            | EVENT_POINTER_BUTTON
            | EVENT_KEY
            | EVENT_CLOSE_REQUESTED
            | EVENT_FOCUS_GAINED
            | EVENT_FOCUS_LOST
            | EVENT_FRAME_DONE
            | EVENT_CONFIGURE
            | EVENT_POINTER_SCROLL
            | EVENT_APPEARANCE_CHANGED
            | mochios_viewkit_gpu_protocol::window_management::EVENT_SOFTWARE_KEY
            | mochios_viewkit_gpu_protocol::window_management::EVENT_TEXT_INPUT_CHANGED
            | 15
    ) {
        16
    } else {
        return None;
    };
    let token = u64::from_le_bytes(event.get(offset..offset + 8)?.try_into().ok()?);
    (token != 0).then_some(token)
}
const INPUT_SUBSCRIBE_OPCODE: u32 = 0x5355_4253;
const INPUT_EVENT_SIZE: usize = 32;
const INPUT_EVENT_KIND_POINTER_MOVE: u16 = 2;
const INPUT_EVENT_KIND_POINTER_BUTTON: u16 = 3;
const INPUT_EVENT_KIND_POINTER_WHEEL: u16 = 4;
const INPUT_EVENT_KIND_POINTER_ABSOLUTE: u16 = 5;
const KEY_ESCAPE: u16 = 1;
const KEY_BACKSPACE: u16 = 2;
const KEY_TAB: u16 = 3;
const KEY_ENTER: u16 = 4;
const KEY_SPACE: u16 = 5;
const KEY_LEFT_ALT: u16 = 10;
const KEY_RIGHT_ALT: u16 = 11;
const KEY_CAPS_LOCK: u16 = 12;
const KEY_A: u16 = 32;
const KEY_DELETE: u16 = 79;
const KEY_HOME: u16 = 80;
const KEY_END: u16 = 81;
const KEY_LEFT: u16 = 82;
const KEY_RIGHT: u16 = 83;
const KEY_UP: u16 = 84;
const KEY_DOWN: u16 = 85;
const KEY_PAGE_UP: u16 = 86;
const KEY_PAGE_DOWN: u16 = 87;
const INPUT_FLAG_PRESS: u16 = 1 << 0;
const INPUT_FLAG_RELEASE: u16 = 1 << 1;
const INPUT_MOD_SHIFT: u32 = 1 << 0;
const INPUT_MOD_CONTROL: u32 = 1 << 1;
const INPUT_MOD_ALT: u32 = 1 << 2;
const CURSOR_SVG_PATH: &str = "/system/icons/cursor.svg";
const CURSOR_WIDTH: u32 = 16;
const CURSOR_HEIGHT: u32 = 27;
const CURSOR_HOTSPOT_X: f32 = 1.0;
const CURSOR_HOTSPOT_Y: f32 = 1.0;
const METRICS_INTERVAL_TICKS: u64 = 500;
const SLOW_FRAME_THRESHOLD_TICKS: u64 = 16;
const INITIAL_FRAME_LOGS: u64 = 8;

fn renderer_diagnostic(args: std::fmt::Arguments<'_>) {
    use std::io::Write;

    if mochi_user_platform::logger::write_status_fmt(args).is_err() {
        let _ = std::io::stderr().lock().write_fmt(args);
    }
}

static mut CREATE_SURFACE_REQ: [u8; 24] = [0; 24];
static mut ATTACH_BUFFER_REQ: [u8; 28] = [0; 28];
static mut TOKEN_REQ: [u8; 12] = [0; 12];
static mut DAMAGE_REQ: [u8; 28] = [0; 28];
static mut IPC_REPLY: [u8; 16] = [0; 16];
const EVENT_BUFFER_SIZE: usize = 4096;
const _: () = assert!(20 + CURSOR_WIDTH as usize * CURSOR_HEIGHT as usize * 4 <= 4128);
static mut EVENT_BUF: [u8; EVENT_BUFFER_SIZE] = [0; EVENT_BUFFER_SIZE];
static mut EVENT_OBJECT_HANDLES: mochi_user_platform::ipc::IpcObjectHandles =
    mochi_user_platform::ipc::IpcObjectHandles {
        count: 0,
        delivery_flags: 0,
        handles: [mochi_user_platform::ipc::IpcObjectHandle {
            handle: 0,
            reserved: 0,
            rights: 0,
        }; 4],
    };
static mut INPUT_SUBSCRIBE_REQ: [u8; 16] = [0; 16];
static mut INPUT_SUBSCRIBE_REPLY: [u8; 1] = [0; 1];

#[derive(Debug, thiserror::Error)]
pub enum MochiOsBackendError {
    #[error("mochiOS native mechanism failed: {0:?}")]
    Native(syscall::NativeError),

    #[error("mochiOS syscall failed: {0}")]
    Syscall(u64),

    #[error("mochiOS {stage} failed: {errno}")]
    Stage { stage: &'static str, errno: u64 },

    #[error("compositor.service was not found")]
    CompositorNotFound,

    #[error("invalid compositor reply")]
    InvalidReply,

    #[error("invalid window size")]
    InvalidWindowSize,

    #[error("arithmetic overflow")]
    ArithmeticOverflow,

    #[error("invalid compositor event")]
    InvalidEvent,
}

impl MochiOsBackendError {
    fn at(self, stage: &'static str) -> Self {
        match self {
            Self::Syscall(errno) => Self::Stage { stage, errno },
            error => error,
        }
    }
}

/// Owns a compositor background surface for the lifetime of the desktop session.
#[must_use = "dropping the desktop background removes its compositor surface"]
pub struct DesktopBackground {
    _surface: CompositorSurface,
    _buffer: SharedBuffer,
}

/// CPU raster prepared independently of the window-system connection.
pub struct DesktopBackgroundFrame {
    viewport: Viewport,
    pixmap: Pixmap,
    clear_color: Color,
}

impl DesktopBackground {
    /// Reads the current display size without touching the owner's IPC buffers.
    pub fn display_size() -> Result<Size, MochiOsBackendError> {
        display_surface_size().ok_or(MochiOsBackendError::InvalidWindowSize)
    }

    /// Prepares an aspect-preserving backdrop without compositor IPC.
    pub fn prepare(
        image: ImageData,
        requested_size: Size,
    ) -> Result<DesktopBackgroundFrame, MochiOsBackendError> {
        let (width, height) = checked_surface_size(requested_size)?;
        let viewport = Viewport::new(requested_size, width, height, 1.0);

        let image_scale =
            (width as f32 / image.width() as f32).max(height as f32 / image.height() as f32);
        let image_width = image.width() as f32 * image_scale;
        let image_height = image.height() as f32 * image_scale;
        let image_bounds = Rect::new(
            (width as f32 - image_width) * 0.5,
            (height as f32 - image_height) * 0.5,
            image_width,
            image_height,
        );
        let mut display_list = DisplayList::new();
        display_list.push(DrawCommand::Clear {
            color: Color::BLACK,
        });
        display_list.push(DrawCommand::DrawImage {
            command: ImageCommand {
                image,
                bounds: image_bounds,
                opacity: 1.0,
                sampling: ImageSampling::Bicubic,
            },
        });

        // This display list contains only Clear and DrawImage. Loading UI,
        // fallback and user fonts cannot affect its pixels and blocks the UI.
        let mut font_system =
            FontSystem::new_with_locale_and_db(String::new(), cosmic_text::fontdb::Database::new());
        let mut swash_cache = GlyphCache::default();
        let mut text_layout_cache = HashMap::new();
        let mut pixmap = None;
        let mut clip_masks = Vec::new();
        let bounds = viewport.logical_bounds();
        let clear_color = render_display_list(
            viewport,
            bounds,
            &display_list,
            &mut font_system,
            &mut swash_cache,
            &mut text_layout_cache,
            &mut pixmap,
            &mut clip_masks,
            false,
        )?;
        let pixmap = pixmap.ok_or(MochiOsBackendError::InvalidWindowSize)?;
        Ok(DesktopBackgroundFrame {
            viewport,
            pixmap,
            clear_color,
        })
    }

    /// Installs a prepared backdrop from the window-system owner thread.
    pub fn present(frame: DesktopBackgroundFrame) -> Result<Self, MochiOsBackendError> {
        require_window_overlay_capability()?;
        let compositor = find_compositor()?;
        let DesktopBackgroundFrame {
            viewport,
            pixmap,
            clear_color,
        } = frame;
        let width = pixmap.width();
        let height = pixmap.height();
        let surface = CompositorSurface::create(compositor, 0, ROLE_BACKGROUND, width, height)?;
        let mut buffer = SharedBuffer::new(width as usize, height as usize)?;
        let bounds = viewport.logical_bounds();
        attach_buffer(
            compositor,
            surface.token(),
            width as usize,
            height as usize,
            &pixmap,
            clear_color,
            &mut buffer,
            viewport,
            bounds,
            PIXEL_FORMAT_XRGB8888,
        )?;
        damage_token_request(compositor, surface.token(), viewport, bounds)?;
        simple_token_request(compositor, OP_COMMIT, surface.token())?;

        Ok(Self {
            _surface: surface,
            _buffer: buffer,
        })
    }

    /// Creates a screen-filling, aspect-preserving background on the calling thread.
    pub fn from_image(image: ImageData) -> Result<Self, MochiOsBackendError> {
        Self::present(Self::prepare(image, Self::display_size()?)?)
    }
}

pub struct MochiOsBackend<A>
where
    A: PlatformApplication,
{
    app: A,
    config: WindowConfig,
    font_system: Option<FontSystem>,
    font_watcher: crate::font::FontWatcher,
    swash_cache: GlyphCache,
    text_layout_cache: HashMap<TextLayoutKey, Buffer>,
    metrics: BackendMetrics,
    renderer_diagnostics: bool,
}

struct MochiWindowState {
    config: WindowConfig,
    event_endpoint: u64,
    surface: CompositorSurface,
    window: MochiOsWindow,
    shared_buffer: SharedBuffer,
    gpu_enabled: bool,
    pixel_format: u32,
    pressed_buttons: Vec<u16>,
    pixmap: Option<Pixmap>,
    clip_masks: Vec<Mask>,
    gpu_renderer: GpuSceneRenderer,
    gpu_scene: Vec<u8>,
    direct_input: bool,
    pointer_x: f32,
    pointer_y: f32,
    cursor_image: Option<ImageData>,
    cursor_dirty: Option<Rect>,
    clear_color: Color,
    pending_pointer_motion: PendingPointerMotion,
    pending_resize: Option<PendingResize>,
    close_accepted: bool,
    protected: Option<crate::platform::ProtectedPresentation>,
    protected_failed: bool,
    pressed_keys: pressed_keys::PressedKeys<Key>,
}

fn bind_protected(
    compositor: u64,
    surface: u64,
    binding: crate::platform::ProtectedPresentation,
) -> Result<(), MochiOsBackendError> {
    use mochi_user_platform::capability::{
        consent::{Correlation, Ticket},
        presentation::Command,
    };
    let destination = u32::try_from(compositor).map_err(|_| MochiOsBackendError::InvalidReply)?;
    connection::syscall_result(mochi_user_platform::presentation::command(
        destination,
        Command::Bind {
            correlation: Correlation {
                ticket: Ticket {
                    id: binding.ticket,
                    challenge: binding.challenge,
                },
                display: binding.display,
            },
            surface,
        },
        None,
    ))
    .map(|_| ())
    .map_err(|error| error.at("protected presentation binding"))
}

struct PendingResize {
    width: u32,
    height: u32,
    received_at: Option<u64>,
}

struct ResizeTiming {
    received_at: u64,
    resize_started_at: u64,
    buffer_ready_at: u64,
}

#[derive(Default)]
struct PendingPointerMotion {
    absolute: Option<(f32, f32)>,
    compositor_position: Option<(f32, f32)>,
    relative_dx: f32,
    relative_dy: f32,
    pending: bool,
}

#[derive(Default)]
struct BackendMetrics {
    next_report_tick: u64,
    full_frames: u64,
    cursor_frames: u64,
    frame_logs_emitted: u64,
    input_events: u64,
    coalesced_pointer_events: u64,
    draw_cycles: u64,
    render_cycles: u64,
    attach_cycles: u64,
    commit_cycles: u64,
}

impl<A> MochiOsBackend<A>
where
    A: PlatformApplication,
{
    pub fn new(app: A, config: WindowConfig) -> Self {
        Self {
            app,
            config,
            font_system: None,
            font_watcher: crate::font::FontWatcher::new(),
            swash_cache: GlyphCache::default(),
            text_layout_cache: HashMap::new(),
            metrics: BackendMetrics::default(),
            renderer_diagnostics: std::env::var_os("VIEWKIT_RENDERER_DIAGNOSTICS").is_some()
                || std::env::args_os()
                    .skip(1)
                    .any(|arg| arg == "--viewkit-renderer-diagnostics"),
        }
    }

    fn create_window_state(
        &mut self,
        compositor: u64,
        event_endpoint: u64,
        id: crate::app::WindowId,
        config: WindowConfig,
    ) -> Result<MochiWindowState, MochiOsBackendError> {
        if config.secure_overlay {
            require_window_secure_overlay_capability()?;
        } else if config.fullscreen || config.system_modal {
            require_window_overlay_capability()?;
        }
        let requested_size = if config.fullscreen {
            display_surface_size().unwrap_or(config.size)
        } else {
            config.size
        };
        let (width, height) = checked_surface_size(requested_size)?;
        let viewport = scaled_viewport(width, height, self.app.interface_scale_factor());
        let role = if config.secure_overlay {
            ROLE_SECURE_OVERLAY
        } else if config.system_modal {
            ROLE_SYSTEM_MODAL
        } else if config.fullscreen {
            ROLE_PANEL
        } else {
            ROLE_TOPLEVEL
        };
        let pixel_format = if config.fullscreen {
            PIXEL_FORMAT_ARGB8888_PREMULTIPLIED
        } else {
            PIXEL_FORMAT_XRGB8888
        };
        let surface = CompositorSurface::create(compositor, event_endpoint, role, width, height)
            .map_err(|error| error.at("surface creation"))?;
        let protected = self.app.protected_presentation(id);
        let window = MochiOsWindow::new(
            id,
            viewport,
            compositor,
            surface.token(),
            role == ROLE_TOPLEVEL && protected.is_none(),
        );
        if let Some(binding) = protected {
            bind_protected(compositor, surface.token(), binding)?;
        }
        if role == ROLE_TOPLEVEL {
            if protected.is_none() {
                let _ = simple_token_request(compositor,
                    mochios_viewkit_gpu_protocol::window_management::DISPATCH_READY, surface.token());
            }
            window
                .set_compositor_title(&config.title)
                .map_err(|error| error.at("window title configuration"))?;
        }
        let gpu_enabled = renderer_caps(compositor) & RENDERER_CAP_GPU_SCENE != 0;
        perf_log(&format!(
            "viewkit/mochios quality physical={}x{} logical={}x{} scale={} gpu={} atlas={}x{} vertices={} alpha=premultiplied color=encoded-unorm text=grayscale-hinted clip=coverage-fringe\n",
            viewport.physical_width,
            viewport.physical_height,
            viewport.logical_size.width,
            viewport.logical_size.height,
            viewport.scale_factor,
            gpu_enabled,
            mochios_viewkit_gpu_protocol::ATLAS_WIDTH,
            mochios_viewkit_gpu_protocol::ATLAS_HEIGHT,
            mochios_viewkit_gpu_protocol::MAX_VERTICES
        ));
        let shared_buffer = if gpu_enabled {
            SharedBuffer::new_gpu_scene(width as usize, height as usize)
                .map_err(|error| error.at("GPU shared buffer allocation"))?
        } else {
            SharedBuffer::new(width as usize, height as usize)
                .map_err(|error| error.at("pixel shared buffer allocation"))?
        };
        let pointer_x = (viewport.logical_size.width / 2.0).max(0.0);
        let pointer_y = (viewport.logical_size.height / 2.0).max(0.0);
        let mut cursor_image = None;
        if config.fullscreen {
            cursor_image = load_cursor_image();
            if let Some(image) = cursor_image.as_ref() {
                set_cursor_image(compositor, image)?;
                set_cursor_position(
                    compositor,
                    pointer_x * viewport.scale_factor as f32,
                    pointer_y * viewport.scale_factor as f32,
                    true,
                )?;
            }
        }
        let state = MochiWindowState {
            protected,
            protected_failed: false,
            pressed_keys: pressed_keys::PressedKeys::new(),
            config,
            event_endpoint,
            surface,
            window,
            shared_buffer,
            gpu_enabled,
            pixel_format,
            pressed_buttons: Vec::new(),
            pixmap: None,
            clip_masks: Vec::new(),
            gpu_renderer: GpuSceneRenderer::new(),
            gpu_scene: Vec::new(),
            direct_input: false,
            pointer_x,
            pointer_y,
            cursor_image,
            cursor_dirty: None,
            clear_color: Color::BLACK,
            pending_pointer_motion: PendingPointerMotion::default(),
            pending_resize: None,
            close_accepted: false,
        };
        self.log_backend_started(&state, (width, height));
        self.app
            .handle_event(PlatformEvent::Resumed { viewport }, &state.window);
        state.window.request_redraw();
        Ok(state)
    }

    pub fn run(mut self) -> Result<(), MochiOsBackendError> {
        let compositor = find_compositor()?;
        let application_endpoint = create_event_endpoint()?;
        let _wake = crate::dispatch::install_wake(move || {
            mochi_user_platform::ipc::send(application_endpoint, b"VKUIWAKE00000000").is_ok()
        });
        let mut state = self.create_window_state(
            compositor,
            application_endpoint,
            crate::app::WindowId::PRIMARY,
            self.config.clone(),
        )?;
        let mut windows = vec![state];
        let mut pressure_check = Instant::now();
        let mut constrained = false;

        let mut display_list = DisplayList::new();
        let mut first_frame_presented = false;
        'event_loop: loop {
            let mut handled_work = self.app.process_ui_notifications();
            if self.app.should_exit() {
                break 'event_loop Ok(());
            }
            for command in self.app.take_window_commands() {
                match command {
                    PlatformWindowCommand::Open { id, config } => {
                        if !windows.iter().any(|state| state.window.id() == id) {
                            windows.push(self.create_window_state(
                                compositor,
                                application_endpoint,
                                id,
                                config,
                            )?);
                        }
                    }
                    PlatformWindowCommand::Close { id } => {
                        windows.retain(|state| state.window.id() != id);
                    }
                    PlatformWindowCommand::RequestClose { id } => {
                        if let Some(index) =
                            windows.iter().position(|state| state.window.id() == id)
                        {
                            let mut state = windows.remove(index);
                            if !self.app.should_close_window(&state.window) {
                                state.close_accepted = false;
                                windows.insert(index, state);
                            }
                        }
                    }
                    PlatformWindowCommand::Redraw { id } => {
                        if let Some(state) = windows.iter().find(|state| state.window.id() == id) {
                            state.window.request_redraw();
                        }
                    }
                }
                handled_work = true;
            }
            if self.app.should_exit() {
                break 'event_loop Ok(());
            }
            while let Some((sender, len, event, handles)) = try_recv_event()? {
                if is_application_reopen_message(len, &event) {
                    if let Some(state) = windows.last() {
                        let _ = simple_token_request(
                            compositor,
                            OP_ACTIVATE_SURFACE,
                            state.surface.token(),
                        );
                    }
                    self.app.reopen();
                } else {
                    self.dispatch_mailbox_message(
                        sender,
                        compositor,
                        len,
                        event,
                        handles,
                        &mut windows,
                    )?;
                }
                handled_work = true;
            }

            if pressure_check.elapsed().as_secs() >= 1 {
                pressure_check = Instant::now();
                if let Some(free) = syscall::memory::available_mib() {
                    // Drop only rebuildable data once per crossing. Redrawing
                    // immediately would reallocate every hidden window's atlas.
                    if free < 96 && !constrained {
                        constrained = true;
                        self.swash_cache = GlyphCache::default();
                        self.text_layout_cache.clear();
                        for state in &mut windows {
                            state.gpu_renderer.trim_idle_cache();
                        }
                    } else if free >= 160 {
                        constrained = false;
                    }
                }
            }

            if self.font_watcher.revision_changed() {
                self.font_system = None;
                self.swash_cache = GlyphCache::default();
                self.text_layout_cache.clear();
                for state in &mut windows {
                    state.gpu_renderer.invalidate_fonts();
                    state.window.request_redraw();
                }
            }
            let window_count = windows.len();
            for _ in 0..window_count {
                let mut state = windows.remove(0);
                let token = state.surface.token();
                if state.close_accepted {
                    handled_work = true;
                    continue;
                }
                // The last configure in a batch can return to the current size.
                // Keep the shared buffer and layout when the client size is unchanged.
                let mut resize_timing = None;
                if let Some(PendingResize {
                    width,
                    height,
                    received_at,
                }) = state.pending_resize.take()
                    && (width, height) != (state.window.width(), state.window.height())
                {
                    let resize_started_at = received_at.map(|_| perf_tick());
                    let viewport =
                        scaled_viewport(width, height, self.app.interface_scale_factor());
                    state.window.set_viewport(viewport);
                    state.shared_buffer = if state.gpu_enabled {
                        SharedBuffer::new_gpu_scene(width as usize, height as usize)?
                    } else {
                        SharedBuffer::new(width as usize, height as usize)?
                    };
                    state.pixmap = None;
                    state.clip_masks.clear();
                    resize_timing = received_at.zip(resize_started_at).map(
                        |(received_at, resize_started_at)| ResizeTiming {
                            received_at,
                            resize_started_at,
                            buffer_ready_at: perf_tick(),
                        },
                    );
                    self.app
                        .handle_event(PlatformEvent::Resized { viewport }, &state.window);
                    state.window.request_redraw();
                    handled_work = true;
                }
                if self.flush_pending_pointer_motion(&mut state) {
                    handled_work = true;
                }

                let updated = self.app.update_if_due(state.window.id(), Instant::now());
                let redraw_due = self
                    .app
                    .next_redraw_at(state.window.id())
                    .is_some_and(|deadline| deadline <= Instant::now());

                let redraw_requested = state.window.take_redraw_requested();
                if redraw_requested || redraw_due || updated {
                    let cursor_position_dirty =
                        state.cursor_dirty.is_some() && state.cursor_image.is_some();
                    if self.font_system.is_none() {
                        self.font_system = Some(create_font_system());
                    }
                    display_list.clear();
                    let frame_start = perf_counter();
                    let frame_tick_start = perf_tick();
                    let draw_start = perf_counter();
                    let mut dirty_bounds = self.app.draw(&state.window, &mut display_list);
                    // A running application can enter protected input without
                    // destroying its window or its other sessions. Bind the
                    // exact frame containing the question before commit.
                    let protected = self.app.protected_presentation(state.window.id());
                    if protected != state.protected {
                        state.protected = protected;
                        state.protected_failed = false;
                        if let Some(binding) = protected {
                            if bind_protected(compositor, token, binding).is_err() {
                                state.protected_failed = true;
                                self.app.protected_presentation_failed(state.window.id());
                                state.window.request_redraw();
                            }
                        }
                        dirty_bounds = state.window.viewport().logical_bounds();
                    }
                    if state.protected_failed {
                        windows.push(state);
                        handled_work = true;
                        continue;
                    }
                    state
                        .window
                        .set_input_regions(display_list.input_regions())?;
                    if self.font_watcher.display_changed(&display_list) {
                        self.font_system = Some(create_font_system());
                        self.swash_cache = GlyphCache::default();
                        self.text_layout_cache.clear();
                        state.gpu_renderer.invalidate_fonts();
                        for other in &mut windows {
                            other.gpu_renderer.invalidate_fonts();
                        }
                        dirty_bounds = state.window.viewport().logical_bounds();
                    }
                    let draw_cycles = perf_counter_elapsed(draw_start);
                    self.metrics.draw_cycles = self.metrics.draw_cycles.saturating_add(draw_cycles);
                    if let Some(cursor_rect) =
                        Self::current_cursor_rect(&state, state.window.viewport())
                    {
                        dirty_bounds = dirty_bounds.union(cursor_rect);
                    }
                    state.cursor_dirty = None;
                    let render_start = perf_counter();
                    let mut gpu_scene = None;
                    if state.gpu_enabled {
                        match state.gpu_renderer.render(
                            state.window.viewport(),
                            dirty_bounds,
                            &display_list,
                            self.font_system
                                .as_mut()
                                .ok_or(MochiOsBackendError::InvalidWindowSize)?,
                            &mut self.swash_cache.raster,
                            &mut self.text_layout_cache,
                            state.config.fullscreen,
                            &mut state.gpu_scene,
                        ) {
                            Ok(()) => gpu_scene = Some(state.gpu_scene.as_slice()),
                            Err(error) => {
                                perf_log(&format!(
                                    "viewkit/mochios renderer-switch gpu->cpu reason={error:?} physical={}x{} scale={} full-repaint=true\n",
                                    state.window.width(),
                                    state.window.height(),
                                    state.window.viewport().scale_factor
                                ));
                                dirty_bounds = crate::renderer::raster_damage(
                                    state.window.viewport(),
                                    dirty_bounds,
                                    false,
                                );
                                state.pixmap = None;
                                state.gpu_enabled = false;
                                state.shared_buffer = SharedBuffer::new(
                                    state.window.width() as usize,
                                    state.window.height() as usize,
                                )?;
                            }
                        }
                    }
                    let clear_color = if gpu_scene.is_some() {
                        Color::TRANSPARENT
                    } else {
                        render_display_list(
                            state.window.viewport(),
                            dirty_bounds,
                            &display_list,
                            self.font_system
                                .as_mut()
                                .ok_or(MochiOsBackendError::InvalidWindowSize)?,
                            &mut self.swash_cache,
                            &mut self.text_layout_cache,
                            &mut state.pixmap,
                            &mut state.clip_masks,
                            state.config.fullscreen,
                        )?
                    };
                    let render_cycles = perf_counter_elapsed(render_start);
                    self.metrics.render_cycles =
                        self.metrics.render_cycles.saturating_add(render_cycles);
                    state.clear_color = clear_color;
                    let attach_start = perf_counter();
                    if let Some(scene) = gpu_scene.as_deref() {
                        attach_gpu_scene(
                            compositor,
                            token,
                            state.window.width() as usize,
                            state.window.height() as usize,
                            scene,
                            &mut state.shared_buffer,
                        )
                        .map_err(|error| error.at("GPU scene attach"))?;
                    } else {
                        let pixmap = state
                            .pixmap
                            .as_ref()
                            .ok_or(MochiOsBackendError::InvalidWindowSize)?;
                        attach_buffer(
                            compositor,
                            token,
                            state.window.width() as usize,
                            state.window.height() as usize,
                            pixmap,
                            clear_color,
                            &mut state.shared_buffer,
                            state.window.viewport(),
                            dirty_bounds,
                            state.pixel_format,
                        )
                        .map_err(|error| error.at("pixel buffer attach"))?;
                    }
                    let attach_cycles = perf_counter_elapsed(attach_start);
                    self.metrics.attach_cycles =
                        self.metrics.attach_cycles.saturating_add(attach_cycles);
                    let commit_start = perf_counter();
                    damage_token_request(compositor, token, state.window.viewport(), dirty_bounds)
                        .map_err(|error| error.at("surface damage"))?;
                    simple_token_request(compositor, OP_COMMIT, token)
                        .map_err(|error| error.at("surface commit"))?;
                    if !first_frame_presented {
                        self.app.first_frame_presented();
                        first_frame_presented = true;
                        register_with_workspace(application_endpoint);
                    }
                    if cursor_position_dirty {
                        let scale = state.window.viewport().scale_factor as f32;
                        set_cursor_position(
                            compositor,
                            state.pointer_x * scale,
                            state.pointer_y * scale,
                            true,
                        )?;
                    }
                    let commit_cycles = perf_counter_elapsed(commit_start);
                    self.metrics.commit_cycles =
                        self.metrics.commit_cycles.saturating_add(commit_cycles);
                    self.metrics.full_frames = self.metrics.full_frames.saturating_add(1);
                    if let Some(timing) = resize_timing {
                        let submitted_at = perf_tick();
                        renderer_diagnostic(format_args!(
                            "viewkit/mochios resize size={}x{} gpu={} recv_tick={} queue_ticks={} buffer_ticks={} layout_ticks={} frame_ticks={} draw={}cy render={}cy attach={}cy commit={}cy\n",
                            state.window.width(),
                            state.window.height(),
                            state.gpu_enabled,
                            timing.received_at,
                            timing.resize_started_at.saturating_sub(timing.received_at),
                            timing
                                .buffer_ready_at
                                .saturating_sub(timing.resize_started_at),
                            frame_tick_start.saturating_sub(timing.buffer_ready_at),
                            submitted_at.saturating_sub(frame_tick_start),
                            draw_cycles,
                            render_cycles,
                            attach_cycles,
                            commit_cycles,
                        ));
                    }
                    self.report_frame_timing(
                        "full",
                        perf_counter_elapsed(frame_start),
                        perf_tick_elapsed(frame_tick_start),
                        draw_cycles,
                        render_cycles,
                        attach_cycles,
                        commit_cycles,
                        dirty_bounds,
                    );
                    self.report_metrics_if_due();
                    handled_work = true;
                } else if let Some(dirty_bounds) = state.cursor_dirty.take() {
                    if state.cursor_image.is_some() {
                        let frame_start = perf_counter();
                        let frame_tick_start = perf_tick();
                        let commit_start = perf_counter();
                        let scale = state.window.viewport().scale_factor as f32;
                        set_cursor_position(
                            compositor,
                            state.pointer_x * scale,
                            state.pointer_y * scale,
                            true,
                        )?;
                        let commit_cycles = perf_counter_elapsed(commit_start);
                        self.metrics.commit_cycles =
                            self.metrics.commit_cycles.saturating_add(commit_cycles);
                        self.metrics.cursor_frames = self.metrics.cursor_frames.saturating_add(1);
                        self.report_frame_timing(
                            "cursor",
                            perf_counter_elapsed(frame_start),
                            perf_tick_elapsed(frame_tick_start),
                            0,
                            0,
                            0,
                            commit_cycles,
                            dirty_bounds,
                        );
                        self.report_metrics_if_due();
                        handled_work = true;
                    }
                }
                windows.push(state);
            }

            if !handled_work {
                let can_block = windows.is_empty()
                    || (windows.len() == 1
                        && self.app.next_redraw_at(windows[0].window.id()).is_none()
                        && self.app.next_update_at(windows[0].window.id()).is_none());
                if can_block {
                    let endpoint = windows
                        .first()
                        .map_or(application_endpoint, |state| state.event_endpoint);
                    if let Some((sender, len, event, handles)) = read_event_blocking(endpoint)? {
                        if is_application_reopen_message(len, &event) {
                            if let Some(state) = windows.last() {
                                let _ = simple_token_request(
                                    compositor,
                                    OP_ACTIVATE_SURFACE,
                                    state.surface.token(),
                                );
                            }
                            self.app.reopen();
                        } else {
                            self.dispatch_mailbox_message(
                                sender,
                                compositor,
                                len,
                                event,
                                handles,
                                &mut windows,
                            )?;
                        }
                    }
                } else {
                    // Multiple windows and scheduled redraws need a bounded
                    // wait. Do not continuously poll the mailbox and clock.
                    if syscall::call1(syscall::SyscallNumber::Sleep, 1).is_err() {
                        let _ = syscall::call0(syscall::SyscallNumber::ThreadYield);
                    }
                }
            }
        }
    }

    fn dispatch_mailbox_message(
        &mut self,
        sender: u64,
        compositor: u64,
        len: usize,
        event: [u8; EVENT_BUFFER_SIZE],
        mut handles: ReceivedHandles,
        windows: &mut [MochiWindowState],
    ) -> Result<(), MochiOsBackendError> {
        use mochios_viewkit_gpu_protocol::window_management as wm;
        if len == 32 && event[..4] == wm::EVENT_DISPATCH.to_le_bytes() {
            if sender == compositor && sender != 0 {
                let token = u64::from_le_bytes(event[4..12].try_into().unwrap());
                if windows.iter().any(|w| w.surface.token() == token) {
                    let _ = simple_token_request(compositor, wm::DISPATCH_READY, token);
                }
            }
            return Ok(());
        }
        let message_len = len.min(event.len());
        // Drop attached owners normally, before any platform callback sees a
        // forged window event. Numeric surface tokens do not prove a sender.
        if !event_source::accepts(sender, compositor, &event[..message_len]) {
            return Ok(());
        }
        if event[..message_len].starts_with(&EVENT_TOUCH_CONTACT.to_le_bytes()) {
            let Some(contact) = TouchContact::decode(&event[..message_len]) else {
                return Ok(());
            };
            if !handles.as_mut_slice().is_empty() {
                return Ok(());
            }
            if let Some(state) = windows
                .iter_mut()
                .find(|state| state.surface.token() == contact.surface)
            {
                self.flush_pending_pointer_motion(state);
                self.metrics.input_events = self.metrics.input_events.saturating_add(1);
                let event = super::touch::platform_event(contact, state.window.viewport().scale_factor);
                self.app.handle_event(event, &state.window);
            }
            return Ok(());
        }
        if &event[..message_len] == b"VKUIWAKE00000000" && handles.as_mut_slice().is_empty() {
            self.app.process_ui_notifications();
            return Ok(());
        }
        if self
            .app
            .handle_platform_message_with_handles(&event[..message_len], handles.as_mut_slice())
        {
            for state in windows {
                state.window.request_redraw();
            }
            return Ok(());
        }
        if !handles.as_mut_slice().is_empty() {
            return Ok(());
        }

        let target = match surface_token_from_event(&event, message_len) {
            Some(token) => windows
                .iter()
                .position(|state| state.surface.token() == token),
            None => (windows.len() == 1)
                .then_some(0)
                .or_else(|| windows.iter().position(|state| state.config.fullscreen)),
        };
        let Some(target) = target else {
            return Ok(());
        };
        self.handle_or_queue_event_message(len, event, &mut windows[target])?;
        self.flush_pending_pointer_motion(&mut windows[target]);
        Ok(())
    }

    fn handle_event_message(
        &mut self,
        len: usize,
        event: [u8; 32],
        state: &mut MochiWindowState,
    ) -> Result<(), MochiOsBackendError> {
        if state.direct_input && len == INPUT_EVENT_SIZE && self.handle_input_event(event, state) {
            return Ok(());
        }

        self.handle_compositor_event(event, state)
    }

    fn handle_or_queue_event_message(
        &mut self,
        len: usize,
        event: [u8; EVENT_BUFFER_SIZE],
        state: &mut MochiWindowState,
    ) -> Result<(), MochiOsBackendError> {
        let message_len = len.min(event.len());
        if self.app.handle_platform_message(&event[..message_len]) {
            state.window.request_redraw();
            return Ok(());
        }

        let core_event = event_source::core_event(&event[..message_len]);
        if len >= 12 && Self::queue_compositor_pointer_motion(state, core_event) {
            self.metrics.input_events = self.metrics.input_events.saturating_add(1);
            self.metrics.coalesced_pointer_events =
                self.metrics.coalesced_pointer_events.saturating_add(1);
            return Ok(());
        }
        if state.direct_input
            && len == INPUT_EVENT_SIZE
            && Self::queue_pointer_motion(state, core_event)
        {
            self.metrics.input_events = self.metrics.input_events.saturating_add(1);
            self.metrics.coalesced_pointer_events =
                self.metrics.coalesced_pointer_events.saturating_add(1);
            return Ok(());
        }

        self.flush_pending_pointer_motion(state);
        self.metrics.input_events = self.metrics.input_events.saturating_add(1);
        self.handle_event_message(len, core_event, state)
    }

    fn queue_pointer_motion(state: &mut MochiWindowState, event: [u8; 32]) -> bool {
        let kind = u16::from_le_bytes([event[0], event[1]]);
        match kind {
            INPUT_EVENT_KIND_POINTER_MOVE => {
                let dx = i32::from_le_bytes([event[12], event[13], event[14], event[15]]) as f32;
                let dy = i32::from_le_bytes([event[16], event[17], event[18], event[19]]) as f32;
                state.pending_pointer_motion.relative_dx += dx;
                state.pending_pointer_motion.relative_dy += dy;
                state.pending_pointer_motion.pending = true;
                true
            }
            INPUT_EVENT_KIND_POINTER_ABSOLUTE => {
                let raw_x = i32::from_le_bytes([event[12], event[13], event[14], event[15]])
                    .clamp(0, 32_767) as f32;
                let raw_y = i32::from_le_bytes([event[16], event[17], event[18], event[19]])
                    .clamp(0, 32_767) as f32;
                state.pending_pointer_motion.absolute = Some((raw_x, raw_y));
                state.pending_pointer_motion.relative_dx = 0.0;
                state.pending_pointer_motion.relative_dy = 0.0;
                state.pending_pointer_motion.pending = true;
                true
            }
            _ => false,
        }
    }

    fn queue_compositor_pointer_motion(state: &mut MochiWindowState, event: [u8; 32]) -> bool {
        if u32::from_le_bytes([event[0], event[1], event[2], event[3]]) != EVENT_POINTER_MOTION {
            return false;
        }
        let x = i32::from_le_bytes([event[4], event[5], event[6], event[7]]) as f32;
        let y = i32::from_le_bytes([event[8], event[9], event[10], event[11]]) as f32;
        state.pending_pointer_motion.absolute = None;
        state.pending_pointer_motion.compositor_position = Some((x, y));
        state.pending_pointer_motion.relative_dx = 0.0;
        state.pending_pointer_motion.relative_dy = 0.0;
        state.pending_pointer_motion.pending = true;
        true
    }

    fn flush_pending_pointer_motion(&mut self, state: &mut MochiWindowState) -> bool {
        if !state.pending_pointer_motion.pending {
            return false;
        }

        let bounds = state.window.viewport().logical_bounds();
        if let Some((x, y)) = state.pending_pointer_motion.compositor_position.take() {
            let scale = state.window.viewport().scale_factor as f32;
            state.pointer_x = x / scale;
            state.pointer_y = y / scale;
        } else if let Some((raw_x, raw_y)) = state.pending_pointer_motion.absolute.take() {
            state.pointer_x = bounds.origin.x + (raw_x / 32_767.0) * bounds.size.width;
            state.pointer_y = bounds.origin.y + (raw_y / 32_767.0) * bounds.size.height;
        }
        let max_x = (bounds.origin.x + bounds.size.width).max(bounds.origin.x);
        let max_y = (bounds.origin.y + bounds.size.height).max(bounds.origin.y);
        let scale = state.window.viewport().scale_factor as f32;
        state.pointer_x = (state.pointer_x + state.pending_pointer_motion.relative_dx / scale)
            .clamp(bounds.origin.x, max_x);
        state.pointer_y = (state.pointer_y + state.pending_pointer_motion.relative_dy / scale)
            .clamp(bounds.origin.y, max_y);

        state.pending_pointer_motion.relative_dx = 0.0;
        state.pending_pointer_motion.relative_dy = 0.0;
        state.pending_pointer_motion.pending = false;

        self.app.handle_event(
            PlatformEvent::PointerMoved {
                x: state.pointer_x,
                y: state.pointer_y,
            },
            &state.window,
        );
        true
    }

    fn handle_input_event(&mut self, event: [u8; 32], state: &mut MochiWindowState) -> bool {
        let kind = u16::from_le_bytes([event[0], event[1]]);
        match kind {
            INPUT_EVENT_KIND_POINTER_MOVE => {
                let previous = Self::current_cursor_rect(state, state.window.viewport());
                let dx = i32::from_le_bytes([event[12], event[13], event[14], event[15]]) as f32;
                let dy = i32::from_le_bytes([event[16], event[17], event[18], event[19]]) as f32;
                let bounds = state.window.viewport().logical_bounds();
                let max_x = (bounds.origin.x + bounds.size.width).max(bounds.origin.x);
                let max_y = (bounds.origin.y + bounds.size.height).max(bounds.origin.y);
                let scale = state.window.viewport().scale_factor as f32;
                state.pointer_x = (state.pointer_x + dx / scale).clamp(bounds.origin.x, max_x);
                state.pointer_y = (state.pointer_y + dy / scale).clamp(bounds.origin.y, max_y);
                self.app.handle_event(
                    PlatformEvent::PointerMoved {
                        x: state.pointer_x,
                        y: state.pointer_y,
                    },
                    &state.window,
                );
                Self::mark_cursor_dirty(state, state.window.viewport(), previous);
                true
            }
            INPUT_EVENT_KIND_POINTER_ABSOLUTE => {
                let previous = Self::current_cursor_rect(state, state.window.viewport());
                let raw_x = i32::from_le_bytes([event[12], event[13], event[14], event[15]])
                    .clamp(0, 32_767) as f32;
                let raw_y = i32::from_le_bytes([event[16], event[17], event[18], event[19]])
                    .clamp(0, 32_767) as f32;
                let bounds = state.window.viewport().logical_bounds();
                state.pointer_x = bounds.origin.x + (raw_x / 32_767.0) * bounds.size.width;
                state.pointer_y = bounds.origin.y + (raw_y / 32_767.0) * bounds.size.height;
                self.app.handle_event(
                    PlatformEvent::PointerMoved {
                        x: state.pointer_x,
                        y: state.pointer_y,
                    },
                    &state.window,
                );
                Self::mark_cursor_dirty(state, state.window.viewport(), previous);
                true
            }
            INPUT_EVENT_KIND_POINTER_BUTTON => {
                let flags = u16::from_le_bytes([event[2], event[3]]);
                let detail = u16::from_le_bytes([event[6], event[7]]);
                let button = match detail {
                    1 => PointerButton::Primary,
                    2 => PointerButton::Secondary,
                    3 => PointerButton::Middle,
                    other => PointerButton::Other(other),
                };
                let button_state = if flags & INPUT_FLAG_PRESS != 0 {
                    ButtonState::Pressed
                } else if flags & INPUT_FLAG_RELEASE != 0 {
                    ButtonState::Released
                } else {
                    return true;
                };
                self.app.handle_event(
                    PlatformEvent::PointerButton {
                        button,
                        state: button_state,
                    },
                    &state.window,
                );
                true
            }
            INPUT_EVENT_KIND_POINTER_WHEEL => {
                let delta_x =
                    i32::from_le_bytes([event[12], event[13], event[14], event[15]]) as f32;
                let delta_y =
                    i32::from_le_bytes([event[16], event[17], event[18], event[19]]) as f32;
                self.app
                    .handle_event(PlatformEvent::Scroll { delta_x, delta_y }, &state.window);
                true
            }
            _ => false,
        }
    }

    fn report_metrics_if_due(&mut self) {
        if !self.renderer_diagnostics {
            return;
        }
        let now = perf_tick();
        if self.metrics.next_report_tick == 0 {
            self.metrics.next_report_tick = now.saturating_add(METRICS_INTERVAL_TICKS);
        }
        if now < self.metrics.next_report_tick {
            return;
        }

        let mut line = String::new();
        let _ = write!(
            line,
            "viewkit/mochios stats: full={} cursor={} input={} coalesced={} draw={}cy render={}cy attach={}cy commit={}cy\n",
            self.metrics.full_frames,
            self.metrics.cursor_frames,
            self.metrics.input_events,
            self.metrics.coalesced_pointer_events,
            self.metrics.draw_cycles,
            self.metrics.render_cycles,
            self.metrics.attach_cycles,
            self.metrics.commit_cycles,
        );
        renderer_diagnostic(format_args!("{line}"));

        self.metrics.full_frames = 0;
        self.metrics.cursor_frames = 0;
        self.metrics.input_events = 0;
        self.metrics.coalesced_pointer_events = 0;
        self.metrics.draw_cycles = 0;
        self.metrics.render_cycles = 0;
        self.metrics.attach_cycles = 0;
        self.metrics.commit_cycles = 0;
        self.metrics.next_report_tick = now.saturating_add(METRICS_INTERVAL_TICKS);
    }

    fn report_frame_timing(
        &mut self,
        kind: &str,
        total_cycles: u64,
        total_ticks: u64,
        draw_cycles: u64,
        render_cycles: u64,
        attach_cycles: u64,
        commit_cycles: u64,
        dirty_bounds: Rect,
    ) {
        if !self.renderer_diagnostics {
            return;
        }
        let force_initial = self.metrics.frame_logs_emitted < INITIAL_FRAME_LOGS;
        if !force_initial && total_ticks < SLOW_FRAME_THRESHOLD_TICKS {
            return;
        }
        self.metrics.frame_logs_emitted = self.metrics.frame_logs_emitted.saturating_add(1);
        let label = if total_ticks < SLOW_FRAME_THRESHOLD_TICKS {
            "frame"
        } else {
            "slow-frame"
        };
        let mut line = String::new();
        let _ = write!(
            line,
            "viewkit/mochios {} kind={} total={}cy ticks={} draw={}cy render={}cy attach={}cy commit={}cy dirty=({:.0},{:.0} {:.0}x{:.0})\n",
            label,
            kind,
            total_cycles,
            total_ticks,
            draw_cycles,
            render_cycles,
            attach_cycles,
            commit_cycles,
            dirty_bounds.origin.x,
            dirty_bounds.origin.y,
            dirty_bounds.size.width,
            dirty_bounds.size.height,
        );
        renderer_diagnostic(format_args!("{line}"));
    }

    fn log_backend_started(&self, state: &MochiWindowState, size: (u32, u32)) {
        if !self.renderer_diagnostics {
            return;
        }
        let mut line = String::new();
        let _ = write!(
            line,
            "viewkit/mochios perf-start fullscreen={} size={}x{} direct_input={}\n",
            state.config.fullscreen, size.0, size.1, state.direct_input,
        );
        renderer_diagnostic(format_args!("{line}"));
    }

    fn current_cursor_rect(state: &MochiWindowState, viewport: Viewport) -> Option<Rect> {
        state.cursor_image.as_ref()?;
        let bounds = viewport.logical_bounds();
        Some(
            Rect::new(
                state.pointer_x - CURSOR_HOTSPOT_X,
                state.pointer_y - CURSOR_HOTSPOT_Y,
                CURSOR_WIDTH as f32,
                CURSOR_HEIGHT as f32,
            )
            .intersection(bounds)
            .unwrap_or_else(|| Rect::new(state.pointer_x, state.pointer_y, 1.0, 1.0)),
        )
    }

    fn mark_cursor_dirty(state: &mut MochiWindowState, viewport: Viewport, previous: Option<Rect>) {
        let Some(current) = Self::current_cursor_rect(state, viewport) else {
            return;
        };
        let dirty = previous
            .map_or(current, |previous| previous.union(current))
            .expanded(2.0);
        state.cursor_dirty = Some(state.cursor_dirty.map_or(dirty, |old| old.union(dirty)));
    }

    fn handle_compositor_event(
        &mut self,
        event: [u8; 32],
        state: &mut MochiWindowState,
    ) -> Result<(), MochiOsBackendError> {
        let kind = unsafe { read_u32_raw(event.as_ptr(), 0) };
        let a = unsafe { read_i32_raw(event.as_ptr(), 4) };
        let b = unsafe { read_i32_raw(event.as_ptr(), 8) };
        let c = unsafe { read_u32_raw(event.as_ptr(), 12) };
        let scale = state.window.viewport().scale_factor as f32;
        let logical_x = a as f32 / scale;
        let logical_y = b as f32 / scale;

        match kind {
            15 => {
                state
                    .window
                    .decoration_layout
                    .set(crate::decoration::DecorationLayout {
                        height: a as f32 / scale,
                        controls_width: b as f32 / scale,
                        state: crate::decoration::WindowState::from_raw(c).unwrap_or_default(),
                    });
                self.app.handle_event(
                    PlatformEvent::Resized {
                        viewport: state.window.viewport(),
                    },
                    &state.window,
                );
            }
            EVENT_POINTER_ENTER | EVENT_POINTER_MOTION => {
                self.app.handle_event(
                    PlatformEvent::PointerMoved {
                        x: logical_x,
                        y: logical_y,
                    },
                    &state.window,
                );
            }
            EVENT_POINTER_LEAVE => {
                self.app
                    .handle_event(PlatformEvent::PointerLeft, &state.window);
            }
            EVENT_POINTER_BUTTON => {
                let button_id = (c & 0xffff) as u16;
                let flags = c >> 16;
                if button_id == 1 && flags & u32::from(INPUT_FLAG_RELEASE) != 0 {
                    state.window.press_serial.set(0);
                }
                // Motion notifications are best-effort, while button messages
                // carry the authoritative local pointer position.
                self.app.handle_event(
                    PlatformEvent::PointerMoved {
                        x: logical_x,
                        y: logical_y,
                    },
                    &state.window,
                );
                let button = match button_id {
                    1 => PointerButton::Primary,
                    2 => PointerButton::Secondary,
                    3 => PointerButton::Middle,
                    other => PointerButton::Other(other),
                };
                let button_state = if flags & u32::from(INPUT_FLAG_PRESS) != 0 {
                    if !state.pressed_buttons.contains(&button_id) {
                        state.pressed_buttons.push(button_id);
                    }
                    ButtonState::Pressed
                } else if flags & u32::from(INPUT_FLAG_RELEASE) != 0 {
                    if let Some(pos) = state
                        .pressed_buttons
                        .iter()
                        .position(|pressed| *pressed == button_id)
                    {
                        state.pressed_buttons.swap_remove(pos);
                    }
                    ButtonState::Released
                } else {
                    Self::toggle_button_state(state, button_id)
                };
                state.window.input_serial.set(
                    if button == PointerButton::Primary && button_state == ButtonState::Pressed {
                        u64::from_le_bytes(event[24..32].try_into().unwrap())
                    } else {
                        0
                    },
                );
                if button == PointerButton::Primary {
                    state
                        .window
                        .press_serial
                        .set(state.window.input_serial.get());
                }
                self.app.handle_event(
                    PlatformEvent::PointerButton {
                        button,
                        state: button_state,
                    },
                    &state.window,
                );
                state.window.input_serial.set(0);
            }
            EVENT_POINTER_SCROLL => {
                self.app.handle_event(
                    PlatformEvent::Scroll {
                        delta_x: a as f32,
                        delta_y: b as f32,
                    },
                    &state.window,
                );
            }
            EVENT_KEY => {
                let flags = (c & 0xffff) as u16;
                let modifiers = key_modifiers_from_wire(c >> 16);
                self.app
                    .handle_event(PlatformEvent::ModifiersChanged { modifiers }, &state.window);
                if flags & INPUT_FLAG_PRESS != 0 {
                    if let Some(key) = state.pressed_keys.transition(
                        a as u16,
                        key_from_wire(a as u16, b as u32),
                        true,
                    ) {
                        self.app.handle_event(
                            PlatformEvent::KeyPressed { key, modifiers },
                            &state.window,
                        );
                    }
                    if let Some(event) = self.key_event(a as u16, b as u32, modifiers) {
                        self.app.handle_event(event, &state.window);
                    }
                } else if flags & INPUT_FLAG_RELEASE != 0
                    && let Some(key) = state.pressed_keys.transition(
                        a as u16,
                        key_from_wire(a as u16, b as u32),
                        false,
                    )
                {
                    self.app
                        .handle_event(PlatformEvent::KeyReleased { key, modifiers }, &state.window);
                }
            }
            mochios_viewkit_gpu_protocol::window_management::EVENT_SOFTWARE_KEY => {
                if let Some(key) =
                    mochios_viewkit_gpu_protocol::window_management::software_key(a as u32)
                {
                    let event = crate::software_keyboard::software_key_event(key);
                    self.app.handle_event(event, &state.window);
                    if key == '\n' {
                        // A software keyboard tap sends no physical release.
                        self.app.handle_event(
                            PlatformEvent::KeyReleased {
                                key: Key::Enter,
                                modifiers: Default::default(),
                            },
                            &state.window,
                        );
                    }
                }
            }
            mochios_viewkit_gpu_protocol::window_management::EVENT_TEXT_INPUT_CHANGED => {
                state.window.request_redraw();
            }
            EVENT_CLOSE_REQUESTED => {
                state.close_accepted = self.app.should_close_window(&state.window);
            }
            EVENT_FOCUS_GAINED => {
                self.app
                    .handle_event(PlatformEvent::Focused(true), &state.window);
            }
            EVENT_FOCUS_LOST => {
                state.window.press_serial.set(0);
                state.pressed_keys.clear();
                self.app
                    .handle_event(PlatformEvent::Focused(false), &state.window);
            }
            EVENT_FRAME_DONE => {}
            EVENT_CONFIGURE => {
                let width = u32::try_from(a).map_err(|_| MochiOsBackendError::InvalidWindowSize)?;
                let height =
                    u32::try_from(b).map_err(|_| MochiOsBackendError::InvalidWindowSize)?;
                checked_surface_size(Size::new(width as f32, height as f32))?;
                state.pending_resize = Some(PendingResize {
                    width,
                    height,
                    received_at: self.renderer_diagnostics.then(perf_tick),
                });
            }
            EVENT_CONTEXT_MENU_RESULT => {
                let status = unsafe { read_u32_raw(event.as_ptr(), 4) };
                let request_id = unsafe { read_u64_raw(event.as_ptr(), 8) };
                let command_id = unsafe { read_u32_raw(event.as_ptr(), 16) };
                self.app.handle_event(
                    PlatformEvent::ContextMenuResult {
                        request_id,
                        command_id: (status == 0).then_some(command_id),
                    },
                    &state.window,
                );
            }
            EVENT_APPEARANCE_CHANGED => {
                if self.app.reload_appearance() {
                    let previous_scale = state.window.viewport().scale_factor as f32;
                    let viewport = scaled_viewport(
                        state.window.width(),
                        state.window.height(),
                        self.app.interface_scale_factor(),
                    );
                    let physical_x = state.pointer_x * previous_scale;
                    let physical_y = state.pointer_y * previous_scale;
                    state.pointer_x = physical_x / viewport.scale_factor as f32;
                    state.pointer_y = physical_y / viewport.scale_factor as f32;
                    state.window.set_viewport(viewport);
                    self.app.handle_event(
                        PlatformEvent::ScaleFactorChanged { viewport },
                        &state.window,
                    );
                    state.window.request_redraw();
                }
            }
            _ => {}
        }

        Ok(())
    }

    fn key_event(
        &self,
        keycode: u16,
        codepoint: u32,
        modifiers: KeyModifiers,
    ) -> Option<PlatformEvent> {
        // Focus traversal and paging already use the physical key. A
        // synthetic selection event would also change text or commit the IME.
        if matches!(keycode, KEY_TAB | KEY_PAGE_UP | KEY_PAGE_DOWN) {
            return None;
        }
        if modifiers.shortcut() {
            return (keycode == KEY_A).then_some(PlatformEvent::SelectAll);
        }
        if let Some(text) = char::from_u32(codepoint)
            && !text.is_control()
        {
            return Some(PlatformEvent::TextInput {
                text: text.to_string(),
            });
        }
        Some(match keycode {
            KEY_BACKSPACE => PlatformEvent::Backspace,
            KEY_ENTER => PlatformEvent::TextInput {
                text: String::from("\n"),
            },
            KEY_SPACE => PlatformEvent::TextInput {
                text: String::from(" "),
            },
            KEY_DELETE => PlatformEvent::Delete,
            KEY_LEFT => {
                if modifiers.shift() {
                    PlatformEvent::SelectLeft
                } else {
                    PlatformEvent::ArrowLeft
                }
            }
            KEY_RIGHT => {
                if modifiers.shift() {
                    PlatformEvent::SelectRight
                } else {
                    PlatformEvent::ArrowRight
                }
            }
            KEY_HOME => {
                if modifiers.shift() {
                    PlatformEvent::SelectHome
                } else {
                    PlatformEvent::Home
                }
            }
            KEY_END => {
                if modifiers.shift() {
                    PlatformEvent::SelectEnd
                } else {
                    PlatformEvent::End
                }
            }
            _ => return None,
        })
    }

    fn toggle_button_state(state: &mut MochiWindowState, button_id: u16) -> ButtonState {
        if let Some(pos) = state
            .pressed_buttons
            .iter()
            .position(|pressed| *pressed == button_id)
        {
            state.pressed_buttons.swap_remove(pos);
            ButtonState::Released
        } else {
            state.pressed_buttons.push(button_id);
            ButtonState::Pressed
        }
    }
}

fn register_with_workspace(endpoint: u64) {
    // Workspace may wait for services that start after the desktop is visible.
    // Document and reopen delivery still use the application's event endpoint.
    let worker = std::thread::Builder::new()
        .name("viewkit-workspace".into())
        .spawn(move || {
            if let Err(error) = mochi_user_platform::workspace::register_application(endpoint) {
                let _ = mochi_user_platform::logger::write_status_fmt(format_args!(
                    "ViewKit: Workspace application registration failed: {error:?}\n"
                ));
            }
        });
    if let Err(error) = worker {
        let _ = mochi_user_platform::logger::write_status_fmt(format_args!(
            "ViewKit: could not start Workspace application registration: {error}\n"
        ));
    }
}

fn is_application_reopen_message(len: usize, event: &[u8; EVENT_BUFFER_SIZE]) -> bool {
    len == 16 && event.get(..16) == Some(b"MAPPREOPEN\0\0\0\0\0\0")
}

fn scaled_viewport(width: u32, height: u32, scale_factor: f64) -> Viewport {
    let scale_factor = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor.clamp(0.75, 2.0)
    } else {
        1.0
    };
    Viewport::new(
        Size::new(
            width as f32 / scale_factor as f32,
            height as f32 / scale_factor as f32,
        ),
        width,
        height,
        scale_factor,
    )
}

pub fn notify_appearance_changed() -> Result<(), MochiOsBackendError> {
    let compositor = find_compositor()?;
    let request = OP_APPEARANCE_CHANGED.to_le_bytes();
    let mut reply = [0u8; 16];
    let len = ipc_call_raw(
        compositor,
        request.as_ptr(),
        request.len(),
        reply.as_mut_ptr(),
        reply.len(),
    )?;
    status_from_raw(reply.as_ptr(), len)
}

fn key_modifiers_from_wire(modifiers: u32) -> KeyModifiers {
    let mut bits = 0;
    if modifiers & INPUT_MOD_SHIFT != 0 {
        bits |= KeyModifiers::SHIFT;
    }
    if modifiers & INPUT_MOD_CONTROL != 0 {
        bits |= KeyModifiers::CONTROL;
    }
    if modifiers & INPUT_MOD_ALT != 0 {
        bits |= KeyModifiers::ALT;
    }
    KeyModifiers::from_bits(bits)
}

fn key_from_wire(keycode: u16, codepoint: u32) -> Option<Key> {
    if keycode == KEY_SPACE {
        return Some(Key::Space);
    }
    if let Some(character) = char::from_u32(codepoint)
        && !character.is_control()
    {
        return Some(Key::Character(character));
    }

    Some(match keycode {
        KEY_LEFT_ALT | KEY_RIGHT_ALT => Key::Alt,
        KEY_CAPS_LOCK => Key::CapsLock,
        KEY_ESCAPE => Key::Escape,
        KEY_BACKSPACE => Key::Backspace,
        KEY_TAB => Key::Tab,
        KEY_ENTER => Key::Enter,
        KEY_SPACE => Key::Space,
        KEY_DELETE => Key::Delete,
        KEY_HOME => Key::Home,
        KEY_END => Key::End,
        KEY_LEFT => Key::ArrowLeft,
        KEY_RIGHT => Key::ArrowRight,
        KEY_UP => Key::ArrowUp,
        KEY_DOWN => Key::ArrowDown,
        KEY_PAGE_UP => Key::PageUp,
        KEY_PAGE_DOWN => Key::PageDown,
        mochi_user_platform::input::KEY_F1..=mochi_user_platform::input::KEY_F12 => {
            Key::Function((keycode - mochi_user_platform::input::KEY_F1 + 1) as u8)
        }
        mochi_user_platform::input::KEY_INSERT => Key::Insert,
        _ => return None,
    })
}
