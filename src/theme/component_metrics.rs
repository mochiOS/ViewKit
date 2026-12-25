//! Shared logical dimensions for composed controls. Keep paint and hit testing on the same scale.

pub mod gallery {
    pub const TILE_WIDTH: f32 = 336.0;
    pub const TILE_HEIGHT: f32 = 62.0;
    pub const PREVIEW_HEIGHT: f32 = 10.0;
    pub const PREVIEW_WIDTH: f32 = 16.0;
}

pub mod calendar {
    pub const AGENDA_RATIO: f32 = 0.3;
    pub const MONTH_RATIO: f32 = 0.60;

    pub const SPLIT_WIDTH: f32 = 760.0;
    pub const AGENDA_MIN: f32 = 280.0;
    pub const AGENDA_MAX: f32 = 360.0;
    pub const EDITOR_WIDTH: f32 = 520.0;
    pub const EDITOR_HEIGHT: f32 = 596.0;
}

pub mod storage {
    pub const DETAIL_MIN: f32 = 420.0;
    pub const BAR_ROW: f32 = 48.0;
    pub const BAR_HEIGHT: f32 = 24.0;
}

pub mod editor {
    pub const PANEL_MIN_HEIGHT: f32 = 240.0;
    pub const PANEL_INSET: f32 = 16.0;
    pub const PANEL_VERTICAL_INSET: f32 = 24.0;

    pub const MIN_FONT: f32 = 10.0;
    pub const MAX_FONT: f32 = 32.0;
    pub const BODY_FONT: f32 = 15.0;
    pub const FIXED_FONT: f32 = 13.0;
    pub const PANEL_MAX_HEIGHT: f32 = 520.0;
    pub const PANEL_WIDTH: f32 = 560.0;
    pub const PANEL_CHROME: f32 = 180.0;
}

pub mod dialog {
    pub const INSET_LIMIT: f32 = 0.1;

    pub const MIN_HEIGHT: f32 = 220.0;
}

pub mod preview {
    pub const MAX_WIDTH: f32 = 760.0;
    pub const MAX_HEIGHT: f32 = 560.0;
    pub const ACTION_SPACE: f32 = 80.0;
    pub const ACTION_WIDTH: f32 = 72.0;
    pub const MESSAGE_HEIGHT: f32 = 48.0;
}

pub mod type_sample {
    pub const MIN_SIZE: f32 = 12.0;

    pub const DETAIL_MIN: f32 = 420.0;
    pub const INITIAL_SIZE: f32 = 36.0;
    pub const DIALOG_WIDTH: f32 = 440.0;
    pub const DIALOG_HEIGHT: f32 = 240.0;
    pub const SPLIT_WIDTH: f32 = 720.0;
    pub const HEADING_HEIGHT: f32 = 100.0;
    pub const MAX_SIZE: f32 = 96.0;
    pub const SAMPLE_HEIGHT: f32 = 180.0;
}

pub mod wizard {
    pub const SIDEBAR: f32 = 200.0;
    pub const WIDE: f32 = 900.0;
    pub const COMPACT: f32 = 620.0;
    pub const PROMPT_WIDTH: f32 = 460.0;
    pub const PROMPT_HEIGHT: f32 = 260.0;
}

pub mod navigation {
    pub const LABEL_COLUMNS: f32 = 10.0;
    pub const VISIBLE_LINES: f32 = 9.0;
}

pub mod table {
    pub const PREFERRED_WIDTH: f32 = 1080.0;
    pub const PREFERRED_HEIGHT: f32 = 606.0;
}

pub mod web_toolbar {
    pub const MIN_HEIGHT: f32 = 40.0;
    pub const DETAIL_MIN: f32 = 160.0;
}

pub mod browser {
    pub const GRID_VERTICAL_PADDING: f32 =
        super::super::SpacingTokens::DEFAULT.medium + super::super::SpacingTokens::DEFAULT.small;
    pub const SIDEBAR_FRACTION: f32 = 0.32;
    pub const NAME_EM: f32 = 8.0;
    pub const SIZE_EM: f32 = 3.0;
    pub const KIND_EM: f32 = 4.0;
    pub const DATE_EM: f32 = 6.0;
    pub const METADATA_EM: f32 = SIZE_EM + KIND_EM;

