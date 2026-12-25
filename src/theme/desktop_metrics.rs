//! Shared logical shell dimensions for window placement, rendering and input.

pub const SYSTEM_HEIGHT: f32 = 54.0;
pub const SYSTEM_FOREGROUND: super::Color = super::Color::WHITE;
pub const SYSTEM_BACKGROUND: super::Color = super::Color::rgba(255, 255, 255, 64);
pub const DOCK_RUNNING_INDICATOR: super::Color = super::Color::rgb(32, 32, 32);
pub const LOGO_INSET: f32 = 15.0;
pub const LOGO_SIZE: f32 = 24.0;
pub const STATUS_RIGHT: f32 = 18.0;
pub const STATUS_WIDTH: f32 = 184.0;
pub const DOCK_HEIGHT: f32 = 56.0;
pub const DOCK_BOTTOM: f32 = 8.0;
pub const DOCK_PADDING: f32 = 12.0;
pub const DOCK_ICON: f32 = 36.0;
pub const DOCK_GAP: f32 = 8.0;
pub const DOCK_SEPARATOR_SPACE: f32 = 12.0;
pub const DOCK_SEPARATOR_HEIGHT: f32 = 24.0;
pub const DOCK_SIDE_MARGIN: f32 = 12.0;

// Window chrome does not follow form density.
pub const OS_MENU_TOP: f32 = 47.0;
pub const OS_MENU_WIDTH: f32 = 150.0;
pub const STATUS_MENU_SPACE: f32 = 32.0;
pub const STATUS_GROUP_WIDTH: f32 = 224.0 + STATUS_MENU_SPACE * 2.0;
pub const STATUS_GROUP_TOP: f32 = 10.0;
pub const CHROME_RIGHT: f32 = 15.0;
pub const CONTROL_TOP: f32 = 54.0;
pub const CONTROL_SIZE: f32 = 60.0;
pub const CONTROL_GAP: f32 = 10.0;
pub const CONTROL_PITCH: f32 = CONTROL_SIZE + CONTROL_GAP;
pub const CONTROL_WIDTH: f32 = CONTROL_SIZE * 3.0 + CONTROL_GAP * 2.0;
pub const CONTROL_SLIDER_HEIGHT: f32 = CONTROL_SIZE * 2.0 + CONTROL_GAP;

// Status bar
pub const PANEL_PADDING: f32 = 8.0;
pub const STATUS_HEIGHT: f32 = 34.0;
pub const STATUS_DATE_MIN_WIDTH: f32 = 104.0;
pub const STATUS_INPUT_MIN_WIDTH: f32 = 16.0;
pub const STATUS_INPUT_HIT_PADDING: f32 = 4.0;
pub const STATUS_FONT_SIZE: f32 = 14.0;
pub const STATUS_LINE_HEIGHT: f32 = 20.0;


pub const WINDOW_EFFECT_EXTENT: f32 = 20.0;
pub const REVEAL_EDGE: f32 = 9.0;
pub const MENU_REDRAW_MARGIN: f32 = 16.0;

pub mod dock {
    pub const DOCK_MAGNIFICATION_RADIUS: f32 = 96.0;
    pub const DOCK_ICON_LIFT: f32 = 15.0;
    pub const DOCK_PRESS_DROP: f32 = 5.0;
    pub const DOCK_INTERACTION_TOP_OVERFLOW: f32 = 26.0;
    pub const DOCK_REDRAW_MARGIN: f32 = 20.0;
    pub const DOCK_MENU_WIDTH: f32 = 180.0;
    pub const DOCK_MENU_HEIGHT: f32 = 80.0;
    pub const DOCK_MENU_GAP: f32 = 10.0;
    pub const DOCK_TOOLTIP_MARGIN: f32 = 10.0;
}

pub mod app_switcher {
    pub const ITEM_WIDTH: f32 = 86.0;
    pub const ITEM_HEIGHT: f32 = 96.0;
    pub const ICON_SIZE: f32 = 56.0;
    pub const PANEL_PADDING: f32 = 16.0;
}

