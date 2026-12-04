use std::collections::BTreeSet;
use viewkit::prelude::*;

struct DesignProviders {
    design: State<usize>,
    symbols: State<usize>,
    appearance: State<usize>,
    last_action: State<&'static str>,
    export: SplitButton,
    filters: ConnectedButtonGroup,
}

impl App for DesignProviders {
    type Body = Box<dyn View>;

    fn new() -> Self {
        let last_action = State::new("未操作");
        let save = last_action.clone();
        let save_copy = last_action.clone();
        Self {
            design: State::new(initial_choice("VIEWKIT_PREVIEW_DESIGN", "material")),
            symbols: State::new(initial_choice("VIEWKIT_PREVIEW_SYMBOLS", "material")),
            appearance: State::new(initial_choice("VIEWKIT_PREVIEW_APPEARANCE", "dark")),
            last_action,
            filters: ConnectedButtonGroup::new("検証の対象", State::new(BTreeSet::from([0, 2])).binding())
                .item(0, "ビルド", true)
                .item(1, "アクセシビリティ", true)
                .item(2, "入力", true)
                .item(3, "実機検証", false),
            export: SplitButton::new("書き出す", "書き出しオプション")
                .on_click(move || save.set("書き出す"))
                .option("コピーを書き出す", move || {
                    save_copy.set("コピーを書き出す")
                }),
        }
    }

    fn window(&self) -> WindowOptions {
        WindowOptions::new("ViewKit Design Providers").size(640.0, 610.0)
    }

    fn theme(&self) -> Option<Theme> {
        let design = if self.design.get() == 1 {
            DesignSystem::Material3Expressive
        } else {
            DesignSystem::Omochi
        };
        let symbols = if self.symbols.get() == 1 {
            SymbolSet::MaterialSymbols
        } else {
            SymbolSet::VkSymbols
        };
        Some(
            design
                .theme(self.appearance.get() == 1)
                .with_symbols(symbols),
        )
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
                        SegmentedControl::new(self.design.binding())
                            .item(0, "omochi")
                            .item(1, "Material 3 Expressive")
                            .accessibility_label("デザインシステム")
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
                    .child(self.filters.clone().width(332.0))
                    .child(
                        HStack::new()
                            .gap(StackGap::Small)
                            .child(action("戻る", SymbolName::ArrowLeft, ButtonStyle::Standard))
                            .child(action("検索", SymbolName::Search, ButtonStyle::Primary))
                            .child(self.export.clone()),
                    )
                    .child(ProgressBar::new(0.42).wavy().accessibility_label("書き出しの進捗"))
                    .child(
                        HStack::new()
                            .gap(StackGap::Small)
                            .child(ProgressBar::new(0.42).circular().accessibility_label("書き出しの進捗"))
                            .child(Text::metadata("書き出し 42%"))
                            .child(ProgressBar::indeterminate().circular().accessibility_label("接続を確認中"))
                            .child(Text::metadata("接続を確認中")),
                    )
                    .child(
                        HStack::new()
                            .gap(StackGap::Small)
                            .child(ProgressBar::new(0.42).circular().wavy().accessibility_label("同期の進捗"))
                            .child(Text::metadata("同期 42%"))
                            .child(ProgressBar::indeterminate().circular().wavy().accessibility_label("更新を確認中"))
                            .child(Text::metadata("更新を確認中")),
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