    pub const ACTION_TOP: f32 = 42.0;
    pub const ACTION_PITCH: f32 = 32.0;

    pub const COMPACT_WIDTH: f32 = 400.0;
    pub const COMPACT_HEIGHT: f32 = 148.0;
    pub const REGULAR_HEIGHT: f32 = 116.0;
    pub const ACTION_WIDTH: f32 = 104.0;
    pub const ACTION_HEIGHT: f32 = 28.0;
    pub const PROMPT_HEADING: f32 = 22.0;
    pub const CAPTION_HEIGHT: f32 = 18.0;
    pub const SIDEBAR_MIN: f32 = 160.0;
    pub const SIDEBAR_MAX: f32 = 360.0;
    pub const STATUS_PADDING: f32 = 6.0;
    pub const SIDEBAR_RESERVED: f32 = 30.0;
    pub const FAVORITE_HEIGHT: f32 = 29.0;
    pub const ICON: f32 = 20.0;
    pub const TREE_MIN_CONTENT: f32 = 90.0;
}

pub mod reading_panes {
    pub const DETAIL_MIN: f32 = 400.0;
    pub const FOLDER_TITLE_RESERVED: f32 = 60.0;
    pub const LABEL_EM: f32 = 5.0;

    pub const COMPACT_HEADER: f32 = 78.0;
    pub const HEADER: f32 = 62.0;
    pub const SPLIT_WIDTH: f32 = 740.0;
    pub const WIDE_WIDTH: f32 = 1000.0;
    pub const SIDEBAR_MIN: f32 = 160.0;
    pub const SIDEBAR_MAX: f32 = 240.0;
    pub const CONTENT_MIN: f32 = 680.0;
    pub const LIST_MIN: f32 = 260.0;
    pub const LIST_MAX: f32 = 400.0;
    pub const ACTION_INSET: f32 = 116.0;
    pub const ACTION_BOTTOM: f32 = 66.0;
    pub const ACTION_WIDTH: f32 = 100.0;
    pub const SIDEBAR_INITIAL: f32 = 188.0;
    pub const LIST_INITIAL: f32 = 300.0;
}

pub mod account_form {
    pub const PROVIDER_TOP: f32 = 152.0;
    pub const CLOSE_WIDTH: f32 = 64.0;
    pub const BACK_WIDTH: f32 = 72.0;
    pub const MANUAL_WIDTH: f32 = 180.0;
    pub const HEADER_TOP: f32 = 20.0;
    pub const ADD_TOP: f32 = 140.0;
    pub const FEEDBACK_HEIGHT: f32 = 88.0;
    pub const FEEDBACK_BOTTOM: f32 = 100.0;
    pub const CONFIRM_WIDTH: f32 = 96.0;
    pub const LIST_HEIGHT: f32 = 560.0;
    use super::super::SpacingTokens;
    pub const PANEL_PADDING: f32 = SpacingTokens::DEFAULT.extra_large;
    pub const PANEL_GUTTERS: f32 = PANEL_PADDING * 2.0;
    pub const FIELD_HEIGHT: f32 = SpacingTokens::DEFAULT.double_extra_large;
    const PORT_OFFSET: f32 = 66.0;
    const HINT_OFFSET: f32 = 10.0;

