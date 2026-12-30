//! Multi-line editable text surface.

use super::{BorderStyle, Rectangle, RectangleColor, Text};
use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::command::{CommandStatus, standard as commands};
use crate::draw_command::DrawCommand;
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Point, Rect, Size};
use crate::platform::clipboard::{
    set_text as set_system_clipboard_text, text as system_clipboard_text,
};
use crate::platform::{CursorIcon, Key, PointerButton};
use crate::state::Binding;
use crate::theme::{CornerRadius, ScrollBarTokens, ShadowStyle};
use crate::typography::TextRole;
use crate::view::{Constraints, MeasureContext, PaintContext, View};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::input_method::{
    CandidatePanelLayout, InputMethodState, paint_candidates, paint_input_mode_indicator,
};

const CARET_BLINK_INTERVAL: Duration = Duration::from_millis(500);
const HISTORY_GROUP_INTERVAL: Duration = Duration::from_millis(750);
const MAX_HISTORY: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditKind {
    Composition,
    Insert,
    Delete,
    Discrete,
}

#[derive(Clone, Debug, PartialEq)]
struct EditorSnapshot {
    value: String,
    cursor: usize,
    selection_anchor: Option<usize>,
}

#[derive(Debug)]
struct TextEditorInteractionInner {
    value: String,
    revision: u64,
    line_count: usize,
    character_count: usize,
    cursor: usize,
    selection_anchor: Option<usize>,
    selecting: bool,
    focused: bool,
    hovered: bool,
    enabled: bool,
    initialized: bool,
    scroll_x: f32,
    scroll_y: f32,
    reveal_caret: bool,
    tail_attached: bool,
    vertical_scroll_drag: Option<f32>,
    horizontal_scroll_drag: Option<f32>,
    cached_layout_revision: Option<u64>,
    cached_layout_monospaced: bool,
    cached_layout_line_height: f32,
    cached_layout_wrap_width: Option<f32>,
    cached_line_ranges: Vec<Range<usize>>,
    cached_line_widths: Vec<f32>,
    cached_max_width: f32,
    caret_blink_origin: Option<Instant>,
    undo: Vec<EditorSnapshot>,
    redo: Vec<EditorSnapshot>,
    last_edit_kind: Option<EditKind>,
    last_edit_at: Option<Instant>,
    input_method: InputMethodState,
    candidate_panel: Option<CandidatePanelLayout>,
    painted_caret: Option<(u64, usize, Point, Rect)>,
    hovered_candidate: Option<usize>,
}

impl Default for TextEditorInteractionInner {
    fn default() -> Self {
        Self {
            value: String::new(),
            revision: 0,
            line_count: 1,
            character_count: 0,
            cursor: 0,
            selection_anchor: None,
            selecting: false,
            focused: false,
            hovered: false,
            enabled: true,
            initialized: false,
            scroll_x: 0.0,
            scroll_y: 0.0,
            reveal_caret: true,
            tail_attached: true,
            vertical_scroll_drag: None,
            horizontal_scroll_drag: None,
            cached_layout_revision: None,
            cached_layout_monospaced: false,
            cached_layout_line_height: 0.0,
            cached_layout_wrap_width: None,
            cached_line_ranges: Vec::new(),
            cached_line_widths: Vec::new(),
            cached_max_width: 0.,
            caret_blink_origin: None,
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit_kind: None,
            last_edit_at: None,
            input_method: InputMethodState::default(),
            candidate_panel: None,
            painted_caret: None,
            hovered_candidate: None,
        }
    }
}

#[derive(Clone, Default)]
pub struct TextEditorInteractionState {
    identity: crate::accessibility::AccessibilityIdentity,
    inner: Rc<RefCell<TextEditorInteractionInner>>,
}

