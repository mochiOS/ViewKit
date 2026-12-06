use crate::geometry::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessibilityRole {
    Button,
    Checkbox,
    ComboBox,
    Dialog,
    Group,
    List,
    ListItem,
    Menu,
    MenuItem,
    Navigation,
    Image,
    ProgressIndicator,
    RadioGroup,
    RadioButton,
    Slider,
    Switch,
    Tab,
    TabList,
    TextField,
    SpinButton,
    StaticText,
    Status,
    Separator,
    Table,
    TableColumnHeader,
    Toolbar,
    Tooltip,
    Tree,
    TreeItem,
}

/// Stable identity used to preserve focus across ordinary tree rebuilds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccessibilityIdentity {
    /// Application-keyed component and its local accessibility element.
    Component {
        /// Stable ComponentInstanceId value supplied by the application.
        id: u64,
        /// Element index within that component; zero identifies its root.
        element: u64,
    },
    /// Identity of a retained standard InteractionState, allocated by ViewKit.
    Interaction(u64),
}
pub(crate) fn next_interaction_identity() -> AccessibilityIdentity {
    static NEXT: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(1);
    AccessibilityIdentity::Interaction(NEXT.fetch_add(1, core::sync::atomic::Ordering::Relaxed))
}

/// Position in a tree and the expansion state of a parent row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeItemSemantics {
    /// Root items are at level 1. Their children are at level 2.
    pub level: usize,
    /// Leaf items have no expansion state.
    pub expanded: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccessibilityNode {
    /// Stable component identity for preserving focus across layout changes.
    pub identity: Option<AccessibilityIdentity>,
    pub role: AccessibilityRole,
    pub bounds: Rect,
    pub label: Option<String>,
    pub value: Option<String>,
    pub numeric_value: Option<f32>,
    pub numeric_minimum: Option<f32>,
    pub numeric_maximum: Option<f32>,
    pub enabled: bool,
    pub focusable: bool,
    pub focused: bool,
    pub selected: bool,
    pub checked: Option<bool>,
    pub invalid: bool,
    /// Hierarchical metadata for a tree item.
    pub tree_item: Option<TreeItemSemantics>,
    /// Restricts sequential keyboard focus to focusable nodes painted after
    /// this node until the scope disappears. Dialogs and popup surfaces use
    /// this to keep focus from escaping into obscured content.
    pub focus_scope: bool,
}

impl AccessibilityNode {
    pub const fn new(role: AccessibilityRole, bounds: Rect) -> Self {
        Self {
            identity: None,
            role,
            bounds,
            label: None,
            value: None,
            numeric_value: None,
            numeric_minimum: None,
            numeric_maximum: None,
            enabled: true,
            focusable: false,
            focused: false,
            selected: false,
            checked: None,
            invalid: false,
            tree_item: None,
            focus_scope: false,
        }
    }
}

impl Default for AccessibilityIdentity {
    fn default() -> Self {
        next_interaction_identity()
    }
}

#[cfg(any(test, target_os = "mochios"))]
pub(crate) fn native_focus<'a>(
    nodes: &[AccessibilityNode],
    label_bytes: &'a mut [u8; mochios_viewkit_gpu_protocol::accessibility_focus::LABEL_LIMIT],
) -> Option<mochios_viewkit_gpu_protocol::accessibility_focus::Focus<'a>> {
    use mochios_viewkit_gpu_protocol::accessibility_focus as wire;

    let scope = nodes
        .iter()
        .rposition(|node| node.focus_scope)
        .map_or(0, |index| index + 1);
    let node = nodes[scope..]
        .iter()
        .find(|node| node.focused && node.focusable && node.enabled && !node.bounds.is_empty())?;
    let role = match node.role {
        AccessibilityRole::Button => wire::Role::Button,
        AccessibilityRole::Checkbox => wire::Role::Checkbox,
        AccessibilityRole::ComboBox => wire::Role::ComboBox,
        AccessibilityRole::MenuItem => wire::Role::MenuItem,
        AccessibilityRole::ListItem => wire::Role::ListItem,
        AccessibilityRole::RadioButton => wire::Role::RadioButton,
        AccessibilityRole::Slider => wire::Role::Slider,
        AccessibilityRole::Switch => wire::Role::Switch,
        AccessibilityRole::Tab => wire::Role::Tab,
        AccessibilityRole::TextField => wire::Role::TextField,
        AccessibilityRole::SpinButton => wire::Role::SpinButton,
        AccessibilityRole::TreeItem => wire::Role::TreeItem,
        AccessibilityRole::Separator => wire::Role::Separator,
        _ => wire::Role::Control,
    };
    let mut flags = wire::ENABLED
        | u8::from(node.selected) * wire::SELECTED
        | u8::from(node.invalid) * wire::INVALID;
    if let Some(checked) = node.checked {
        flags |= wire::CHECKABLE | u8::from(checked) * wire::CHECKED;
    }
    if let Some(expanded) = node.tree_item.and_then(|item| item.expanded) {
        flags |= wire::EXPANDABLE | u8::from(expanded) * wire::EXPANDED;
    }

    // Editable values stay local. An editor's value can contain text
    // that belongs to the user, including values that are not visibly masked.
    let mut used = 0;
    let mut encoded = [0; 4];
    for ch in node.label.as_deref().unwrap_or("").trim().chars() {
        let ch = if ch.is_control() { ' ' } else { ch };
        let scalar = ch.encode_utf8(&mut encoded).as_bytes();
        if used + scalar.len() > label_bytes.len() {
            break;
        }
        label_bytes[used..used + scalar.len()].copy_from_slice(scalar);
        used += scalar.len();
    }
    let label = core::str::from_utf8(&label_bytes[..used]).ok()?.trim();
    let range = match (role, node.numeric_minimum, node.numeric_maximum, node.numeric_value) {
        (wire::Role::Slider | wire::Role::Separator, Some(min), Some(max), Some(value)) => {
            wire::NumericRange::new(min, max, value)
        }
        _ => None,
    };
    Some(wire::Focus { role, flags, label, range })
}

