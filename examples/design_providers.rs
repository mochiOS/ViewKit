use viewkit::prelude::*;

struct DesignProviders {
    buttons: State<usize>,
    symbols: State<usize>,
    appearance: State<usize>,
    last_action: State<&'static str>,
}

impl App for DesignProviders {
    type Body = Box<dyn View>;

    fn new() -> Self {
        Self {
            buttons: State::new(initial_choice("VIEWKIT_PREVIEW_BUTTONS", "material")),
            symbols: State::new(initial_choice("VIEWKIT_PREVIEW_SYMBOLS", "material")),
            appearance: State::new(initial_choice("VIEWKIT_PREVIEW_APPEARANCE", "dark")),
            last_action: State::new("未操作"),
        }
    }

    fn window(&self) -> WindowOptions {
        WindowOptions::new("ViewKit Design Providers").size(640.0, 360.0)
    }

    fn theme(&self) -> Option<Theme> {
        let base = if self.appearance.get() == 1 {
            Theme::DARK
        } else {
            Theme::LIGHT
        };
        let buttons = if self.buttons.get() == 1 {
            ButtonDesign::Material3Expressive
        } else {
            ButtonDesign::Omochi
        };
        let symbols = if self.symbols.get() == 1 {
            SymbolSet::MaterialSymbols
        } else {
            SymbolSet::VkSymbols
        };
        Some(base.with_button_design(buttons).with_symbols(symbols))
    }

    fn body(&self, _context: &ViewContext) -> Self::Body {
        let action = |title, symbol, style| {
            let last = self.last_action.clone();
            Button::new(title)
                .size(ButtonSize::Medium)
                .style(style)
                .leading_symbol(symbol)
                .on_click(move || last.set(title))
        };
        Box::new(
            Padding::all(24.0).content(
                VStack::new()
                    .alignment(StackAlignment::Start)
                    .gap(StackGap::Medium)
                    .child(Text::styled("デザインプロバイダー", TextRole::TitleMedium))
                    .child(
                        SegmentedControl::new(self.buttons.binding())
                            .item(0, "omochi")
                            .item(1, "Material 3 Expressive")
                            .accessibility_label("ボタンの外観")
                            .width(336.0),
                    )
                    .child(
                        SegmentedControl::new(self.symbols.binding())
                            .item(0, "VK Symbols")
                            .item(1, "Material Symbols")
                            .accessibility_label("シンボルの種類")
                            .width(336.0),
                    )
                    .child(
                        SegmentedControl::new(self.appearance.binding())
                            .item(0, "ライト")
                            .item(1, "ダーク")
                            .accessibility_label("配色")
                            .width(336.0),
                    )
                    .child(Divider::new())
                    .child(
                        HStack::new()
                            .gap(StackGap::Small)
                            .child(action("戻る", SymbolName::ArrowLeft, ButtonStyle::Standard))
                            .child(action("検索", SymbolName::Search, ButtonStyle::Primary))
                            .child(action("その他", SymbolName::ChevronDown, ButtonStyle::Ghost)),
                    )
                    .child(Text::metadata(format!(
                        "直前の操作　{}",
                        self.last_action.get()
                    ))),
            ),
        )
    }
}

fn initial_choice(key: &str, selected: &str) -> usize {
    usize::from(std::env::var(key).is_ok_and(|value| value == selected))
}

fn main() -> Result<(), ViewKitError> {
    run::<DesignProviders>()
}