    pub const SIMPLE_SUBMIT: f32 = 392.0;
    pub const EXPANDED_SUBMIT: f32 = 862.0;
    pub const MANUAL_SUBMIT: f32 = 762.0;
    pub const FOOTER: f32 = 180.0;
    pub const IDENTITY_TOP: f32 = 144.0;
    pub const ADDRESS_TOP: f32 = 220.0;
    pub const INCOMING_TOP: f32 = INCOMING_TITLE + PANEL_PADDING;
    pub const INCOMING_PORT_TOP: f32 = INCOMING_TOP + PORT_OFFSET;
    pub const PORT_WIDTH: f32 = 96.0;
    pub const OUTGOING_TOP: f32 = OUTGOING_TITLE + PANEL_PADDING;
    pub const OUTGOING_PORT_TOP: f32 = OUTGOING_TOP + PORT_OFFSET;
    pub const SECRET_TOP: f32 = 764.0;
    pub const LABEL_OFFSET: f32 = 22.0;
    pub const LABEL_HEIGHT: f32 = 20.0;
    pub const HINT_TOP: f32 = 296.0;
    pub const HINT_HEIGHT: f32 = 44.0;
    pub const INCOMING_TITLE: f32 = 388.0;
    pub const ACTION_INSET: f32 = ACTION_WIDTH + PANEL_PADDING;
    pub const ACTION_WIDTH: f32 = 76.0;
    pub const OPTIONS_LEFT: f32 = 140.0;
    pub const INCOMING_HINT: f32 = INCOMING_PORT_TOP + HINT_OFFSET;
    pub const OPTIONS_INSET: f32 = OPTIONS_LEFT + PANEL_PADDING;
    pub const SEPARATOR_Y: f32 = 544.0;
    pub const OUTGOING_TITLE: f32 = 558.0;
    pub const OUTGOING_HINT: f32 = OUTGOING_PORT_TOP + HINT_OFFSET;
    pub const PANEL_EXTENT: f32 = 560.0;
    pub const LIST_BASE: f32 = 320.0;
    pub const ACTION_INSET_END: f32 = CLOSE_WIDTH + PANEL_PADDING;
    pub const HEADER_HEIGHT: f32 = 28.0;
    pub const PROVIDER_PITCH: f32 = 72.0;
    pub const FIRST_ROW_Y: f32 = 148.0;
    pub const ADD_WIDTH: f32 = 144.0;
    pub const ACTION_HEIGHT: f32 = 30.0;
    pub const ACTION_WIDTH_LARGE: f32 = 152.0;
    pub const MANUAL_ACTION_Y: f32 = 348.0;
    pub const INCOMING_OPTIONS: f32 = INCOMING_PORT_TOP + FIELD_HEIGHT;
    pub const OUTGOING_OPTIONS: f32 = OUTGOING_PORT_TOP + FIELD_HEIGHT;
    pub const SECURITY_WIDTH: f32 = 124.0;
    pub const LOGIN_ACTION_Y: f32 = 346.0;
    pub const CONFIRM_Y: f32 = 270.0;
    pub const CONFIRM_INSET: f32 = ACTION_WIDTH_LARGE + PANEL_PADDING;
    pub const TITLE_TOP: f32 = 68.0;
    pub const SUBTITLE_TOP: f32 = 100.0;
    pub const SUBTITLE_HEIGHT: f32 = 36.0;
    pub const WARNING_TOP: f32 = 382.0;
    pub const WARNING_HEIGHT: f32 = 52.0;
    pub const STATUS_GAP: f32 = 46.0;
    pub const FIRST_LABEL: f32 = 146.0;
    pub const FIELD_PITCH: f32 = 62.0;
    pub const FIRST_FIELD: f32 = FIRST_LABEL + LABEL_OFFSET;
    pub const CONFIRM_TITLE: f32 = 158.0;
    pub const CONFIRM_BODY: f32 = 198.0;
    pub const BODY_HEIGHT: f32 = 60.0;
    pub const FEEDBACK_GAP: f32 = 84.0;
    pub const WIDE_THRESHOLD: f32 = 440.0;
    pub const HEADING_MAX: f32 = 280.0;
    pub const WIDE_FORM: f32 = 760.0;
    pub const FORM_MAX: f32 = 704.0;
}

pub mod launcher {
    pub const REDRAW_MARGIN: f32 = 40.0;