#[cfg(test)]
mod native_focus_tests {
    use super::*;
    use mochios_viewkit_gpu_protocol::accessibility_focus as wire;

    fn node(role: AccessibilityRole, label: &str) -> AccessibilityNode {
        let mut node = AccessibilityNode::new(role, Rect::new(0.0, 0.0, 40.0, 40.0));
        node.focusable = true;
        node.focused = true;
        node.label = Some(label.into());
        node
    }

    #[test]
    fn native_focus_reports_the_active_scope_and_never_exports_the_editor_value() {
        let background = node(AccessibilityRole::Button, "Open file");
        let mut dialog = AccessibilityNode::new(AccessibilityRole::Dialog, background.bounds);
        dialog.focus_scope = true;
        let mut field = node(AccessibilityRole::TextField, "ファイル名\n検索");
        field.value = Some("private notes".into());
        field.numeric_value = Some(123.0);
        field.numeric_minimum = Some(0.0);
        field.numeric_maximum = Some(200.0);
        field.invalid = true;
        let mut label = [0; wire::LABEL_LIMIT];
        let focus = native_focus(&[background.clone(), dialog.clone(), field], &mut label).unwrap();
        assert_eq!(focus.role, wire::Role::TextField);
        assert_eq!(focus.label, "ファイル名 検索");
        assert_eq!(focus.flags, wire::ENABLED | wire::INVALID);
        assert_eq!(focus.range, None);
        let encoded = wire::Packet::publish(1, Some(focus)).unwrap();
        assert!(
            !encoded
                .as_bytes()
                .windows(b"private notes".len())
                .any(|part| part == b"private notes")
        );
        assert!(native_focus(&[background, dialog], &mut label).is_none());
    }

    #[test]
    fn native_focus_reports_numeric_controls_without_exporting_editable_values() {
        for (role, expected) in [(AccessibilityRole::Slider, wire::Role::Slider),
                                 (AccessibilityRole::Separator, wire::Role::Separator)] {
            let mut control = node(role, "サイドバー");
            control.numeric_minimum = Some(160.0);
            control.numeric_maximum = Some(380.0);
            control.numeric_value = Some(240.5);
            let mut label = [0; wire::LABEL_LIMIT];
            let focus = native_focus(&[control.clone()], &mut label).unwrap();
            assert_eq!(focus.role, expected);
            assert_eq!(focus.range, wire::NumericRange::new(160.0, 380.0, 240.5));
            control.numeric_value = Some(f32::NAN);
            assert_eq!(native_focus(&[control], &mut label).unwrap().range, None);
        }
    }

    #[test]
    fn native_focus_preserves_complete_characters_and_tree_selection() {
        let long = "検".repeat(wire::LABEL_LIMIT);
        let mut item = node(AccessibilityRole::TreeItem, &long);
        item.selected = true;
        item.tree_item = Some(TreeItemSemantics {
            level: 2,
            expanded: Some(true),
        });
        let mut label = [0; wire::LABEL_LIMIT];
        let focus = native_focus(&[item], &mut label).unwrap();
        assert_eq!(focus.label.chars().count(), wire::LABEL_LIMIT / "検".len());
        assert_eq!(
            focus.flags,
            wire::ENABLED | wire::SELECTED | wire::EXPANDABLE | wire::EXPANDED
        );
    }
}