impl TextEditorInteractionState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn value(&self) -> String {
        self.inner.borrow().value.clone()
    }

    /// 本文を複製せずに参照します。コールバック内では編集状態を変更できません。
    pub fn with_value<R>(&self, read: impl FnOnce(&str) -> R) -> R {
        read(&self.inner.borrow().value)
    }

    pub fn set_value(&self, value: impl Into<String>) {
        let value = normalize_newlines(value.into());
        let mut inner = self.inner.borrow_mut();
        inner.value = value;
        inner.input_method = InputMethodState::default();
        inner.revision = inner.revision.wrapping_add(1);
        update_statistics(&mut inner);
        inner.cursor = inner.value.len();
        inner.selection_anchor = None;
        inner.selecting = false;
        inner.scroll_x = 0.0;
        inner.scroll_y = 0.0;
        inner.reveal_caret = true;
        inner.vertical_scroll_drag = None;
        inner.horizontal_scroll_drag = None;
        inner.undo.clear();
        inner.redo.clear();
        inner.last_edit_kind = None;
        inner.last_edit_at = None;
        inner.initialized = true;
    }

    /// 選択範囲をUTF-8バイト位置で返します。未選択時は空のカーソル範囲です。
    /// @since 27.0-dp.1
    pub fn selection(&self) -> Range<usize> {
        let inner = self.inner.borrow();
        selection_range(&inner).unwrap_or(inner.cursor..inner.cursor)
    }

    /// UTF-8バイト範囲を選択し、カーソルを終点へ移動します。
    /// 不正な境界は直前の文字境界へ丸めます。フォーカスは変更しません。
    /// @since 27.0-dp.1
    pub fn set_selection(&self, range: Range<usize>) {
        let mut inner = self.inner.borrow_mut();
        let boundary = |mut offset: usize| {
            offset = offset.min(inner.value.len());
            while !inner.value.is_char_boundary(offset) {
                offset -= 1;
            }
            offset
        };
        let start = boundary(range.start);
        let end = boundary(range.end);
        if inner.input_method.marked_range().is_some() {
            inner.input_method = InputMethodState::default();
        }
        inner.cursor = end;
        inner.selection_anchor = (start != end).then_some(start);
        inner.reveal_caret = true;
    }

    /// 表示内容のスクロール位置を論理ピクセルで返します。
    /// @since 27.0-dp.1
    pub fn scroll_offset(&self) -> crate::geometry::Point {
        let inner = self.inner.borrow();
        crate::geometry::Point::new(inner.scroll_x, inner.scroll_y)
    }

    /// Returns the last painted caret rectangle in window coordinates.
    /// Stale geometry is withheld after text, selection or scroll changes until
    /// the next paint. Hosts can anchor completion or inspection overlays without
    /// duplicating shaping, wrapping or DPI calculations.
    pub fn caret_bounds(&self) -> Option<Rect> {
        let inner = self.inner.borrow();
        inner
            .painted_caret
            .and_then(|(revision, cursor, scroll, bounds)| {
                (revision == inner.revision
                    && cursor == inner.cursor
                    && scroll == Point::new(inner.scroll_x, inner.scroll_y))
                .then_some(bounds)
            })
    }

    /// 外部Documentの更新を反映し、選択位置・スクロール・フォーカスを維持します。
    /// 更新範囲の後にある位置は差分に追従します。古いローカルUndo履歴は破棄します。
    /// 同一内容では何も変更せず、on_changeも呼びません。
    /// @since 27.0-dp.1
    pub fn synchronize_value(&self, value: impl Into<String>) {
        let value = normalize_newlines(value.into());
        let mut inner = self.inner.borrow_mut();
        if value == inner.value {
            return;
        }
        let old = &inner.value;
        let mut prefix = old
            .bytes()
            .zip(value.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(prefix) || !value.is_char_boundary(prefix) {
            prefix -= 1;
        }
        let mut suffix = old[prefix..]
            .bytes()
            .rev()
            .zip(value[prefix..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(old.len() - suffix)
            || !value.is_char_boundary(value.len() - suffix)
        {
            suffix -= 1;
        }
        let old_end = old.len() - suffix;
        let new_end = value.len() - suffix;
        let translate = |offset: usize| {
            if offset <= prefix {
                offset
            } else if offset >= old_end {
                new_end + offset - old_end
            } else {
                new_end
            }
        };
        inner.cursor = translate(inner.cursor);
        inner.selection_anchor = inner.selection_anchor.map(translate);
        inner.value = value;
        inner.revision = inner.revision.wrapping_add(1);
        inner.undo.clear();
        inner.redo.clear();
        inner.last_edit_kind = None;
        if prefix < old_end {
            inner.selecting = false;
        }
        inner.input_method = InputMethodState::default();
        update_statistics(&mut inner);
    }

    pub fn is_focused(&self) -> bool {
        self.inner.borrow().focused
    }

    /// Gives the editor initial keyboard focus before the first pointer event.
    /// Later focus changes from the window system still take precedence.
    pub fn focus(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.focused = true;
        inner.caret_blink_origin = Some(Instant::now());
        inner.reveal_caret = true;
    }

    pub fn revision(&self) -> u64 {
        self.inner.borrow().revision
    }

    /// Returns the logical line count and Unicode scalar-value count without
    /// cloning the document.
    pub fn statistics(&self) -> (usize, usize) {
        let inner = self.inner.borrow();
        (inner.line_count, inner.character_count)
    }

    pub fn can_undo(&self) -> bool {
        !self.inner.borrow().undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.inner.borrow().redo.is_empty()
    }

    /// Selects a matching range and returns its one-based index and the total
    /// number of matches. `from_start` restarts a search after the query has
    /// changed; subsequent calls continue from the current selection and wrap.
    pub fn find_match(
        &self,
        query: &str,
        backwards: bool,
        from_start: bool,
    ) -> Option<(usize, usize)> {
        if query.is_empty() {
            return None;
        }

        let mut inner = self.inner.borrow_mut();
        let selected = selection_range(&inner);
        let before = selected.as_ref().map_or(inner.cursor, |range| range.start);
        let after = selected.as_ref().map_or(inner.cursor, |range| range.end);
        // Count in one pass, keeping only the next hit and the wrap target.
        let mut total = 0;
        let mut wrap = None;
        let mut next = None;
        for (start, value) in inner.value.match_indices(query) {
            total += 1;
            let end = start + value.len();
            let hit = (total, start, end);
            if backwards || wrap.is_none() {
                wrap = Some(hit);
            }
            if !from_start && ((backwards && end <= before)
                || (!backwards && start >= after && next.is_none()))
            {
                next = Some(hit);
            }
        }
        let Some((index, start, end)) = next.or(wrap) else {
            inner.selection_anchor = None;
            return None;
        };
        inner.selection_anchor = Some(start);
        inner.cursor = end;
        inner.selecting = false;
        inner.reveal_caret = true;
        inner.caret_blink_origin = Some(Instant::now());
        Some((index, total))
    }

    /// Counts non-overlapping hits without moving the caret or selecting text.
    pub fn match_count(&self, query: &str) -> usize {
        if query.is_empty() {
            return 0;
        }
        self.inner.borrow().value.matches(query).count()
    }

    pub fn perform_undo(&self) -> bool {
        self.undo()
    }

    pub fn perform_redo(&self) -> bool {
        self.redo()
    }

    fn initialize(&self, value: String) {
        if self.inner.borrow().initialized {
            return;
        }
        self.set_value(value);
    }

    fn snapshot(inner: &TextEditorInteractionInner) -> EditorSnapshot {
        EditorSnapshot {
            value: inner.value.clone(),
            cursor: inner.cursor,
            selection_anchor: inner.selection_anchor,
        }
    }

    // Undo and redo replace the entire buffer. Move the outgoing text
    // to the other stack instead of allocating another document copy.
    fn take_snapshot(inner: &mut TextEditorInteractionInner) -> EditorSnapshot {
        EditorSnapshot {
            value: std::mem::take(&mut inner.value),
            cursor: inner.cursor,
            selection_anchor: inner.selection_anchor,
        }
    }

    fn restore(inner: &mut TextEditorInteractionInner, snapshot: EditorSnapshot) {
        inner.value = snapshot.value;
        inner.input_method = InputMethodState::default();
        inner.revision = inner.revision.wrapping_add(1);
        update_statistics(inner);
        inner.cursor = snapshot.cursor.min(inner.value.len());
        inner.selection_anchor = snapshot.selection_anchor;
        inner.selecting = false;
        inner.reveal_caret = true;
        inner.last_edit_kind = None;
        inner.last_edit_at = None;
    }

    fn undo(&self) -> bool {
        let mut inner = self.inner.borrow_mut();
        let Some(snapshot) = inner.undo.pop() else {
            return false;
        };
        let current = Self::take_snapshot(&mut inner);
        inner.redo.push(current);
        Self::restore(&mut inner, snapshot);
        true
    }

    fn redo(&self) -> bool {
        let mut inner = self.inner.borrow_mut();
        let Some(snapshot) = inner.redo.pop() else {
            return false;
        };
        let current = Self::take_snapshot(&mut inner);
        inner.undo.push(current);
        Self::restore(&mut inner, snapshot);
        true
    }

    fn edit(&self, operation: impl FnOnce(&mut TextEditorInteractionInner) -> bool) -> bool {
        self.edit_with_kind(EditKind::Discrete, operation)
    }

    fn edit_with_kind(
        &self,
        kind: EditKind,
        operation: impl FnOnce(&mut TextEditorInteractionInner) -> bool,
    ) -> bool {
        let mut inner = self.inner.borrow_mut();
        let composing = inner.input_method.marked_range().is_some()
            && inner.last_edit_kind == Some(EditKind::Composition);
        let before = Self::snapshot(&inner);
        if !operation(&mut inner) {
            return false;
        }
        // A composition owns a single history entry from the first marked
        // character through commit, even when candidate selection takes time.
        let marked = inner.input_method.marked_range().is_some();
        if composing && !marked {
            inner.last_edit_kind = None;
            inner.last_edit_at = None;
        }
        let text_changed = inner.value != before.value;
        if !text_changed
            && inner.cursor == before.cursor
            && inner.selection_anchor == before.selection_anchor
        {
            return false;
        }
        if text_changed {
            inner.revision = inner.revision.wrapping_add(1);
            update_statistics(&mut inner);
            let now = Instant::now();
            let grouped = composing
                || (!marked && kind != EditKind::Discrete
                    && inner.last_edit_kind == Some(kind)
                    && inner.last_edit_at.is_some_and(|previous| {
                        now.saturating_duration_since(previous) <= HISTORY_GROUP_INTERVAL
                    }));
            if !grouped && inner.undo.last() != Some(&before) {
                inner.undo.push(before);
                if inner.undo.len() > MAX_HISTORY {
                    inner.undo.remove(0);
                }
            }
            inner.redo.clear();
            if marked {
                inner.last_edit_kind = Some(EditKind::Composition);
                inner.last_edit_at = None;
            } else if !composing {
                inner.last_edit_kind = Some(kind);
                inner.last_edit_at = Some(now);
            } else if inner.undo.last().is_some_and(|entry| {
                entry.value == inner.value && entry.cursor == inner.cursor
                    && entry.selection_anchor == inner.selection_anchor
            }) {
                // Cancelling an insertion returned to the pre-composition state.
                inner.undo.pop();
            }
        }
        inner.reveal_caret = true;
        true
    }

    fn reset_caret(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.caret_blink_origin = Some(Instant::now());
        inner.reveal_caret = true;
    }

    fn input_method_text(&self, text: &str) -> bool {
        let mut handled = false;
        self.edit_with_kind(EditKind::Insert, |inner| {
            let selection = selection_range(inner);
            let mut input_method = std::mem::take(&mut inner.input_method);
            let mut cursor = inner.cursor;
            handled = input_method.handle_text(&mut inner.value, &mut cursor, selection, text);
            inner.cursor = cursor;
            if handled {
                inner.selection_anchor = None;
                inner.selecting = false;
            }
            inner.input_method = input_method;
            // A non-kana character can commit a pending reading and still
            // require literal insertion. Keep both changes in one edit.
            handled = handled || TextEditor::replace_selection(inner, text);
            handled
        });
        handled
    }

    fn input_method_action(&self, action: InputMethodAction) -> bool {
        // Navigation in a plain document must not snapshot the entire text.
        if self.inner.borrow().input_method.marked_range().is_none() {
            return false;
        }
        let mut handled = false;
        self.edit_with_kind(EditKind::Insert, |inner| {
            let mut input_method = std::mem::take(&mut inner.input_method);
            let mut cursor = inner.cursor;
            handled = match action {
                InputMethodAction::Next(delta) => {
                    input_method.select_next(&mut inner.value, &mut cursor, delta)
                }
                InputMethodAction::PreviousFromSpace => {
                    input_method.select_previous_from_space(&mut inner.value, &mut cursor)
                }
                InputMethodAction::Page(delta) => {
                    input_method.select_page(&mut inner.value, &mut cursor, delta)
                }
                InputMethodAction::Choose(index) => {
                    input_method.choose(&mut inner.value, &mut cursor, index)
                }
                InputMethodAction::Commit => {
                    input_method.commit_before_text(&mut inner.value, &mut cursor, '\n')
                }
                InputMethodAction::CommitForNavigation => {
                    input_method.commit(&mut inner.value, &mut cursor)
                }
                InputMethodAction::Cancel => input_method.cancel(&mut inner.value, &mut cursor),
                InputMethodAction::Backspace => {
                    input_method.backspace(&mut inner.value, &mut cursor)
                }
            };
            inner.cursor = cursor;
            inner.input_method = input_method;
            handled
        });
        handled
    }
}

#[derive(Clone, Copy)]
enum InputMethodAction {
    Next(isize),
    PreviousFromSpace,
    Page(isize),
    Choose(usize),
    Commit,
    CommitForNavigation,
    Cancel,
    Backspace,
}

/// テキストのUTF-8バイト範囲に適用する表示色。無効・重複範囲は描画時に無視します。
/// Documentの内容、選択、入力処理には影響しません。
/// @since 27.0-dp.1
#[derive(Clone, Debug)]
pub struct TextStyleSpan {
    /// 色を適用するUTF-8バイト範囲。
    pub range: Range<usize>,
    /// 現在のテーマから解決した文字色。
    pub color: crate::theme::Color,
}

pub struct TextEditor {
    interaction: TextEditorInteractionState,
    binding: Option<Binding<String>>,
    style_spans: Vec<TextStyleSpan>,
    placeholder: String,
    enabled: bool,
    read_only: bool,
    monospaced: bool,
    font_size: Option<f32>,
    padding: Option<f32>,
    line_wrap: bool,
    current_line: bool,
    follow_tail: bool,
    indent_guides: Option<usize>,
    bordered: bool,
    on_change: Option<RefCell<Box<dyn FnMut(&str)>>>,
}

impl TextEditor {
    pub fn new(binding: Binding<String>) -> Self {
        let interaction = TextEditorInteractionState::new();
        interaction.initialize(binding.get());
        Self {
            interaction,
            binding: Some(binding),
            style_spans: Vec::new(),
            placeholder: String::new(),
            enabled: true,
            read_only: false,
            monospaced: false,
            font_size: None,
            padding: None,
            line_wrap: false,
            current_line: false,
            follow_tail: false,
            indent_guides: None,
            bordered: false,
            on_change: None,
        }
    }

    pub fn with_interaction(interaction: TextEditorInteractionState) -> Self {
        Self {
            interaction,
            binding: None,
            style_spans: Vec::new(),
            placeholder: String::new(),
            enabled: true,
            read_only: false,
            monospaced: false,
            font_size: None,
            padding: None,
            line_wrap: false,
            current_line: false,
            follow_tail: false,
            indent_guides: None,
            bordered: false,
            on_change: None,
        }
    }

    pub fn value(self, value: impl Into<String>) -> Self {
        self.interaction
            .initialize(normalize_newlines(value.into()));
        self
    }

    /// 昇順かつ非重複の文字色範囲を指定します。既定では単色で描画します。
    /// 可視行だけを描画し、IME・選択背景・テキスト計測は標準エディタと共有します。
    /// @since 27.0-dp.1
    pub fn style_spans(mut self, mut spans: Vec<TextStyleSpan>) -> Self {
        spans.sort_by_key(|span| span.range.start);
        self.style_spans = spans;
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Prevents edits through this view while keeping selection, copying,
    /// scrolling and normal text colors available. Programmatic state updates
    /// remain possible. Unlike `enabled(false)`, this is a readable document view.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn monospaced(mut self, monospaced: bool) -> Self {
        self.monospaced = monospaced;
        self
    }

    /// Sets the editor text size in logical pixels.
    pub fn font_size(mut self, font_size: f32) -> Self {
        self.font_size = (font_size.is_finite() && font_size > 0.0).then_some(font_size);
        self
    }

    /// Wraps long logical lines to the available editor width.
    /// Overrides the native content inset in logical pixels. Rendering, hit
    /// testing, selection, scrollbars and IME anchors share this inset. Omit it
    /// to keep the theme default; negative or non-finite values resolve to zero.
    pub fn content_padding(mut self, padding: f32) -> Self {
        self.padding = Some(if padding.is_finite() {
            padding.max(0.0)
        } else {
            0.0
        });
        self
    }

    fn padding(&self, theme: &crate::theme::Theme) -> f32 {
        self.padding.unwrap_or(theme.spacing.large)
    }

    pub fn line_wrap(mut self, line_wrap: bool) -> Self {
        self.line_wrap = line_wrap;
        self
    }

    /// Follows appended output until the user scrolls or selects earlier text.
    /// Scrolling back to the bottom resumes following. This never requests focus.
    pub fn follow_tail(mut self, enabled: bool) -> Self {
        self.follow_tail = enabled;
        self
    }

    /// Highlights the caret's visual line while focused. Selection is painted
    /// above this background, using the ordinary editor selection treatment.
    pub fn highlight_current_line(mut self, enabled: bool) -> Self {
        self.current_line = enabled;
        self
    }

    /// Shows guides at indentation boundaries in monospaced, unwrapped text.
    /// Zero disables guides. Tabs follow the native text layout's tab stops.
    /// Only visible lines are visited; document storage and input are unchanged.
    pub fn indent_guides(mut self, columns: usize) -> Self {
        self.indent_guides = (columns > 0 && columns <= 16).then_some(columns);
        self
    }

    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    pub fn on_change(mut self, callback: impl FnMut(&str) + 'static) -> Self {
        self.on_change = Some(RefCell::new(Box::new(callback)));
        self
    }

    pub fn interaction(&self) -> &TextEditorInteractionState {
        &self.interaction
    }

    fn text(&self, value: impl Into<String>) -> Text {
        let mut text = Text::styled(value, TextRole::Body).cache_layout(false);
        if let Some(font_size) = self.font_size {
            text = text.font_size(font_size).line_height(font_size * 1.4);
        }
        if self.monospaced {
            text.monospaced()
        } else {
            text
        }
    }

    fn line_height(&self, context: &PaintContext<'_>) -> f32 {
        self.font_size
            .map(|font_size| font_size * 1.4)
            .unwrap_or(context.typography.style(TextRole::Body).line_height)
            * context.text_measurer.font_scale()
    }

    fn event_line_height(&self, context: &EventContext<'_>) -> f32 {
        self.font_size
            .map(|font_size| font_size * 1.4)
            .unwrap_or(context.typography.style(TextRole::Body).line_height)
            * context.text_measurer.font_scale()
    }

    fn wrap_width(&self, content: Rect, tokens: ScrollBarTokens) -> Option<f32> {
        self.line_wrap.then(|| {
            (content.size.width - super::Scroll::vertical_scrollbar_space(tokens)).max(1.0)
        })
    }

    fn content_bounds(bounds: Rect, padding: f32) -> Rect {
        Rect::new(
            bounds.origin.x + padding,
            bounds.origin.y + padding,
            (bounds.size.width - padding * 2.0).max(0.0),
            (bounds.size.height - padding * 2.0).max(0.0),
        )
    }

    fn commit_composition(&self) {
        let revision = self.interaction.revision();
        self.interaction.input_method_action(InputMethodAction::CommitForNavigation);
        if self.interaction.revision() != revision {
            self.synchronize();
        }
    }

    fn synchronize(&self) {
        if self.binding.is_none() && self.on_change.is_none() {
            return;
        }
        let value = self.interaction.value();
        if let Some(binding) = self.binding.as_ref() {
            if self.on_change.is_none() {
                binding.set_without_notification(value);
                return;
            }
            binding.set_without_notification(value.clone());
        }
        if let Some(callback) = self.on_change.as_ref() {
            (callback.borrow_mut())(&value);
        }
    }

    fn index_at_point(&self, point: Point, bounds: Rect, context: &mut EventContext<'_>) -> usize {
        let padding = self.padding(context.theme);
        let line_height = self.event_line_height(context).max(1.0);
        let content = Self::content_bounds(bounds, padding);
        let mut inner = self.interaction.inner.borrow_mut();
        refresh_line_width_cache(
            &mut inner,
            self.monospaced,
            line_height,
            self.wrap_width(content, context.theme.scrollbar),
            |line| {
                self.text(line)
                    .measure_unbounded_with_typography(context.text_measurer, context.typography)
                    .width
            },
        );
        let target_line = ((point.y - bounds.origin.y - padding + inner.scroll_y) / line_height)
            .floor()
            .max(0.0) as usize;
        let lines = &inner.cached_line_ranges;
        let range = lines
            .get(target_line)
            .or_else(|| lines.last())
            .cloned()
            .unwrap_or(0..0);
        let line = &inner.value[range.clone()];
        let target_x = (point.x - bounds.origin.x - padding
            + if self.line_wrap { 0.0 } else { inner.scroll_x })
        .max(0.0);
        let mut previous = range.start;
        let mut previous_width = 0.0;
        for (relative, character) in line.char_indices() {
            let next = relative + character.len_utf8();
            let width = self
                .text(&line[..next])
                .measure_unbounded_with_typography(context.text_measurer, context.typography)
                .width;
            if target_x < (previous_width + width) / 2.0 {
                return previous;
            }
            previous = range.start + next;
            previous_width = width;
        }
        range.end
    }

    fn set_cursor(&self, cursor: usize, extend: bool) -> bool {
        let mut inner = self.interaction.inner.borrow_mut();
        let cursor = clamp_boundary(&inner.value, cursor);
        if extend && inner.selection_anchor.is_none() {
            inner.selection_anchor = Some(inner.cursor);
        } else if !extend {
            inner.selection_anchor = None;
        }
        let changed = inner.cursor != cursor;
        inner.cursor = cursor;
        inner.selecting = false;
        inner.reveal_caret = true;
        inner.last_edit_kind = None;
        inner.last_edit_at = None;
        changed
    }

    fn move_horizontal(&self, right: bool, extend: bool) -> bool {
        let inner = self.interaction.inner.borrow();
        let cursor = inner.cursor;
        if !extend {
            if let Some(selection) = selection_range(&inner) {
                let target = if right {
                    selection.end
                } else {
                    selection.start
                };
                drop(inner);
                return self.set_cursor(target, false);
            }
        }
        let target = if right {
            next_boundary(&inner.value, cursor)
        } else {
            previous_boundary(&inner.value, cursor)
        };
        drop(inner);
        self.set_cursor(target, extend)
    }

    fn navigation_lines<'a>(
        &self,
        inner: &'a TextEditorInteractionInner,
    ) -> std::borrow::Cow<'a, [Range<usize>]> {
        // Key events may arrive after replacement but before the next paint.
        if !inner.cached_line_ranges.is_empty()
            && inner.cached_layout_revision == Some(inner.revision)
            && inner.cached_layout_wrap_width.is_some() == self.line_wrap
        {
            std::borrow::Cow::Borrowed(&inner.cached_line_ranges)
        } else {
            std::borrow::Cow::Owned(line_ranges(&inner.value))
        }
    }

    fn move_vertical(&self, down: bool, extend: bool) -> bool {
        self.move_vertical_by(if down { 1 } else { -1 }, extend)
    }

    fn move_vertical_by(&self, amount: isize, extend: bool) -> bool {
        let inner = self.interaction.inner.borrow();
        let lines = self.navigation_lines(&inner);
        let (line_index, column) = line_and_column(&inner.value, inner.cursor, &lines);
        let target_line = line_index
            .saturating_add_signed(amount)
            .min(lines.len().saturating_sub(1));
        let target = index_for_column(&inner.value, &lines[target_line], column);
        drop(inner);
        self.set_cursor(target, extend)
    }

    fn move_line_edge(&self, end: bool, extend: bool) -> bool {
        let inner = self.interaction.inner.borrow();
        let lines = self.navigation_lines(&inner);
        let (line, _) = line_and_column(&inner.value, inner.cursor, &lines);
        let target = if end {
            lines[line].end
        } else {
            lines[line].start
        };
        drop(inner);
        self.set_cursor(target, extend)
    }

    fn select_all(&self) -> bool {
        self.commit_composition();
        let mut inner = self.interaction.inner.borrow_mut();
        if inner.value.is_empty() {
            return false;
        }
        let changed = inner.selection_anchor != Some(0) || inner.cursor != inner.value.len();
        inner.selection_anchor = Some(0);
        inner.cursor = inner.value.len();
        inner.selecting = false;
        inner.last_edit_kind = None;
        inner.last_edit_at = None;
        changed
    }

    fn replace_selection(inner: &mut TextEditorInteractionInner, replacement: &str) -> bool {
        let range = selection_range(inner).unwrap_or(inner.cursor..inner.cursor);
        if range.is_empty() && replacement.is_empty() {
            return false;
        }
        if inner.input_method.marked_range().is_some() {
            inner.input_method = InputMethodState::default();
        }
        inner.value.replace_range(range.clone(), replacement);
        inner.cursor = range.start + replacement.len();
        inner.selection_anchor = None;
        inner.selecting = false;
        true
    }

    fn event_document_size(&self, bounds: Rect, context: &mut EventContext<'_>) -> Size {
        let line_height = self.event_line_height(context).max(1.0);
        let content = Self::content_bounds(bounds, self.padding(context.theme));
        let mut inner = self.interaction.inner.borrow_mut();
        refresh_line_width_cache(
            &mut inner,
            self.monospaced,
            line_height,
            self.wrap_width(content, context.theme.scrollbar),
            |line| {
                self.text(line)
                    .measure_unbounded_with_typography(context.text_measurer, context.typography)
                    .width
            },
        );
        let width = if self.line_wrap {
            content.size.width
        } else {
            inner.cached_max_width + context.theme.text_field.caret_width
        };
        let line_count = inner.cached_line_ranges.len();
        Size::new(width, line_count as f32 * line_height)
    }

    fn begin_scrollbar_drag(
        &self,
        position: Point,
        bounds: Rect,
        context: &mut EventContext<'_>,
    ) -> bool {
        let padding = self.padding(context.theme);
        let viewport = Self::content_bounds(bounds, padding);
        let document = self.event_document_size(bounds, context);
        let offset = {
            let inner = self.interaction.inner.borrow();
            Point::new(inner.scroll_x, inner.scroll_y)
        };
        let geometry =
            editor_scrollbar_geometry(viewport, document, offset, context.theme.scrollbar);

        if let Some(vertical) = geometry.vertical
            && vertical.track.expanded(4.0).contains(position)
        {
            let grab = if vertical.thumb.contains(position) {
                position.y - vertical.thumb.origin.y
            } else {
                vertical.thumb.size.height / 2.0
            };
            let mut inner = self.interaction.inner.borrow_mut();
            inner.vertical_scroll_drag = Some(grab);
            inner.horizontal_scroll_drag = None;
            inner.reveal_caret = false;
            inner.scroll_y = scrollbar_offset(
                position.y,
                grab,
                vertical.track,
                vertical.thumb.size.height,
                vertical.maximum_offset,
            );
            return true;
        }

        if let Some(horizontal) = geometry.horizontal
            && horizontal.track.expanded(4.0).contains(position)
        {
            let grab = if horizontal.thumb.contains(position) {
                position.x - horizontal.thumb.origin.x
            } else {
                horizontal.thumb.size.width / 2.0
            };
            let mut inner = self.interaction.inner.borrow_mut();
            inner.horizontal_scroll_drag = Some(grab);
            inner.vertical_scroll_drag = None;
            inner.reveal_caret = false;
            inner.scroll_x = scrollbar_offset(
                position.x,
                grab,
                horizontal.track,
                horizontal.thumb.size.width,
                horizontal.maximum_offset,
            );
            return true;
        }

        false
    }

    fn update_scrollbar_drag(
        &self,
        position: Point,
        bounds: Rect,
        context: &mut EventContext<'_>,
    ) -> bool {
        let (vertical_grab, horizontal_grab, offset) = {
            let inner = self.interaction.inner.borrow();
            (
                inner.vertical_scroll_drag,
                inner.horizontal_scroll_drag,
                Point::new(inner.scroll_x, inner.scroll_y),
            )
        };
        if vertical_grab.is_none() && horizontal_grab.is_none() {
            return false;
        }

        let viewport = Self::content_bounds(bounds, self.padding(context.theme));
        let document = self.event_document_size(bounds, context);
        let geometry =
            editor_scrollbar_geometry(viewport, document, offset, context.theme.scrollbar);
        let mut inner = self.interaction.inner.borrow_mut();
        if let (Some(grab), Some(vertical)) = (vertical_grab, geometry.vertical) {
            inner.scroll_y = scrollbar_offset(
                position.y,
                grab,
                vertical.track,
                vertical.thumb.size.height,
                vertical.maximum_offset,
            );
        }
        if let (Some(grab), Some(horizontal)) = (horizontal_grab, geometry.horizontal) {
            inner.scroll_x = scrollbar_offset(
                position.x,
                grab,
                horizontal.track,
                horizontal.thumb.size.width,
                horizontal.maximum_offset,
            );
        }
        true
    }
}