    pub const MIN_COLUMN: f32 = 100.0;
    pub const PANEL_RADIUS: f32 = 22.0;
    pub const LABEL_INSET: f32 = 6.0;
    pub const PINNED_RADIUS: f32 = 14.0;
    pub const ICON_TOP: f32 = 10.0;
    pub const LABEL_TOP: f32 = 54.0;
    pub const LABEL_HEIGHT: f32 = 30.0;
    pub const LABEL_RESERVED: f32 = 44.0;
    pub const SCROLLBAR: f32 = 3.0;
    pub const LABEL_LEFT: f32 = 40.0;
}

pub mod switcher {
    pub const ICON_TOP: f32 = 7.0;
    pub const LABEL_TOP: f32 = 68.0;
    pub const LABEL_HEIGHT: f32 = 20.0;
}

pub mod tiles {
    pub const COLUMNS: f32 = 4.0;
    pub const ICON_FRACTION: f32 = 0.67;
    pub const ROW_PITCH: f32 = ROW_HEIGHT + super::super::SpacingTokens::DEFAULT.small;
    pub const DETAIL_HEIGHT: f32 = DETAIL_PITCH - super::super::SpacingTokens::DEFAULT.small;
    pub const SLIDE: f32 = 6.0;
    pub const MARKER_WIDTH: f32 = 2.0 * MARKER_HALF_WIDTH;
    pub const LABEL_GAP: f32 = 6.0;
    pub const LEVEL_HEIGHT: f32 = 54.0;

    pub const TRAY_TITLE_WIDTH: f32 = 136.0;
    pub const HEADER_HEIGHT: f32 = 34.0;
    pub const LABEL_INSET: f32 = 6.0;
    pub const TITLE_RESERVED: f32 = 86.0;
    pub const REMOVE_INSET: f32 = 5.0;
    pub const EDIT_ICON: f32 = 22.0;
    pub const GRIP_WIDTH: f32 = 18.0;
    pub const HANDLE_TARGET: f32 = 24.0;
    pub const PANEL_MIN: f32 = 330.0;
    pub const EDIT_WIDTH: f32 = 76.0;
    pub const ROW_GAP: f32 = 10.0;
    pub const BACK_HEIGHT: f32 = 30.0;
    pub const TITLE_HEIGHT: f32 = 28.0;
    pub const SUMMARY_MIN_TOP: f32 = 50.0;
    pub const TOGGLE_INSET: f32 = 78.0;
    pub const TOGGLE_TOP: f32 = 9.0;
    pub const TOGGLE_WIDTH: f32 = 58.0;
    pub const ICON_ZONE: f32 = 40.0;
    pub const LEVEL_INSET: f32 = (super::super::desktop_metrics::CONTROL_SIZE - LEVEL_ICON) * 0.5;
    pub const LEVEL_BOTTOM: f32 = 36.0;
    pub const LEVEL_ICON: f32 = 26.0;
    pub const TITLE_INSET: f32 = 44.0;
    pub const HEADING_RESERVED: f32 = 2.0 * TITLE_INSET;
    pub const STATUS_INSET: f32 = 60.0;
    pub const SUMMARY_MIN_HEIGHT: f32 = 62.0;
    pub const ROW_HEIGHT: f32 = 42.0;
    pub const DETAIL_TOP: f32 = 66.0;
    pub const CONTENT_TOP: f32 = 54.0;
    pub const DETAIL_FOOTER: f32 = 126.0;
    pub const SUMMARY_HEIGHT: f32 = 82.0;
    pub const SUMMARY_TITLE_TOP: f32 = 68.0;
    pub const SUMMARY_TEXT_TOP: f32 = 94.0;
    pub const SUMMARY_TEXT_HEIGHT: f32 = 20.0;
    pub const DETAIL_PITCH: f32 = 52.0;
    pub const WIDE_WIDTH: f32 = 100.0;
    pub const LINE_HEIGHT: f32 = 22.0;
    pub const HALF_LINE: f32 = LINE_HEIGHT / 2.0;
    pub const LABEL_RESERVED: f32 = ICON_ZONE + LABEL_GAP;
    pub const MARKER_HALF_WIDTH: f32 = 6.0;
    pub const MARKER_HEIGHT: f32 = 3.0;
    pub const TILE_TEXT_TOP: f32 = 18.0;
    pub const SCROLL_THRESHOLD: f32 = 7.0;
}