pub mod app_library {
    pub const OPEN_SLIDE: f32 = 32.0;
    pub const PANEL_WIDTH: f32 = 760.0;
    pub const PANEL_HEIGHT: f32 = 540.0;
    pub const PANEL_PADDING: f32 = 16.0;
    pub const APP_LIST_WIDTH: f32 = 240.0;
    pub const APP_ROW_HEIGHT: f32 = 40.0;
    pub const APP_ROW_ICON_SIZE: f32 = 24.0;
    pub const PINNED_ITEM_HEIGHT: f32 = 96.0;
    pub const PINNED_ICON_SIZE: f32 = 40.0;
    pub const HEADER_HEIGHT: f32 = 64.0;
    pub const MENU_WIDTH: f32 = 230.0;
    pub const MENU_HEIGHT: f32 = 144.0;
    pub const SECTION_HEIGHT: f32 = 32.0;
}

pub mod window_layer {
    pub const RESIZE_HANDLE_OUTER_SIZE: f32 = 10.0;
    pub const RESIZE_HANDLE_INNER_SIZE: f32 = 5.0;
    pub const RESIZE_CORNER_LENGTH: f32 = 28.0;
    pub const MINIMUM_WINDOW_WIDTH: f32 = 280.0;
    pub const MINIMUM_WINDOW_HEIGHT: f32 = 180.0;
}

pub mod control_center {
    pub const HEADER: f32 = super::super::ControlMetrics::DEFAULT.touch_height;
    pub const TRAY_ROW_HEIGHT: f32 = super::super::ControlMetrics::DEFAULT.touch_height;
    pub const TRAY_FOCUS_INSET: f32 = 3.0;
    pub const TRAY: f32 = 178.0;
    pub const PANEL_WIDTH: f32 = 300.0;
    pub const PANEL_PADDING: f32 = 16.0;
    pub const TILE_LABEL_WIDTH: f32 = 135.0;
    pub const TILE_LABEL_GAP: f32 = 10.0;
}

pub mod control_center_editor {
    pub const CONTENT_PADDING: f32 = 22.0;
    pub const INTRO_HEIGHT: f32 = 68.0;
    pub const ROW_HEIGHT: f32 = 92.0;
    pub const ROW_GAP: f32 = 8.0;
    pub const CONTROL_SIZE: f32 = 32.0;
}

pub mod notification_center {
    pub const PANEL_WIDTH: f32 = 390.0;
    pub const PANEL_TOP: f32 = 47.0;
    pub const PANEL_MARGIN: f32 = 14.0;
    pub const PANEL_PADDING: f32 = 16.0;
    pub const HEADER_HEIGHT: f32 = 42.0;
    pub const ROW_HEIGHT: f32 = 102.0;
}

pub mod app_icon {
    pub const RADIUS_RATIO: f32 = 0.30;
}

pub mod cursor {
    pub const CURSOR_WIDTH: f32 = 16.0;
    pub const CURSOR_HEIGHT: f32 = 27.0;
    pub const CURSOR_HOTSPOT_X: f32 = 1.0;
    pub const CURSOR_HOTSPOT_Y: f32 = 1.0;
}

pub mod damage {
    pub const SYSTEM_OVERLAY_DAMAGE_HEIGHT: f32 = 400.0;
    pub const DOCK_DAMAGE_HEIGHT: f32 = 150.0;
}

pub mod keyboard_zoom {
    pub const MIN_SCALE: f32 = 0.75;
    pub const MAX_SCALE: f32 = 1.6;
}

pub mod touch {
    pub const SLOP: f32 = 10.0;
    pub const SWITCHER_DISTANCE: f32 = 48.0;
    pub const QUICK_SWITCH_DISTANCE: f32 = 36.0;
    pub const HOME_DISTANCE: f32 = 72.0;
}