impl View for TextEditor {
    fn measure(&self, constraints: Constraints, _context: &mut MeasureContext<'_>) -> Size {
        constraints.constrain(Size::new(
            constraints.maximum.width.min(640.0),
            constraints.maximum.height.min(480.0),
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }
        let padding = self.padding(context.theme);
        let content = Self::content_bounds(bounds, padding);
        let mut inner = self.interaction.inner.borrow_mut();
        inner.enabled = self.enabled;
        let cursor = inner.cursor.min(inner.value.len());
        let selection = selection_range(&inner);
        let focused = inner.focused && inner.enabled;
        let marked = inner.input_method.marked_range();
        let converting = inner.input_method.is_converting();
        let can_undo = !inner.undo.is_empty();
        let can_redo = !inner.redo.is_empty();
        let line_height = self.line_height(context).max(1.0);
        refresh_line_width_cache(
            &mut inner,
            self.monospaced,
            line_height,
            self.wrap_width(content, context.theme.scrollbar),
            |line| {
                self.text(line)
                    .measure_unbounded_with_typography(context.text_measurer, context.typography)
                    .width
            },
        );
        let content_width = if self.line_wrap {
            content.size.width
        } else {
            inner.cached_max_width + context.theme.text_field.caret_width
        };
        let content_height = inner.cached_line_ranges.len() as f32 * line_height;
        let maximum_x = if self.line_wrap {
            0.0
        } else {
            (content_width - content.size.width).max(0.0)
        };
        let maximum_y = (content_height - content.size.height).max(0.0);
        if self.follow_tail && inner.tail_attached && !inner.selecting && selection.is_none() {
            inner.scroll_y = maximum_y;
        }
        inner.scroll_x = inner.scroll_x.clamp(0.0, maximum_x);
        inner.scroll_y = inner.scroll_y.clamp(0.0, maximum_y);

        let cursor_line = line_at(cursor, &inner.cached_line_ranges);
        let cursor_prefix = &inner.value[inner.cached_line_ranges[cursor_line].start..cursor];
        let cursor_x = self
            .text(cursor_prefix)
            .measure_unbounded_with_typography(context.text_measurer, context.typography)
            .width;
        if inner.reveal_caret && focused {
            let horizontal_margin = context.theme.spacing.small;
            if cursor_x < inner.scroll_x {
                inner.scroll_x = cursor_x.max(0.0);
            } else if cursor_x + horizontal_margin > inner.scroll_x + content.size.width {
                inner.scroll_x = (cursor_x + horizontal_margin - content.size.width).min(maximum_x);
            }
            let cursor_y = cursor_line as f32 * line_height;
            if cursor_y < inner.scroll_y {
                inner.scroll_y = cursor_y;
            } else if cursor_y + line_height > inner.scroll_y + content.size.height {
                inner.scroll_y = (cursor_y + line_height - content.size.height).min(maximum_y);
            }
            inner.reveal_caret = false;
        }
        if self.follow_tail
            && inner.scroll_y >= maximum_y - 1.0
            && !inner.selecting
            && selection.is_none()
        {
            inner.tail_attached = true;
        }
        let scroll_x = inner.scroll_x;
        let scroll_y = inner.scroll_y;
        drop(inner);

        context.record_command_status(CommandStatus::new(
            commands::UNDO,
            bounds,
            focused && !self.read_only && can_undo,
        ));
        context.record_command_status(CommandStatus::new(
            commands::REDO,
            bounds,
            focused && !self.read_only && can_redo,
        ));
        let painted_revision = self.interaction.revision();
        self.interaction.inner.borrow_mut().painted_caret = Some((
            painted_revision,
            cursor,
            Point::new(scroll_x, scroll_y),
            Rect::new(
                content.origin.x + cursor_x - scroll_x,
                content.origin.y + cursor_line as f32 * line_height - scroll_y,
                context.theme.text_field.caret_width,
                line_height,
            ),
        ));

        let document = self.interaction.inner.borrow();
        let value = &document.value;
        let lines = &document.cached_line_ranges;
        let line_widths = &document.cached_line_widths;
        let has_selection = selection.is_some();
        context.record_command_status(CommandStatus::new(
            commands::COPY,
            bounds,
            focused && has_selection,
        ));
        context.record_command_status(CommandStatus::new(
            commands::CUT,
            bounds,
            focused && !self.read_only && has_selection,
        ));
        context.record_command_status(CommandStatus::new(
            commands::PASTE,
            bounds,
            focused && !self.read_only,
        ));
        context.record_command_status(CommandStatus::new(
            commands::DELETE,
            bounds,
            focused && !self.read_only && (has_selection || cursor < value.len()),
        ));
        context.record_command_status(CommandStatus::new(
            commands::SELECT_ALL,
            bounds,
            focused && !value.is_empty(),
        ));

        let first_visible_line = (scroll_y / line_height).floor() as usize;
        let last_visible_line = ((scroll_y + content.size.height) / line_height).ceil() as usize;
        let visible_lines = first_visible_line.min(lines.len())..last_visible_line.min(lines.len());

        let mut node = AccessibilityNode::new(AccessibilityRole::TextField, bounds);
        node.label = Some(if self.placeholder.is_empty() {
            "Document".into()
        } else {
            self.placeholder.clone()
        });
        node.value = Some(value.clone());
        node.enabled = self.enabled;
        node.focusable = true;
        node.focused = focused;
        node.identity = Some(self.interaction.identity);
        context.record_accessibility(node);

        Rectangle::new()
            .color(RectangleColor::Custom(context.theme.colors.surface))
            .radius(if self.bordered {
                CornerRadius::Small
            } else {
                CornerRadius::None
            })
            .shadow(ShadowStyle::None)
            .border(if self.bordered {
                BorderStyle::custom(
                    if focused && context.window_active() {
                        context.theme.text_field.focused_border
                    } else {
                        context.theme.text_field.border
                    },
                    context.theme.text_field.stroke_width,
                )
            } else {
                BorderStyle::None
            })
            .paint(bounds, context);

        context
            .display_list
            .push(DrawCommand::PushClip { rect: content });
        if self.current_line && focused {
            context.display_list.push(DrawCommand::FillRect {
                rect: Rect::new(
                    content.origin.x,
                    content.origin.y + cursor_line as f32 * line_height - scroll_y,
                    content.size.width,
                    line_height,
                ),
                color: context.theme.colors.surface_subtle,
            });
        }
        if let Some(columns) = self
            .indent_guides
            .filter(|_| self.monospaced && !self.line_wrap)
        {
            let advance = self
                .text(" ")
                .measure_unbounded_with_typography(context.text_measurer, context.typography)
                .width;
            let tab_columns = (self
                .text("\t")
                .measure_unbounded_with_typography(context.text_measurer, context.typography)
                .width
                / advance.max(1.0))
            .round()
            .max(1.0) as usize;
            for index in visible_lines.clone() {
                let line = &value[lines[index].clone()];
                let indentation =
                    line.chars()
                        .take_while(|c| matches!(c, ' ' | '\t'))
                        .fold(0, |col, c| {
                            if c == '\t' {
                                (col / tab_columns + 1) * tab_columns
                            } else {
                                col + 1
                            }
                        });
                // Horizontal scrolling must not turn a long whitespace prefix
                // into millions of offscreen guide commands.
                let first =
                    (((scroll_x / advance.max(1.0)).floor() as usize / columns) + 1) * columns;
                let last = (((scroll_x + content.size.width) / advance.max(1.0)).ceil() as usize)
                    .min(indentation);
                for column in (first..=last).step_by(columns) {
                    let x = content.origin.x + column as f32 * advance - scroll_x;
                    if x >= content.origin.x && x < content.origin.x + content.size.width {
                        context.display_list.push(DrawCommand::FillRect {
                            rect: Rect::new(
                                x,
                                content.origin.y + index as f32 * line_height - scroll_y,
                                1.0 / context.text_measurer.font_scale().max(1.0),
                                line_height,
                            ),
                            color: context.theme.colors.border,
                        });
                    }
                }
            }
        }
        if let Some(selection) = selection.as_ref() {
            for line_index in visible_lines.clone() {
                let range = &lines[line_index];
                let start = selection.start.max(range.start);
                let end = selection.end.min(range.end);
                if start >= end && !(selection.end > range.end && selection.start <= range.end) {
                    continue;
                }
                let line = &value[range.clone()];
                let start_width = self
                    .text(&line[..start.saturating_sub(range.start)])
                    .measure_unbounded_with_typography(context.text_measurer, context.typography)
                    .width;
                let end_width = self
                    .text(&line[..end.saturating_sub(range.start)])
                    .measure_unbounded_with_typography(context.text_measurer, context.typography)
                    .width;
                let width = (end_width - start_width).max(if start == end { 3.0 } else { 0.0 });
                context.display_list.push(DrawCommand::FillRoundedRect {
                    rect: Rect::new(
                        content.origin.x + start_width - scroll_x,
                        content.origin.y + line_index as f32 * line_height - scroll_y,
                        width,
                        line_height,
                    ),
                    radius: context.theme.text_field.selection_radius,
                    color: context.theme.text_field.selection,
                });
            }
        }

        if converting && let Some(marked) = marked.as_ref() {
            for line_index in visible_lines.clone() {
                let line_range = &lines[line_index];
                let start = marked.start.max(line_range.start);
                let end = marked.end.min(line_range.end);
                if start >= end {
                    continue;
                }
                let line = &value[line_range.clone()];
                let start_width = self
                    .text(&line[..start - line_range.start])
                    .measure_unbounded_with_typography(context.text_measurer, context.typography)
                    .width;
                let end_width = self
                    .text(&line[..end - line_range.start])
                    .measure_unbounded_with_typography(context.text_measurer, context.typography)
                    .width;
                context.display_list.push(DrawCommand::FillRoundedRect {
                    rect: Rect::new(
                        content.origin.x + start_width - scroll_x,
                        content.origin.y + line_index as f32 * line_height - scroll_y,
                        (end_width - start_width).max(1.0),
                        line_height,
                    ),
                    radius: context.theme.text_field.selection_radius,
                    color: context.theme.colors.accent_soft,
                });
            }
        }

        if value.is_empty() && !focused && !self.placeholder.is_empty() {
            Text::body(self.placeholder.clone())
                .color(context.theme.text_field.placeholder_foreground)
                .accessibility_hidden(true)
                .paint(content, context);
        } else if !value.is_empty() {
            for line_index in visible_lines.clone() {
                let range = &lines[line_index];
                let mut runs = Vec::new();
                let mut offset = range.start;
                let start_span = self
                    .style_spans
                    .partition_point(|span| span.range.end <= range.start);
                for span in self.style_spans[start_span..]
                    .iter()
                    .take_while(|span| span.range.start < range.end)
                {
                    let start = span.range.start.max(range.start);
                    let end = span.range.end.min(range.end);
                    if start < offset
                        || start >= end
                        || !value.is_char_boundary(start)
                        || !value.is_char_boundary(end)
                    {
                        continue;
                    }
                    if start > offset {
                        runs.push((offset..start, context.theme.colors.text_primary));
                    }
                    runs.push((start..end, span.color));
                    offset = end;
                }
                if offset < range.end {
                    runs.push((offset..range.end, context.theme.colors.text_primary));
                }
                for (run, color) in runs {
                    let x = self
                        .text(&value[range.start..run.start])
                        .measure_unbounded_with_typography(
                            context.text_measurer,
                            context.typography,
                        )
                        .width;
                    self.text(value[run].to_owned())
                        .color(color)
                        .accessibility_hidden(true)
                        .paint(
                            Rect::new(
                                content.origin.x + x - scroll_x,
                                content.origin.y + line_index as f32 * line_height - scroll_y,
                                (line_widths[line_index] + context.theme.text_field.caret_width)
                                    .max(content.size.width),
                                line_height,
                            ),
                            context,
                        );
                }
            }
        }

        if let Some(marked) = marked.as_ref() {
            for line_index in visible_lines.clone() {
                let line_range = &lines[line_index];
                let start = marked.start.max(line_range.start);
                let end = marked.end.min(line_range.end);
                if start >= end {
                    continue;
                }
                let line = &value[line_range.clone()];
                let start_width = self
                    .text(&line[..start - line_range.start])
                    .measure_unbounded_with_typography(context.text_measurer, context.typography)
                    .width;
                let end_width = self
                    .text(&line[..end - line_range.start])
                    .measure_unbounded_with_typography(context.text_measurer, context.typography)
                    .width;
                let thickness = if converting { 2.0 } else { 1.0 };
                context.display_list.push(DrawCommand::FillRect {
                    rect: Rect::new(
                        content.origin.x + start_width - scroll_x,
                        content.origin.y + (line_index + 1) as f32 * line_height
                            - scroll_y
                            - thickness,
                        (end_width - start_width).max(1.0),
                        thickness,
                    ),
                    color: context.theme.colors.accent,
                });
            }
        }

        drop(document);
        if focused && !self.read_only && selection.is_none() {
            let now = Instant::now();
            let (visible, next_redraw) = caret_state(&self.interaction, now);
            context.request_redraw_in_at(bounds, next_redraw);
            if visible {
                context.display_list.push(DrawCommand::FillRoundedRect {
                    rect: Rect::new(
                        content.origin.x + cursor_x - scroll_x,
                        content.origin.y + cursor_line as f32 * line_height - scroll_y,
                        context.theme.text_field.caret_width,
                        line_height,
                    ),
                    radius: context.theme.text_field.caret_width / 2.0,
                    color: context.theme.text_field.caret,
                });
            }
        }
        context.display_list.push(DrawCommand::PopClip);

        if focused {
            let anchor = Rect::new(
                content.origin.x + cursor_x - scroll_x,
                content.origin.y + cursor_line as f32 * line_height - scroll_y,
                1.0,
                line_height,
            );
            let now = Instant::now();
            let (candidate_panel, mode_indicator) = {
                let inner = self.interaction.inner.borrow();
                let (candidates, selected) = inner.input_method.candidates();
                (
                    paint_candidates(
                        anchor,
                        candidates,
                        selected,
                        inner.hovered_candidate,
                        context,
                    ),
                    inner.input_method.mode_indicator(now),
                )
            };
            self.interaction.inner.borrow_mut().candidate_panel = candidate_panel;
            if let Some((japanese, expires_at)) = mode_indicator {
                paint_input_mode_indicator(anchor, japanese, context);
                context.request_redraw_in_at(bounds.expanded(16.0), expires_at);
            }
        } else {
            let mut inner = self.interaction.inner.borrow_mut();
            inner.candidate_panel = None;
            inner.hovered_candidate = None;
        }

        paint_editor_scrollbars(
            content,
            Size::new(content_width, content_height),
            Point::new(scroll_x, scroll_y),
            context.theme.scrollbar,
            context,
        );
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if self.follow_tail
            && matches!(event,
            ViewEvent::Scroll { position, .. } | ViewEvent::PointerPressed { position, .. } if bounds.contains(*position))
        {
            self.interaction.inner.borrow_mut().tail_attached = false;
        }

        if let ViewEvent::ReconcileComponents { retained } = event {
            if !retained.contains(&self.interaction.identity) {
                self.handle_event(bounds, &ViewEvent::PointerLeft, context);
                self.handle_event(bounds, &ViewEvent::FocusChanged { focused: false }, context);
            }
            return EventResult::Ignored;
        }

        if self.read_only && self.interaction.is_focused() {
            // A read-only view has no visible caret. Navigate the viewport itself,
            // preserving one line of context and leaving Shift selection intact.
            if let ViewEvent::KeyPressed { key, modifiers } = event
                && modifiers.bits() == 0
                && matches!(key, Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown)
            {
                let line = self.event_line_height(context).max(1.0);
                let height = Self::content_bounds(bounds, self.padding(context.theme)).size.height;
                let page = ((height / line).floor() - 1.0).max(1.0) * line;
                let delta = match key {
                    Key::ArrowUp => -line,
                    Key::ArrowDown => line,
                    Key::PageUp => -page,
                    _ => page,
                };
                let maximum = (self.event_document_size(bounds, context).height - height).max(0.0);
                let mut inner = self.interaction.inner.borrow_mut();
                inner.scroll_y = (inner.scroll_y + delta).clamp(0.0, maximum);
                inner.reveal_caret = false;
                if self.follow_tail {
                    inner.tail_attached = inner.scroll_y >= maximum - 1.0;
                }
                context.request_redraw_in(bounds);
                return EventResult::Consumed;
            }
            let edits = match event {
                ViewEvent::TextInput { .. } | ViewEvent::Backspace | ViewEvent::Delete => true,
                ViewEvent::KeyPressed { key, modifiers } => match key {
                    // Read-only documents leave Tab and Shift+Tab to the focus dispatcher.
                    Key::Tab => return EventResult::Ignored,
                    Key::Enter | Key::Space | Key::CapsLock => true,
                    Key::Character(value) => {
                        !modifiers.shortcut()
                            || matches!(value, 'x' | 'X' | 'v' | 'V' | 'z' | 'Z' | 'y' | 'Y')
                    }
                    _ => false,
                },
                ViewEvent::Command { command, .. } => [
                    commands::CUT,
                    commands::PASTE,
                    commands::DELETE,
                    commands::UNDO,
                    commands::REDO,
                ]
                .contains(command),
                _ => false,
            };
            if edits {
                return EventResult::Consumed;
            }
        }
        match event {
            ViewEvent::KeyPressed {
                key: Key::CapsLock, ..
            } if self.interaction.is_focused() => {
                self.commit_composition();
                self.interaction.inner.borrow_mut().input_method.synchronize();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }

            ViewEvent::PointerMoved { position } => {
                if self.update_scrollbar_drag(*position, bounds, context) {
                    context.request_redraw_in(bounds);
                    return EventResult::Consumed;
                }
                let hovered = bounds.contains(*position);
                let selecting = {
                    let mut inner = self.interaction.inner.borrow_mut();
                    let candidate_hover = inner
                        .candidate_panel
                        .as_ref()
                        .and_then(|panel| panel.candidate_at(*position));
                    let candidate_hover_changed = inner.hovered_candidate != candidate_hover;
                    inner.hovered = hovered;
                    inner.hovered_candidate = candidate_hover;
                    if candidate_hover_changed {
                        context.request_redraw();
                    }
                    inner.selecting && inner.focused
                };
                if hovered {
                    context.set_cursor(CursorIcon::Text);
                }
                if selecting {
                    let content = Self::content_bounds(bounds, self.padding(context.theme));
                    {
                        let mut inner = self.interaction.inner.borrow_mut();
                        if position.y < content.origin.y {
                            inner.scroll_y = (inner.scroll_y
                                - (content.origin.y - position.y).min(32.0))
                            .max(0.0);
                        } else if position.y > content.origin.y + content.size.height {
                            inner.scroll_y +=
                                (position.y - content.origin.y - content.size.height).min(32.0);
                        }
                        if position.x < content.origin.x {
                            inner.scroll_x = (inner.scroll_x
                                - (content.origin.x - position.x).min(32.0))
                            .max(0.0);
                        } else if position.x > content.origin.x + content.size.width {
                            inner.scroll_x +=
                                (position.x - content.origin.x - content.size.width).min(32.0);
                        }
                        inner.reveal_caret = false;
                    }
                    let cursor = self.index_at_point(*position, bounds, context);
                    self.interaction.inner.borrow_mut().cursor = cursor;
                    context.request_redraw_in(bounds);
                }
                EventResult::Ignored
            }
            ViewEvent::PointerLeft => {
                let mut inner = self.interaction.inner.borrow_mut();
                let changed = inner.hovered || inner.hovered_candidate.is_some();
                inner.hovered = false;
                inner.hovered_candidate = None;
                drop(inner);
                if changed {
                    context.request_redraw();
                }
                EventResult::Ignored
            }
            ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            } if bounds.contains(*position) => {
                if self.begin_scrollbar_drag(*position, bounds, context) {
                    context.request_redraw_in(bounds);
                    return EventResult::Consumed;
                }
                self.commit_composition();
                let cursor = self.index_at_point(*position, bounds, context);
                let mut inner = self.interaction.inner.borrow_mut();
                inner.focused = self.enabled;
                inner.cursor = cursor;
                inner.selection_anchor = Some(cursor);
                inner.selecting = true;
                inner.reveal_caret = true;
                inner.last_edit_kind = None;
                inner.last_edit_at = None;
                inner.caret_blink_origin = Some(Instant::now());
                drop(inner);
                context.request_keyboard_focus(bounds);
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::PointerReleased {
                button: PointerButton::Primary,
                ..
            } => {
                let mut inner = self.interaction.inner.borrow_mut();
                let ended_scroll_drag = inner.vertical_scroll_drag.take().is_some()
                    || inner.horizontal_scroll_drag.take().is_some();
                if ended_scroll_drag {
                    drop(inner);
                    context.request_redraw_in(bounds);
                    return EventResult::Consumed;
                }
                if !inner.selecting {
                    return EventResult::Ignored;
                }
                inner.selecting = false;
                if inner.selection_anchor == Some(inner.cursor) {
                    inner.selection_anchor = None;
                }
                drop(inner);
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::PointerFocusRequested { position } => {
                if context.candidate_press && !self.interaction.is_focused() {
                    return EventResult::Ignored;
                }
                let candidate = self
                    .interaction
                    .inner
                    .borrow()
                    .candidate_panel
                    .as_ref()
                    .and_then(|panel| panel.candidate_at(*position));
                if let Some(candidate) = candidate
                    && self.interaction.is_focused()
                    && self
                        .interaction
                        .input_method_action(InputMethodAction::Choose(candidate))
                {
                    self.interaction.inner.borrow_mut().hovered_candidate = None;
                    self.synchronize();
                    self.interaction.reset_caret();
                    context.intercept_pointer_press();
                    context.request_redraw();
                    return EventResult::Consumed;
                }
                if context.candidate_press {
                    return EventResult::Ignored;
                }
                let focused = bounds.contains(*position) && self.enabled;
                if !focused {
                    self.commit_composition();
                }
                let mut inner = self.interaction.inner.borrow_mut();
                let changed = inner.focused != focused;
                inner.focused = focused;
                if !focused {
                    inner.selecting = false;
                    inner.caret_blink_origin = None;
                    inner.candidate_panel = None;
                    inner.hovered_candidate = None;
                }
                drop(inner);
                if changed {
                    context.request_redraw_in(bounds);
                }
                EventResult::Ignored
            }
            ViewEvent::KeyboardFocusRequested { bounds: target } => {
                let focused = target.is_some_and(|target| target == bounds) && self.enabled;
                if !focused {
                    self.commit_composition();
                }
                let mut inner = self.interaction.inner.borrow_mut();
                let changed = inner.focused != focused;
                inner.focused = focused;
                if focused {
                    inner.caret_blink_origin = Some(Instant::now());
                } else {
                    inner.selecting = false;
                    inner.caret_blink_origin = None;
                }
                drop(inner);
                if changed {
                    context.request_redraw_in(bounds);
                }
                EventResult::Ignored
            }
            ViewEvent::FocusChanged { focused: false } => {
                self.commit_composition();
                let mut inner = self.interaction.inner.borrow_mut();
                let changed = inner.focused || inner.selecting;
                inner.focused = false;
                inner.selecting = false;
                inner.caret_blink_origin = None;
                inner.candidate_panel = None;
                inner.hovered_candidate = None;
                drop(inner);
                if changed {
                    context.request_redraw_in(bounds);
                }
                EventResult::Ignored
            }
            ViewEvent::Scroll {
                position,
                delta_x,
                delta_y,
            } if bounds.contains(*position) => {
                let can_page = self
                    .interaction
                    .inner
                    .borrow()
                    .candidate_panel
                    .as_ref()
                    .is_some_and(|panel| panel.contains(*position) && panel.has_multiple_pages());
                if can_page && *delta_y != 0.0 {
                    let direction = if *delta_y > 0.0 { 1 } else { -1 };
                    if self
                        .interaction
                        .input_method_action(InputMethodAction::Page(direction))
                    {
                        self.synchronize();
                        context.request_redraw();
                        return EventResult::Consumed;
                    }
                }
                let mut inner = self.interaction.inner.borrow_mut();
                inner.scroll_x = (inner.scroll_x + delta_x).max(0.0);
                inner.scroll_y = (inner.scroll_y + delta_y).max(0.0);
                inner.reveal_caret = false;
                drop(inner);
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::TextInput { text } if self.interaction.is_focused() => {
                let inserted: String = text
                    .chars()
                    .filter(|character| *character == '\t' || !character.is_control())
                    .collect();
                if !inserted.is_empty()
                    && self.interaction.input_method_text(&inserted)
                {
                    self.synchronize();
                    self.interaction.reset_caret();
                    context.request_redraw_in(bounds.expanded(220.0));
                }
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::Space,
                modifiers,
            } if self.interaction.is_focused() && modifiers.control() => {
                self.commit_composition();
                self.interaction.inner.borrow_mut().input_method.toggle();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::Space,
                modifiers,
            } if self.interaction.is_focused() && modifiers.shift() && !modifiers.shortcut() => {
                if self
                    .interaction
                    .input_method_action(InputMethodAction::PreviousFromSpace)
                {
                    self.synchronize();
                    self.interaction.reset_caret();
                    context.request_redraw_in(bounds.expanded(220.0));
                    EventResult::Consumed
                } else {
                    EventResult::Ignored
                }
            }
            ViewEvent::KeyPressed {
                key: Key::Escape, ..
            } if self.interaction.is_focused() => {
                if self
                    .interaction
                    .input_method_action(InputMethodAction::Cancel)
                {
                    self.synchronize();
                    context.request_redraw_in(bounds);
                    EventResult::Consumed
                } else {
                    EventResult::Ignored
                }
            }
            ViewEvent::KeyPressed {
                key: Key::Enter, ..
            } if self.interaction.is_focused() => {
                if self
                    .interaction
                    .input_method_action(InputMethodAction::Commit)
                {
                    self.synchronize();
                } else if self
                    .interaction
                    .edit(|inner| Self::replace_selection(inner, "\n"))
                {
                    self.synchronize();
                }
                self.interaction.reset_caret();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::KeyPressed { key: Key::Tab, .. } if self.interaction.is_focused() => {
                if self
                    .interaction
                    .edit(|inner| Self::replace_selection(inner, "    "))
                {
                    self.synchronize();
                }
                self.interaction.reset_caret();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::Character(character),
                modifiers,
            } if self.interaction.is_focused()
                && modifiers.shortcut()
                && (*character == 'z' || *character == 'Z') =>
            {
                let changed = if modifiers.shift() {
                    self.interaction.redo()
                } else {
                    self.interaction.undo()
                };
                if changed {
                    self.synchronize();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::Character(character),
                modifiers,
            } if self.interaction.is_focused()
                && modifiers.shortcut()
                && (*character == 'y' || *character == 'Y') =>
            {
                if self.interaction.redo() {
                    self.synchronize();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::Character(character),
                modifiers,
            } if self.interaction.is_focused()
                && modifiers.shortcut()
                && (*character == 'c' || *character == 'C') =>
            {
                let selected = {
                    let inner = self.interaction.inner.borrow();
                    selection_range(&inner).map(|range| inner.value[range].to_owned())
                };
                if let Some(selected) = selected {
                    let _ = set_system_clipboard_text(&selected);
                }
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::Character(character),
                modifiers,
            } if self.interaction.is_focused()
                && modifiers.shortcut()
                && (*character == 'x' || *character == 'X') =>
            {
                let selected = {
                    let inner = self.interaction.inner.borrow();
                    selection_range(&inner).map(|range| inner.value[range].to_owned())
                };
                if let Some(selected) = selected
                    && set_system_clipboard_text(&selected)
                    && self
                        .interaction
                        .edit(|inner| Self::replace_selection(inner, ""))
                {
                    self.synchronize();
                    self.interaction.reset_caret();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::Character(character),
                modifiers,
            } if self.interaction.is_focused()
                && modifiers.shortcut()
                && (*character == 'v' || *character == 'V') =>
            {
                if let Some(pasted) = system_clipboard_text()
                    && !pasted.is_empty()
                    && self
                        .interaction
                        .edit(|inner| Self::replace_selection(inner, &normalize_newlines(pasted)))
                {
                    self.synchronize();
                    self.interaction.reset_caret();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::Command { command, .. }
                if self.interaction.is_focused() && *command == commands::UNDO =>
            {
                if self.interaction.undo() {
                    self.synchronize();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::Command { command, .. }
                if self.interaction.is_focused() && *command == commands::REDO =>
            {
                if self.interaction.redo() {
                    self.synchronize();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::Command { command, .. }
                if self.interaction.is_focused() && *command == commands::COPY =>
            {
                let selected = {
                    let inner = self.interaction.inner.borrow();
                    selection_range(&inner).map(|range| inner.value[range].to_owned())
                };
                if let Some(selected) = selected {
                    let _ = set_system_clipboard_text(&selected);
                }
                EventResult::Consumed
            }
            ViewEvent::Command { command, .. }
                if self.interaction.is_focused() && *command == commands::CUT =>
            {
                let selected = {
                    let inner = self.interaction.inner.borrow();
                    selection_range(&inner).map(|range| inner.value[range].to_owned())
                };
                if let Some(selected) = selected
                    && set_system_clipboard_text(&selected)
                    && self
                        .interaction
                        .edit(|inner| Self::replace_selection(inner, ""))
                {
                    self.synchronize();
                    self.interaction.reset_caret();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::Command { command, .. }
                if self.interaction.is_focused() && *command == commands::PASTE =>
            {
                if let Some(pasted) = system_clipboard_text()
                    && !pasted.is_empty()
                    && self
                        .interaction
                        .edit(|inner| Self::replace_selection(inner, &normalize_newlines(pasted)))
                {
                    self.synchronize();
                    self.interaction.reset_caret();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::Command { command, .. }
                if self.interaction.is_focused() && *command == commands::SELECT_ALL =>
            {
                self.select_all();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::Command { command, .. }
                if self.interaction.is_focused() && *command == commands::DELETE =>
            {
                let changed = self.interaction.edit_with_kind(EditKind::Delete, |inner| {
                    if selection_range(inner).is_some() {
                        return Self::replace_selection(inner, "");
                    }
                    let next = next_boundary(&inner.value, inner.cursor);
                    if next == inner.cursor {
                        false
                    } else {
                        inner.value.replace_range(inner.cursor..next, "");
                        true
                    }
                });
                if changed {
                    self.synchronize();
                    self.interaction.reset_caret();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::Backspace if self.interaction.is_focused() => {
                let changed = self
                    .interaction
                    .input_method_action(InputMethodAction::Backspace)
                    || self.interaction.edit_with_kind(EditKind::Delete, |inner| {
                        if selection_range(inner).is_some() {
                            return Self::replace_selection(inner, "");
                        }
                        let previous = previous_boundary(&inner.value, inner.cursor);
                        if previous == inner.cursor {
                            false
                        } else {
                            inner.value.replace_range(previous..inner.cursor, "");
                            inner.cursor = previous;
                            true
                        }
                    });
                if changed {
                    self.synchronize();
                    self.interaction.reset_caret();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::Delete if self.interaction.is_focused() => {
                let changed = self.interaction.edit_with_kind(EditKind::Delete, |inner| {
                    if selection_range(inner).is_some() {
                        return Self::replace_selection(inner, "");
                    }
                    let next = next_boundary(&inner.value, inner.cursor);
                    if next == inner.cursor {
                        false
                    } else {
                        inner.value.replace_range(inner.cursor..next, "");
                        true
                    }
                });
                if changed {
                    self.synchronize();
                    self.interaction.reset_caret();
                    context.request_redraw_in(bounds);
                }
                EventResult::Consumed
            }
            ViewEvent::ArrowLeft | ViewEvent::SelectLeft if self.interaction.is_focused() => {
                self.commit_composition();
                self.move_horizontal(false, matches!(event, ViewEvent::SelectLeft));
                self.interaction.reset_caret();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::ArrowRight | ViewEvent::SelectRight if self.interaction.is_focused() => {
                self.commit_composition();
                self.move_horizontal(true, matches!(event, ViewEvent::SelectRight));
                self.interaction.reset_caret();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::ArrowUp,
                modifiers,
            } if self.interaction.is_focused() => {
                if !self
                    .interaction
                    .input_method_action(InputMethodAction::Next(-1))
                {
                    self.move_vertical(false, modifiers.shift());
                } else {
                    self.synchronize();
                }
                self.interaction.reset_caret();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::ArrowDown,
                modifiers,
            } if self.interaction.is_focused() => {
                if !self
                    .interaction
                    .input_method_action(InputMethodAction::Next(1))
                {
                    self.move_vertical(true, modifiers.shift());
                } else {
                    self.synchronize();
                }
                self.interaction.reset_caret();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::PageUp,
                modifiers,
            } if self.interaction.is_focused() => {
                if self
                    .interaction
                    .input_method_action(InputMethodAction::Page(-1))
                {
                    self.synchronize();
                } else {
                    let page = (bounds.size.height / self.event_line_height(context).max(1.0))
                        .floor()
                        .max(1.0) as isize;
                    self.move_vertical_by(-page, modifiers.shift());
                }
                self.interaction.reset_caret();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::KeyPressed {
                key: Key::PageDown,
                modifiers,
            } if self.interaction.is_focused() => {
                if self
                    .interaction
                    .input_method_action(InputMethodAction::Page(1))
                {
                    self.synchronize();
                } else {
                    let page = (bounds.size.height / self.event_line_height(context).max(1.0))
                        .floor()
                        .max(1.0) as isize;
                    self.move_vertical_by(page, modifiers.shift());
                }
                self.interaction.reset_caret();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::Home | ViewEvent::SelectHome if self.interaction.is_focused() => {
                self.commit_composition();
                self.move_line_edge(false, matches!(event, ViewEvent::SelectHome));
                self.interaction.reset_caret();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::End | ViewEvent::SelectEnd if self.interaction.is_focused() => {
                self.commit_composition();
                self.move_line_edge(true, matches!(event, ViewEvent::SelectEnd));
                self.interaction.reset_caret();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::SelectAll if self.interaction.is_focused() => {
                self.select_all();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            _ => EventResult::Ignored,
        }
    }
}

#[derive(Clone, Copy)]
struct EditorScrollbar {
    track: Rect,
    thumb: Rect,
    maximum_offset: f32,
}

#[derive(Clone, Copy, Default)]
struct EditorScrollbarGeometry {
    vertical: Option<EditorScrollbar>,
    horizontal: Option<EditorScrollbar>,
}

fn editor_scrollbar_geometry(
    viewport: Rect,
    document: Size,
    offset: Point,
    tokens: ScrollBarTokens,
) -> EditorScrollbarGeometry {
    let vertical_visible = document.height > viewport.size.height;
    let horizontal_visible = document.width > viewport.size.width;
    let thickness = tokens.thickness.max(0.0);
    let inset = tokens.inset.max(0.0);
    let length_inset = tokens.length_inset.max(0.0);
    if thickness <= 0.0 {
        return EditorScrollbarGeometry::default();
    }

    let vertical = vertical_visible.then(|| {
        let reserved_bottom = if horizontal_visible {
            thickness + inset
        } else {
            0.0
        };
        let track_length =
            (viewport.size.height - inset * 2.0 - length_inset * 2.0 - reserved_bottom).max(0.0);
        let track = Rect::new(
            viewport.origin.x + viewport.size.width - inset - thickness - tokens.horizontal_offset,
            viewport.origin.y + inset + length_inset,
            thickness,
            track_length,
        );
        let thumb_length = scrollbar_thumb_length(
            track_length,
            viewport.size.height,
            document.height,
            tokens.minimum_thumb_length,
        );
        let maximum_offset = (document.height - viewport.size.height).max(0.0);
        let progress = if maximum_offset > 0.0 {
            (offset.y / maximum_offset).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb = Rect::new(
            track.origin.x,
            track.origin.y + (track_length - thumb_length).max(0.0) * progress,
            thickness,
            thumb_length,
        );
        EditorScrollbar {
            track,
            thumb,
            maximum_offset,
        }
    });

    let horizontal = horizontal_visible.then(|| {
        let reserved_right = if vertical_visible {
            thickness + inset
        } else {
            0.0
        };
        let track_length = (viewport.size.width - inset * 2.0 - reserved_right).max(0.0);
        let track = Rect::new(
            viewport.origin.x + inset,
            viewport.origin.y + viewport.size.height - inset - thickness,
            track_length,
            thickness,
        );
        let thumb_length = scrollbar_thumb_length(
            track_length,
            viewport.size.width,
            document.width,
            tokens.minimum_thumb_length,
        );
        let maximum_offset = (document.width - viewport.size.width).max(0.0);
        let progress = if maximum_offset > 0.0 {
            (offset.x / maximum_offset).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb = Rect::new(
            track.origin.x + (track_length - thumb_length).max(0.0) * progress,
            track.origin.y,
            thumb_length,
            thickness,
        );
        EditorScrollbar {
            track,
            thumb,
            maximum_offset,
        }
    });

    EditorScrollbarGeometry {
        vertical,
        horizontal,
    }
}

fn scrollbar_thumb_length(track: f32, viewport: f32, document: f32, minimum: f32) -> f32 {
    if track <= 0.0 || document <= viewport || document <= 0.0 {
        return track.max(0.0);
    }
    (track * viewport / document).clamp(minimum.max(0.0).min(track), track)
}

fn scrollbar_offset(
    pointer: f32,
    grab: f32,
    track: Rect,
    thumb_length: f32,
    maximum_offset: f32,
) -> f32 {
    let track_start = if track.size.width > track.size.height {
        track.origin.x
    } else {
        track.origin.y
    };
    let track_length = if track.size.width > track.size.height {
        track.size.width
    } else {
        track.size.height
    };
    let travel = (track_length - thumb_length).max(0.0);
    if travel <= 0.0 || maximum_offset <= 0.0 {
        return 0.0;
    }
    ((pointer - track_start - grab) / travel).clamp(0.0, 1.0) * maximum_offset
}

fn paint_editor_scrollbars(
    viewport: Rect,
    document: Size,
    offset: Point,
    tokens: ScrollBarTokens,
    context: &mut PaintContext<'_>,
) {
    let geometry = editor_scrollbar_geometry(viewport, document, offset, tokens);
    for scrollbar in [geometry.vertical, geometry.horizontal]
        .into_iter()
        .flatten()
    {
        context.display_list.push(DrawCommand::FillRoundedRect {
            rect: scrollbar.track,
            radius: scrollbar.track.size.width.min(scrollbar.track.size.height) / 2.0,
            color: tokens.track_color,
        });
        context.display_list.push(DrawCommand::FillRoundedRect {
            rect: scrollbar.thumb,
            radius: scrollbar.thumb.size.width.min(scrollbar.thumb.size.height) / 2.0,
            color: tokens.thumb_color,
        });
    }
}

fn refresh_line_width_cache(
    inner: &mut TextEditorInteractionInner,
    monospaced: bool,
    line_height: f32,
    wrap_width: Option<f32>,
    mut measure: impl FnMut(String) -> f32,
) {
    let wrap_width = wrap_width.filter(|width| width.is_finite() && *width > 0.0);
    if inner.cached_layout_revision == Some(inner.revision)
        && inner.cached_layout_monospaced == monospaced
        && inner.cached_layout_line_height == line_height
        && inner.cached_layout_wrap_width == wrap_width
        && !inner.cached_line_ranges.is_empty()
        && !inner.cached_line_widths.is_empty()
    {
        return;
    }

    let value = &inner.value;
    let ranges = visual_line_ranges(value, wrap_width, &mut measure);
    inner.cached_line_widths = ranges
        .iter()
        .map(|range| measure(value[range.clone()].to_owned()))
        .collect();
    inner.cached_max_width = inner.cached_line_widths.iter().copied().fold(0., f32::max);
    inner.cached_line_ranges = ranges;
    inner.cached_layout_revision = Some(inner.revision);
    inner.cached_layout_monospaced = monospaced;
    inner.cached_layout_line_height = line_height;
    inner.cached_layout_wrap_width = wrap_width;
}

fn visual_line_ranges(
    value: &str,
    wrap_width: Option<f32>,
    measure: &mut impl FnMut(String) -> f32,
) -> Vec<Range<usize>> {
    let Some(wrap_width) = wrap_width else {
        return line_ranges(value);
    };
    let mut visual = Vec::new();
    for logical in line_ranges(value) {
        if logical.is_empty() {
            visual.push(logical);
            continue;
        }
        let line = &value[logical.clone()];
        let mut start = 0;
        while start < line.len() {
            let rest = &line[start..];
            let mut end = fitting_prefix(rest, wrap_width, measure);
            if end < rest.len() {
                if let Some((offset, space)) = rest[..end].char_indices().rev()
                    .find(|(_, ch)| ch.is_whitespace())
                {
                    end = offset + space.len_utf8();
                }
                end = rest.len() - rest[end..].trim_start().len();
            }
            visual.push(logical.start + start..logical.start + start + end);
            start += end;
        }
    }
    visual
}

// Bound measurements by the width of one visual row, even when a document
// has no newlines. Probe exponentially, then bisect only the last interval.
// The first character always fits so even a narrow viewport makes progress.
fn fitting_prefix(text: &str, width: f32, measure: &mut impl FnMut(String) -> f32) -> usize {
    let mut low = text.ceil_char_boundary(1);
    let mut high = text.ceil_char_boundary(128);
    while high > low {
        if measure(text[..high].to_owned()) <= width {
            low = high;
            high = text.ceil_char_boundary(high.saturating_mul(2));
        } else {
            break;
        }
    }
    while high > low {
        let mid = text.floor_char_boundary(low + (high - low) / 2)
            .max(text.ceil_char_boundary(low + 1));
        if mid == high {
            break;
        }
        if measure(text[..mid].to_owned()) <= width {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

fn normalize_newlines(value: String) -> String {
    if !value.contains('\r') {
        return value;
    }
    // Reuse the incoming allocation. Only ASCII bytes change, so all
    // multibyte sequences retain their original UTF-8 boundaries.
    let mut bytes = value.into_bytes();
    let mut previous_cr = false;
    bytes.retain_mut(|byte| {
        let skip = previous_cr && *byte == b'\n';
        previous_cr = *byte == b'\r';
        if previous_cr {
            *byte = b'\n';
        }
        !skip
    });
    String::from_utf8(bytes).expect("ASCII newline normalization preserves UTF-8")
}

fn update_statistics(inner: &mut TextEditorInteractionInner) {
    inner.line_count = inner.value.bytes().filter(|byte| *byte == b'\n').count() + 1;
    inner.character_count = inner.value.chars().count();
}

fn line_ranges(value: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for (index, character) in value.char_indices() {
        if character == '\n' {
            ranges.push(start..index);
            start = index + 1;
        }
    }
    ranges.push(start..value.len());
    ranges
}

fn selection_range(inner: &TextEditorInteractionInner) -> Option<Range<usize>> {
    let anchor = inner.selection_anchor?.min(inner.value.len());
    let cursor = inner.cursor.min(inner.value.len());
    (anchor != cursor).then_some(anchor.min(cursor)..anchor.max(cursor))
}

fn clamp_boundary(value: &str, index: usize) -> usize {
    let mut index = index.min(value.len());
    while index > 0 && !value.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn previous_boundary(value: &str, cursor: usize) -> usize {
    value[..clamp_boundary(value, cursor)]
        .char_indices()
        .next_back()
        .map(|(index, _)| index)
        .unwrap_or(0)
}

fn next_boundary(value: &str, cursor: usize) -> usize {
    let cursor = clamp_boundary(value, cursor);
    value[cursor..]
        .chars()
        .next()
        .map(|character| cursor + character.len_utf8())
        .unwrap_or(cursor)
}

fn line_at(cursor: usize, lines: &[Range<usize>]) -> usize {
    lines.partition_point(|range| range.start <= cursor).saturating_sub(1)
}

fn line_and_column(value: &str, cursor: usize, lines: &[Range<usize>]) -> (usize, usize) {
    let cursor = clamp_boundary(value, cursor);
    let line = line_at(cursor, lines);
    let column = value[lines[line].start..cursor].chars().count();
    (line, column)
}

fn index_for_column(value: &str, range: &Range<usize>, column: usize) -> usize {
    value[range.clone()]
        .char_indices()
        .nth(column)
        .map(|(index, _)| range.start + index)
        .unwrap_or(range.end)
}

fn caret_state(interaction: &TextEditorInteractionState, now: Instant) -> (bool, Instant) {
    let mut inner = interaction.inner.borrow_mut();
    let origin = *inner.caret_blink_origin.get_or_insert(now);
    let elapsed = now.saturating_duration_since(origin).as_millis();
    let interval = CARET_BLINK_INTERVAL.as_millis();
    let visible = (elapsed / interval).is_multiple_of(2);
    (
        visible,
        now + Duration::from_millis((interval - elapsed % interval) as u64),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_physical_tab_indents_a_focused_editor_once() {
        use crate::event::EventDispatcher;
        use crate::platform::{KeyModifiers, PlatformEvent};

        let state = TextEditorInteractionState::new();
        state.set_value("hello");
        state.set_selection(0..0);
        let editor = TextEditor::with_interaction(state.clone());
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let bounds = Rect::new(0.0, 0.0, 300.0, 100.0);
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        editor.handle_event(bounds, &ViewEvent::KeyboardFocusRequested { bounds: Some(bounds) }, &mut context);
        let mut dispatcher = EventDispatcher::new();
        let result = dispatcher.dispatch(&editor, bounds, &PlatformEvent::KeyPressed {
            key: Key::Tab,
            modifiers: KeyModifiers::default(),
        }, &mut context);
        assert!(result.is_consumed());
        assert_eq!(state.value(), "    hello");
        assert_eq!(state.selection(), 4..4);
    }

    #[test]
    fn compact_content_insets_share_paint_hit_testing_and_caret_geometry() {
        let state = TextEditorInteractionState::new();
        state.set_value("abc\ndef");
        state.set_selection(0..0);
        let field = TextEditor::with_interaction(state.clone()).content_padding(8.0);
        let theme = Theme::LIGHT;
        let bounds = Rect::new(20.0, 30.0, 300.0, 100.0);
        let mut text = crate::typography::TextMeasurer::new();
        let mut display = crate::draw_command::DisplayList::new();
        field.paint(
            bounds,
            &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text),
        );
        let caret = state.caret_bounds().unwrap();
        assert_eq!(caret.origin, Point::new(28.0, 38.0));
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        field.handle_event(
            bounds,
            &ViewEvent::PointerPressed {
                position: Point::new(29.0, 39.0),
                button: PointerButton::Primary,
            },
            &mut context,
        );
        assert_eq!(state.selection(), 0..0);
        state.set_selection(1..1);
        assert!(state.caret_bounds().is_none());
        field.paint(
            bounds,
            &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text),
        );
        assert!(state.caret_bounds().unwrap().origin.x > caret.origin.x);
        state.set_value("changed");
        assert!(state.caret_bounds().is_none());
    }

    #[test]
    fn invalid_content_padding_never_creates_non_finite_geometry() {
        let field = TextEditor::with_interaction(TextEditorInteractionState::new())
            .content_padding(f32::NAN);
        assert_eq!(field.padding(&Theme::LIGHT), 0.0);
        assert_eq!(
            TextEditor::with_interaction(TextEditorInteractionState::new()).padding(&Theme::LIGHT),
            Theme::LIGHT.spacing.large
        );
    }

    #[test]
    fn output_follows_without_focus_and_preserves_a_readers_scroll_and_selection() {
        let theme = Theme::LIGHT;
        let input = TextEditorInteractionState::new();
        input.set_value((0..100).map(|i| format!("line {i}\n")).collect::<String>());
        let editor = TextEditor::with_interaction(input.clone())
            .read_only(true)
            .follow_tail(true);
        let mut text = TextMeasurer::new();
        let bounds = Rect::new(0., 0., 300., 120.);
        let paint = |text: &mut TextMeasurer| {
            let mut list = crate::draw_command::DisplayList::new();
            editor.paint(
                bounds,
                &mut PaintContext::new(&mut list, &theme, &theme.typography, text),
            );
        };
        paint(&mut text);
        assert!(input.scroll_offset().y > 0.0);
        assert!(!input.is_focused());
        let bottom = input.scroll_offset().y;
        let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
        editor.handle_event(
            bounds,
            &ViewEvent::Scroll {
                position: Point::new(80., 60.),
                delta_x: 0.,
                delta_y: -80.,
            },
            &mut cx,
        );
        paint(&mut text);
        let reading = input.scroll_offset().y;
        assert!(reading < bottom);
        input.set_selection(0..4);
        let updated = format!("{}new output\n", input.value());
        input.synchronize_value(updated);
        paint(&mut text);
        assert_eq!(input.selection(), 0..4);
        assert_eq!(input.scroll_offset().y, reading);
    }

    use super::*;

    #[test]
    fn code_adornments_keep_native_text_selection_and_ime_state() {
        let theme = Theme::LIGHT;
        let input = TextEditorInteractionState::new();
        input.set_value("fn main() {\n    work();\n}");
        input.set_selection(16..20);
        let editor = TextEditor::with_interaction(input.clone())
            .monospaced(true)
            .highlight_current_line(true)
            .indent_guides(4);
        let bounds = Rect::new(0., 0., 400., 200.);
        let mut text = TextMeasurer::new();
        let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
        editor.handle_event(
            bounds,
            &ViewEvent::KeyboardFocusRequested {
                bounds: Some(bounds),
            },
            &mut cx,
        );
        let selected = input.selection();
        let mut display = crate::draw_command::DisplayList::new();
        editor.paint(
            bounds,
            &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text),
        );
        assert_eq!(input.selection(), selected);
        assert!(display.commands().iter().any(
            |c| matches!(c, DrawCommand::FillRect { color, .. } if *color == theme.colors.border)
        ));
        assert!(display.commands().iter().any(|c| matches!(c, DrawCommand::FillRect { color, .. } if *color == theme.colors.surface_subtle)));
        assert_eq!(input.value(), "fn main() {\n    work();\n}");
    }

    use crate::theme::Theme;
    use crate::typography::{TextMeasurer, Typography};

    #[test]
    fn read_only_pages_overlap_and_respect_padding() {
        let state = TextEditorInteractionState::new();
        state.set_value("line\n".repeat(32));
        state.inner.borrow_mut().focused = true;
        let editor = TextEditor::with_interaction(state.clone()).read_only(true).content_padding(12.);
        let theme = Theme::LIGHT;
        let typography = Typography::DEFAULT;
        let mut measure = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &typography, &mut measure);
        let line = editor.event_line_height(&context);
        let bounds = Rect::new(0., 0., 400., 24. + 5.5 * line);
        for (key, rows) in [(Key::PageDown, 4.), (Key::PageUp, 0.), (Key::ArrowUp, 0.)] {
            let event = ViewEvent::KeyPressed { key, modifiers: Default::default() };
            assert!(editor.handle_event(bounds, &event, &mut context).is_consumed());
            assert_eq!(state.scroll_offset().y, rows * line);
        }
    }

    #[test]
    fn read_only_blocks_input_and_edit_commands_but_keeps_selection() {
        let state = TextEditorInteractionState::new();
        state.set_value("one two");
        state.inner.borrow_mut().focused = true;
        let editor = TextEditor::with_interaction(state.clone()).read_only(true);
        let theme = Theme::LIGHT;
        let typography = Typography::DEFAULT;
        let mut measure = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &typography, &mut measure);
        let bounds = Rect::new(0., 0., 400., 200.);
        editor.handle_event(bounds, &ViewEvent::SelectAll, &mut context);
        assert_eq!(selection_range(&state.inner.borrow()), Some(0..7));
        let tab = ViewEvent::KeyPressed {
            key: Key::Tab,
            modifiers: Default::default(),
        };
        assert!(!editor.handle_event(bounds, &tab, &mut context).is_consumed());
        assert_eq!(state.value(), "one two");
        assert_eq!(state.selection(), 0..7);
        for event in [
            ViewEvent::TextInput {
                text: "changed".into(),
            },
            ViewEvent::Backspace,
            ViewEvent::Delete,
            ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: Default::default(),
            },
            ViewEvent::KeyPressed {
                key: Key::Space,
                modifiers: Default::default(),
            },
        ] {
            assert!(
                editor
                    .handle_event(bounds, &event, &mut context)
                    .is_consumed()
            );
            assert_eq!(state.value(), "one two");
        }
        for command in [
            commands::CUT,
            commands::PASTE,
            commands::DELETE,
            commands::UNDO,
            commands::REDO,
        ] {
            editor.handle_event(
                bounds,
                &ViewEvent::Command {
                    command,
                    target: None,
                },
                &mut context,
            );
            assert_eq!(state.value(), "one two");
        }
        editor.handle_event(bounds, &ViewEvent::ArrowLeft, &mut context);
        assert_eq!(state.value(), "one two");
        assert!(selection_range(&state.inner.borrow()).is_none());
    }

    #[test]
    fn line_navigation_uses_character_columns() {
        let value = "abc\n日本語\nx";
        let lines = line_ranges(value);
        assert_eq!(line_and_column(value, 2, &lines), (0, 2));
        assert_eq!(index_for_column(value, &lines[1], 2), 10);
        assert_eq!(index_for_column(value, &lines[2], 8), value.len());
    }

    #[test]
    fn visual_lines_wrap_at_character_boundaries_and_prefer_whitespace() {
        let mut measure = |value: String| value.chars().count() as f32 * 10.0;
        let ranges = visual_line_ranges("alpha beta", Some(60.0), &mut measure);
        let lines: Vec<&str> = ranges
            .iter()
            .map(|range| &"alpha beta"[range.clone()])
            .collect();
        assert_eq!(lines, ["alpha ", "beta"]);

        let mut measure = |value: String| value.chars().count() as f32 * 10.0;
        let ranges = visual_line_ranges("日本語文", Some(20.0), &mut measure);
        let lines: Vec<&str> = ranges
            .iter()
            .map(|range| &"日本語文"[range.clone()])
            .collect();
        assert_eq!(lines, ["日本", "語文"]);
    }

    #[test]
    fn layout_tracks_same_length_edits_and_history_without_copying_text() {
        let state = TextEditorInteractionState::new();
        let check = |expected: &[Range<usize>]| {
            let mut inner = state.inner.borrow_mut();
            refresh_line_width_cache(&mut inner, false, 16., None, |s| s.len() as f32);
            assert_eq!(inner.cached_line_ranges, expected);
            refresh_line_width_cache(&mut inner, false, 16., None, |_| panic!("cache miss"));
        };
        state.set_value("a\nb");
        check(&[0..1, 2..3]);
        state.set_selection(1..2);
        assert!(state.edit(|inner| TextEditor::replace_selection(inner, "x")));
        check(&[0..3]);
        let address = state.with_value(str::as_ptr);
        assert!(state.undo());
        check(&[0..1, 2..3]);
        assert!(state.redo());
        check(&[0..3]);
        assert_eq!(state.with_value(str::as_ptr), address);
        state.synchronize_value("ab\n");
        check(&[0..2, 3..3]);
    }

    #[test]
    fn navigation_after_replacement_does_not_use_old_wrap_offsets() {
        let state = TextEditorInteractionState::new();
        let editor = TextEditor::with_interaction(state.clone()).line_wrap(true);
        state.set_value("abcdefghijklmnop");
        refresh_line_width_cache(&mut state.inner.borrow_mut(), false, 16., Some(4.), |s| s.len() as f32);
        state.set_value("あ");
        editor.move_vertical(true, false);
        assert_eq!(state.inner.borrow().cursor, "あ".len());
        editor.move_line_edge(false, false);
        assert_eq!(state.inner.borrow().cursor, 0);
    }

    #[test]
    fn wrapping_mixed_width_codepoints_matches_character_boundaries() {
        let text = "xあ🦀é".repeat(90);
        for width in [1, 2, 3, 4, 5, 7, 20, 51, 52, 127, 257, 359, 360, 400] {
            let rows = visual_line_ranges(&text, Some(width as f32), &mut |s| s.chars().count() as f32);
            assert_eq!(rows.len(), 360usize.div_ceil(width));
            for (i, row) in rows.iter().enumerate() {
                assert_eq!(text[row.clone()].chars().count(), width.min(360 - i * width));
            }
        }
    }

    #[test]
    fn wrapping_a_long_line_limits_the_total_text_measured() {
        let text = "a日".repeat(8192);
        let mut measured = 0;
        let rows = visual_line_ranges(&text, Some(64.), &mut |s| {
            measured += s.len();
            s.chars().count() as f32
        });
        assert_eq!(rows.len(), 256);
        assert!(rows.iter().all(|r| text[r.clone()].chars().count() == 64));
        assert!(measured < 20 * text.len(), "measured {measured} bytes");
    }

    #[test]
    fn cursor_at_soft_wrap_boundary_uses_the_continuation_line() {
        let value = "abcdef";
        let lines = vec![0..3, 3..6];
        assert_eq!(line_and_column(value, 3, &lines), (1, 0));
    }

    #[test]
    fn undo_and_redo_restore_document_and_cursor() {
        let state = TextEditorInteractionState::new();
        state.set_value("one");
        assert!(state.edit(|inner| TextEditor::replace_selection(inner, " two")));
        assert_eq!(state.value(), "one two");
        assert!(state.undo());
        assert_eq!(state.value(), "one");
        assert!(state.redo());
        assert_eq!(state.value(), "one two");
    }

    #[test]
    fn normalization_reuses_the_original_document_buffer() {
        let source = "あ\r\r\n🦀\r\n\n".repeat(8192);
        let allocation = source.as_ptr();
        let normalized = normalize_newlines(source);
        assert_eq!(normalized.as_ptr(), allocation);
        assert_eq!(normalized, "あ\n\n🦀\n\n".repeat(8192));
    }

    #[test]
    fn normalizes_platform_newlines() {
        assert_eq!(normalize_newlines("a\r\nb\rc".into()), "a\nb\nc");
        assert_eq!(normalize_newlines("\r\r\n日本語\r".into()), "\n\n日本語\n");
        let lf = String::from("one\ntwo");
        let original = lf.as_ptr();
        let normalized = normalize_newlines(lf);
        assert_eq!(normalized.as_ptr(), original);
    }

    #[test]
    fn adjacent_typing_is_one_undo_group() {
        let state = TextEditorInteractionState::new();
        state.set_value("");
        assert!(state.edit_with_kind(EditKind::Insert, |inner| {
            TextEditor::replace_selection(inner, "a")
        }));
        assert!(state.edit_with_kind(EditKind::Insert, |inner| {
            TextEditor::replace_selection(inner, "b")
        }));
        assert_eq!(state.value(), "ab");
        assert!(state.undo());
        assert_eq!(state.value(), "");
    }

    #[test]
    fn reading_text_borrows_the_normalized_document_without_changing_selection() {
        let state = TextEditorInteractionState::new();
        state.set_value("文\r\nabc");
        state.set_selection(4..7);
        let revision = state.revision();
        state.with_value(|text| {
            assert_eq!(text, "文\nabc");
            assert_eq!(text.as_ptr(), state.inner.borrow().value.as_ptr());
        });
        assert_eq!(state.selection(), 4..7);
        assert_eq!(state.revision(), revision);
    }

    #[test]
    fn statistics_track_unicode_edits() {
        let state = TextEditorInteractionState::new();
        state.set_value("mochi\n餅");
        assert_eq!(state.statistics(), (2, 7));
        assert!(state.edit(|inner| TextEditor::replace_selection(inner, "!")));
        assert_eq!(state.statistics(), (2, 8));
    }

    #[test]
    fn backwards_search_wraps_and_count_preserves_selection() {
        let state = TextEditorInteractionState::new();
        state.set_value("春春と春");
        assert_eq!(state.find_match("春", true, true), Some((3, 3)));
        assert_eq!(state.find_match("春", true, false), Some((2, 3)));
        assert_eq!(state.match_count("春"), 3);
        assert_eq!(state.match_count(""), 0);
        assert_eq!(state.selection(), 3..6);
        assert_eq!(state.find_match("春", true, false), Some((1, 3)));
        assert_eq!(state.find_match("春", true, false), Some((3, 3)));
    }

    #[test]
    fn find_wraps_and_selects_each_match() {
        let state = TextEditorInteractionState::new();
        state.set_value("one two one");
        assert_eq!(state.find_match("one", false, true), Some((1, 2)));
        assert_eq!(state.find_match("one", false, false), Some((2, 2)));
        assert_eq!(state.find_match("one", false, false), Some((1, 2)));
        assert_eq!(state.find_match("missing", false, true), None);
    }

    #[test]
    fn editor_scrollbar_reaches_document_end() {
        let viewport = Rect::new(10.0, 20.0, 200.0, 100.0);
        let document = Size::new(200.0, 300.0);
        let tokens = crate::theme::Theme::DEFAULT.scrollbar;
        let geometry =
            editor_scrollbar_geometry(viewport, document, Point::new(0.0, 200.0), tokens);
        let vertical = geometry.vertical.expect("vertical scrollbar");
        assert_eq!(vertical.maximum_offset, 200.0);
        assert_eq!(
            vertical.thumb.origin.y + vertical.thumb.size.height,
            vertical.track.origin.y + vertical.track.size.height,
        );
    }

    #[test]
    fn composition_commit_updates_document_and_notifies_once() {
        for event in [
            ViewEvent::FocusChanged { focused: false },
            ViewEvent::KeyboardFocusRequested { bounds: None },
            ViewEvent::ArrowLeft,
            ViewEvent::KeyPressed { key: Key::CapsLock, modifiers: Default::default() },
        ] {
            let state = TextEditorInteractionState::new();
            state.set_value("本");
            state.focus();
            state.inner.borrow_mut().input_method.enabled_override = Some(true);
            assert!(state.input_method_text("n"));
            let revision = state.revision();
            let changes = Rc::new(RefCell::new(Vec::new()));
            let calls = changes.clone();
            let editor = TextEditor::with_interaction(state.clone())
                .on_change(move |text| calls.borrow_mut().push(text.to_owned()));
            let mut measurer = TextMeasurer::new();
            let mut cx = EventContext::new(&Theme::DEFAULT, &Typography::DEFAULT, &mut measurer);
            let bounds = Rect::new(0., 0., 320., 200.);
            editor.handle_event(bounds, &event, &mut cx);
            editor.handle_event(bounds, &ViewEvent::FocusChanged { focused: false }, &mut cx);
            assert_eq!(state.value(), "本ん");
            assert_eq!(state.revision(), revision + 1);
            assert_eq!(&*changes.borrow(), &["本ん"]);
            assert!(state.undo());
            assert_eq!(state.value(), "本");
        }
    }

    #[test]
    fn cancelled_composition_leaves_no_empty_undo_step() {
        let state = TextEditorInteractionState::new();
        state.set_value("元");
        state.inner.borrow_mut().input_method.enabled_override = Some(true);
        assert!(state.input_method_text("n"));
        assert!(state.input_method_action(InputMethodAction::Cancel));
        assert_eq!(state.value(), "元");
        assert!(!state.can_undo());
    }

    #[test]
    fn slow_composition_does_not_leave_preedit_in_undo_history() {
        let state = TextEditorInteractionState::new();
        state.set_value("");
        state.inner.borrow_mut().input_method.enabled_override = Some(false);
        assert!(state.input_method_text("x"));
        state.inner.borrow_mut().input_method.enabled_override = Some(true);
        assert!(state.input_method_text("a"));
        state.inner.borrow_mut().last_edit_at = None; // pause before next key
        assert!(state.input_method_text("n"));
        state.inner.borrow_mut().last_edit_at = None; // pause before focus change
        assert!(state.input_method_action(InputMethodAction::CommitForNavigation));
        assert_eq!(state.value(), "xあん");
        state.inner.borrow_mut().input_method.enabled_override = Some(false);
        assert!(state.input_method_text("y"));
        assert!(state.undo());
        assert_eq!(state.value(), "xあん");
        assert!(state.undo());
        assert_eq!(state.value(), "x");
        assert!(state.redo());
        assert_eq!(state.value(), "xあん");
    }

    #[test]
    fn composition_and_following_literal_form_one_edit() {
        let state = TextEditorInteractionState::new();
        state.set_value("文");
        state.inner.borrow_mut().input_method.enabled_override = Some(true);
        assert!(state.input_method_text("n"));
        let revision = state.revision();
        assert!(state.input_method_text("字"));
        assert_eq!(state.value(), "文ん字");
        assert_eq!(state.revision(), revision + 1);
        assert!(state.undo());
        assert_eq!(state.value(), "文");
    }

    #[test]
    fn composition_cannot_overwrite_replaced_or_undone_text() {
        for undo in [false, true] {
            let state = TextEditorInteractionState::new();
            state.set_value("text");
            state.inner.borrow_mut().input_method.enabled_override = Some(true);
            assert!(state.input_method_text("n"));
            if undo {
                assert!(state.undo());
            } else {
                state.set_value("a");
            }
            assert!(state.inner.borrow().input_method.marked_range().is_none());
        }
    }

    #[test]
    fn positive_wheel_delta_scrolls_document_forward() {
        let state = TextEditorInteractionState::new();
        state.set_value("line\n".repeat(100));
        let editor = TextEditor::with_interaction(state.clone());
        let mut measurer = TextMeasurer::new();
        let mut context = EventContext::new(&Theme::DEFAULT, &Typography::DEFAULT, &mut measurer);
        let result = editor.handle_event(
            Rect::new(0.0, 0.0, 320.0, 200.0),
            &ViewEvent::Scroll {
                position: Point::new(40.0, 40.0),
                delta_x: 0.0,
                delta_y: 48.0,
            },
            &mut context,
        );

        assert_eq!(result, EventResult::Consumed);
        assert_eq!(state.inner.borrow().scroll_y, 48.0);
    }

    #[test]
    fn losing_window_focus_clears_the_caret_and_requests_repaint() {
        let state = TextEditorInteractionState::new();
        state.focus();
        let editor = TextEditor::with_interaction(state.clone());
        let bounds = Rect::new(0.0, 0.0, 320.0, 200.0);
        let mut measurer = TextMeasurer::new();
        let mut context = EventContext::new(&Theme::DEFAULT, &Typography::DEFAULT, &mut measurer);

        let result = editor.handle_event(
            bounds,
            &ViewEvent::FocusChanged { focused: false },
            &mut context,
        );

        assert_eq!(result, EventResult::Ignored);
        assert!(!state.is_focused());
        assert_eq!(
            context.redraw_request(),
            crate::event::RedrawRequest::Region(bounds)
        );
    }
}

#[cfg(test)]
mod external_document_tests {
    use super::*;
    #[test]
    fn synchronized_changes_preserve_focus_and_translate_selection() {
        let state = TextEditorInteractionState::new();
        state.set_value("a😀b");
        state.set_selection(5..6);
        state.focus();
        state.synchronize_value("prefix a😀b");
        assert_eq!(state.selection(), 12..13);
        assert!(state.is_focused());
        let revision = state.revision();
        state.synchronize_value("prefix a😀b");
        assert_eq!(state.revision(), revision);
        state.synchronize_value("x");
        assert_eq!(state.selection(), 1..1);
    }
    #[test]
    fn invalid_selection_rounds_to_unicode_boundary() {
        let state = TextEditorInteractionState::new();
        state.set_value("😀");
        state.set_selection(2..3);
        assert_eq!(state.selection(), 0..0);
    }
}