pub mod tile_editor {
    pub const ACTION_GAP: f32 = 6.0;
    pub const DESCRIPTION_TOP: f32 = 54.0;
    pub const DESCRIPTION_HEIGHT: f32 = 28.0;
    pub const WIDTH: f32 = 540.0;
    pub const HEIGHT: f32 = 550.0;
    pub const SUBTITLE_TOP: f32 = 42.0;
    pub const SUBTITLE_HEIGHT: f32 = 20.0;
    pub const ICON_TOP: f32 = 9.0;
    pub const RESERVED_WIDTH: f32 = 170.0;
    pub const TITLE_HEIGHT: f32 = 22.0;
    pub const CAPTION_TOP: f32 = 30.0;
    pub const CAPTION_HEIGHT: f32 = 18.0;
}

pub mod dock {
    pub const REVEAL_HEIGHT: f32 = 190.0;
    pub const HALO: f32 = 3.0;
}

pub mod damage {
    pub const PANEL_MARGIN: f32 = 32.0;
    pub const DIALOG_MARGIN: f32 = 24.0;
}

pub mod inbox {
    pub const BANNER_BODY_HEIGHT: f32 = 30.0;

    pub const PANEL_MAX_HEIGHT: f32 = 620.0;
    pub const CLEAR_INSET: f32 = CLEAR_WIDTH + 2.0 * HEADER_INSET;
    pub const HEADER_INSET: f32 = 10.0;
    pub const CLEAR_WIDTH: f32 = 72.0;
    pub const CLEAR_HEIGHT: f32 = 28.0;
    pub const ARTWORK: f32 = 38.0;
    pub const CONTENT_LEFT: f32 = 60.0;
    pub const TITLE_TOP: f32 = 29.0;
    pub const BODY_TOP: f32 = 52.0;
    pub const TIMESTAMP_INSET: f32 = 42.0;
    pub const TIMESTAMP_WIDTH: f32 = 56.0;
    pub const UNREAD_TOP: f32 = 17.0;
    pub const SOURCE_HEIGHT: f32 = 19.0;
    pub const BANNER_TITLE_TOP: f32 = 30.0;
    pub const BANNER_TITLE_HEIGHT: f32 = 22.0;
    pub const BANNER_BODY_TOP: f32 = 54.0;
}

pub mod gestures {
    pub const HOLD_RADIUS: f32 = 6.0;
    pub const HOME_VELOCITY_LIMIT: f32 = 120.0;
}

pub mod tablet {
    pub const HANDLE_MIN_WIDTH: f32 = 112.0;
    pub const HANDLE_FRACTION: f32 = 0.22;
    pub const CARD_ACTION_SIZE: f32 = 28.0;
    pub const CARD_TITLE_RESERVED: f32 = 100.0;
    pub const BADGE_INSET: f32 = 5.0;
    pub const FOLDER_RADIUS_RATIO: f32 = 0.28;
    pub const FOLDER_ICON_RATIO: f32 = 0.34;
    pub const FOLDER_INSET_RATIO: f32 = 0.11;
    pub const FOLDER_PITCH_RATIO: f32 = 1.0 - FOLDER_INSET_RATIO * 2.0 - FOLDER_ICON_RATIO;
    pub const CELL_ICON_LIMIT: f32 = 0.6;
    pub const ICON_RATIO: f32 = 0.38;
    pub const ICON_WIDTH_LIMIT: f32 = 0.72;
    pub const ICON_HEIGHT_LIMIT: f32 = 0.65;
    pub const CARD_HEIGHT_LIMIT: f32 = 0.72;
    pub const CARD_WIDTH_RATIO: f32 = 0.56;
    pub const CORNER_ZONE: f32 = 0.7;
    pub const CARD_RADIUS: f32 = 12.0;

