//! 標準的なカードコンポーネントを定義

use crate::draw_command::DrawCommand;
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::theme::{CardSurfaceTokens, CornerRadius, ShadowStyle};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::background::EmptyView;
use super::{BorderStyle, Rectangle, RectangleColor};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardStyle {
    #[default]
    Filled,
    Elevated,
    Outlined,
}

pub struct Card<Content = EmptyView> {
    content: Content,
    style: CardStyle,
    color: Option<RectangleColor>,
    radius: Option<CornerRadius>,
    shadow: Option<ShadowStyle>,
    border: Option<BorderStyle>,
    compact: bool,
}

impl Card<EmptyView> {
    pub const fn new() -> Self {
        Self {
            content: EmptyView,
            style: CardStyle::Filled,
            color: None,
            radius: None,
            shadow: None,
            border: None,
            compact: false,
        }
    }
}

impl Default for Card<EmptyView> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Content> Card<Content> {
    pub fn content<NewContent>(self, content: NewContent) -> Card<NewContent>
    where
        NewContent: View,
    {
        Card {
            content,
            style: self.style,
            color: self.color,
            radius: self.radius,
            shadow: self.shadow,
            border: self.border,
            compact: self.compact,
        }
    }

    pub fn style(mut self, style: CardStyle) -> Self {
        self.style = style;
        self
    }

    pub fn color(mut self, color: RectangleColor) -> Self {
        self.color = Some(color);
        self
    }

    pub fn radius(mut self, radius: CornerRadius) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn shadow(mut self, shadow: ShadowStyle) -> Self {
        self.shadow = Some(shadow);
        self
    }

    pub fn border(mut self, border: BorderStyle) -> Self {
        self.border = Some(border);
        self
    }

    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    fn inset(&self, theme: &crate::theme::Theme) -> f32 {
        if self.compact {
            theme.card.compact_padding
        } else {
            theme.card.padding
        }
    }
}

impl<Content> View for Card<Content>
where
    Content: View,
{
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let inset = self.inset(context.theme);
        let child = self.content.measure(
            Constraints::loose(Size::new(
                (constraints.maximum.width - inset * 2.0).max(0.0),
                (constraints.maximum.height - inset * 2.0).max(0.0),
            )),
            context,
        );
        constraints.constrain(Size::new(
            child.width + inset * 2.0,
            child.height + inset * 2.0,
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let radius = self.radius.unwrap_or(context.theme.card.radius);
        let resolved_radius =
            radius.resolve(&context.theme.radius, bounds.size.width, bounds.size.height);

        let tokens = context.theme.card;
        let surface = match self.style {
            CardStyle::Filled => CardSurfaceTokens {
                background: tokens.background,
                border: tokens.border,
                shadow: tokens.shadow,
                stroke_width: tokens.stroke_width,
            },
            CardStyle::Elevated => tokens.elevated,
            CardStyle::Outlined => tokens.outlined,
        };
        Rectangle::new()
            .color(self.color.unwrap_or(RectangleColor::Custom(surface.background)))
            .radius(radius)
            .shadow(self.shadow.unwrap_or(surface.shadow))
            .border(self.border.unwrap_or(BorderStyle::custom(surface.border, surface.stroke_width)))
            .paint(bounds, context);

        context.display_list.push(DrawCommand::PushRoundedClip {
            rect: bounds,
            radius: resolved_radius,
        });

        context.push_corner_radius(resolved_radius);
        let inset = self.inset(context.theme);
        let content_bounds = inset_rect(bounds, inset);
        self.content.paint(content_bounds, context);
        context.pop_corner_radius();

        context.display_list.push(DrawCommand::PopClip);
    }
    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let radius = self.radius.unwrap_or(context.theme.card.radius).resolve(
            &context.theme.radius,
            bounds.size.width,
            bounds.size.height,
        );
        if matches!(event, ViewEvent::PointerPressed { position, .. }
            | ViewEvent::Touch { position, phase: crate::platform::TouchPhase::Started, .. }
            if !bounds.contains_rounded(radius, *position))
        {
            return EventResult::Ignored;
        }
        context.push_corner_radius(radius);
        let result = self.content.handle_event(
            inset_rect(bounds, self.inset(context.theme)),
            event,
            context,
        );
        context.pop_corner_radius();
        result
    }
}

fn inset_rect(bounds: Rect, inset: f32) -> Rect {
    Rect::new(
        bounds.origin.x + inset,
        bounds.origin.y + inset,
        (bounds.size.width - inset * 2.0).max(0.0),
        (bounds.size.height - inset * 2.0).max(0.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::DisplayList;
    use crate::theme::Theme;
    use crate::typography::TextMeasurer;

    #[test]
    fn material_card_styles_draw_the_expected_surface_outline_and_shadow() {
        let bounds = Rect::new(30.0, 30.0, 180.0, 100.0);
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for (style, background) in [
                (CardStyle::Filled, theme.card.background),
                (CardStyle::Elevated, theme.card.elevated.background),
                (CardStyle::Outlined, theme.card.outlined.background),
            ] {
                let mut list = DisplayList::new();
                let mut text = TextMeasurer::new();
                Card::new().style(style).paint(bounds,
                    &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text));
                assert!(list.commands().iter().any(|command| matches!(command,
                    DrawCommand::FillRoundedRect { rect, radius, color }
                        if *rect == bounds && *radius == 12.0 && *color == background)));
                let outline = list.commands().iter().any(|command| matches!(command,
                    DrawCommand::StrokeInsideRoundedRect { color, width, .. }
                        if *color == theme.card.outlined.border && *width == 1.0));
                assert_eq!(outline, style == CardStyle::Outlined);
                let shadow = list.commands().iter().any(|command| matches!(command,
                    DrawCommand::FillRoundedRect { rect, .. } if *rect != bounds));
                assert_eq!(shadow, style == CardStyle::Elevated);
            }
        }
    }
}