    pub const TARGET: f32 = super::super::ControlMetrics::DEFAULT.touch_height;
    pub const CAPTION_RESERVED: f32 = 26.0;
    pub const CARD_MIN_WIDTH: f32 = 220.0;
    pub const PANEL_MIN_HEIGHT: f32 = 120.0;
    pub const CAPTION_HEIGHT: f32 = 28.0;
    pub const PANEL_WIDTH: f32 = 560.0;
    pub const PANEL_HEIGHT: f32 = 440.0;
    pub const HEADER_HEIGHT: f32 = 52.0;
    pub const COLUMN_WIDTH: f32 = 100.0;
    pub const CELL_HEIGHT: f32 = 112.0;
    pub const DOT_SIZE: f32 = 7.0;
    pub const EDGE_GAP: f32 = 18.0;
    pub const HANDLE_HEIGHT: f32 = 5.0;
    pub const ICON_PITCH: f32 = 36.0;
    pub const PREVIEW_RESERVED: f32 = 56.0;
    pub const CLOCK_WIDTH: f32 = 320.0;
    pub const STATUS_TOP: f32 = 10.0;
    pub const HANDLE_MAX_WIDTH: f32 = 280.0;
    pub const HINT_BOTTOM: f32 = 60.0;
}

pub mod status {
    pub const TRIGGER_INSET: f32 =
        (super::super::desktop_metrics::SYSTEM_HEIGHT - LOGO_TARGET) * 0.5;

    pub const LARGE_ICON: f32 = 28.0;
    pub const ICON: f32 = 20.0;
    pub const LOGO_SLOP: f32 = 10.0;
    pub const LOGO_TARGET: f32 = 44.0;
    pub const BATTERY_WIDTH: f32 = 32.0;
    pub const ITEM_WIDTH: f32 = 24.0;
    pub const TITLE_LEFT: f32 = 64.0;
    pub const TITLE_RESERVE: f32 = 70.0;
}

pub mod window {
    pub const SIDE_INSET: f32 = 20.0;
    pub const CONTROL_SIZE: f32 = 24.0;
}

pub mod placement {
    pub const PRIMARY_LEFT: f32 = 370.0;
    pub const PRIMARY_TOP: f32 = 110.0;
    pub const PRIMARY_WIDTH: f32 = 540.0;
    pub const PRIMARY_HEIGHT: f32 = 590.0;
    pub const SECONDARY_LEFT: f32 = 430.0;
    pub const SECONDARY_TOP: f32 = 240.0;
    pub const SECONDARY_WIDTH: f32 = 420.0;
    pub const SECONDARY_HEIGHT: f32 = 250.0;
    pub const AUX_TOP: f32 = 190.0;
    pub const CASCADE: f32 = 28.0;
    pub const REMOTE_LEFT: f32 = 360.0;
    pub const REMOTE_TOP: f32 = 160.0;
    pub const LOCAL_LEFT: f32 = 320.0;
    pub const LOCAL_TOP: f32 = 150.0;
}

pub mod opacity {
    pub const MODAL_SCRIM: u8 = 40;
    pub const DIM_TEXT: u8 = 150;
    pub const DOCK_BACKGROUND: u8 = 191;
    pub const DOCK_INDICATOR: u8 = 230;
    pub const DOCK_SEPARATOR: u8 = 48;
    pub const DOCK_BORDER: u8 = 40;
    pub const MUTED_ITEM: u8 = 90;
    pub const MUTED_LABEL: u8 = 100;
    pub const NOTIFICATION_LABEL: u8 = 210;
    pub const FOLDER: u8 = 74;
    pub const PLACEHOLDER: u8 = 40;
    pub const STATUS_TEXT: u8 = 220;
    pub const EDGE_IDLE: f32 = 100.0;
    pub const BACKDROP: f32 = 90.0;
    pub const NAVIGATION: f32 = 190.0;
}
