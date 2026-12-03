//! Group boxes: related controls under a muted title, on a surface a
//! [`GroupBoxStyle`] draws, as SwiftUI's `GroupBox` and gpui-kit's.

use egui::layers::ShapeIdx;
use egui::{
    Color32, Frame, InnerResponse, Margin, Painter, Rect, Role, Sense, Shape, Stroke, Ui,
    WidgetInfo, WidgetText,
};

use crate::{environment, tokens};

/// Draws the surface of a [`GroupBox`], like SwiftUI's `GroupBoxStyle`.
///
/// The group box lays out its title, its content and its footer; the style
/// says how far the content sits inside the surface and under the title,
/// and paints the surface.
///
/// ```
/// use egui::Stroke;
/// use fastframe_ui::{GroupBoxConfiguration, GroupBoxStyle};
///
/// /// A card with a hairline and rounder corners.
/// struct Card;
///
/// impl GroupBoxStyle for Card {
///     fn paint(&self, ui: &egui::Ui, group: &GroupBoxConfiguration<'_>) {
///         let theme = fastframe_ui::tokens(ui.ctx());
///         group.paint_behind(egui::epaint::RectShape::new(
///             group.rect,
///             12.0,
///             theme.background,
///             Stroke::new(1.0, theme.border),
///             egui::StrokeKind::Inside,
///         ));
///     }
///
///     fn padding(&self) -> f32 {
///         15.0
///     }
/// }
/// ```
pub trait GroupBoxStyle: Send + Sync + std::any::Any {
    /// Paints the surface, usually with
    /// [`GroupBoxConfiguration::paint_behind`] so it sits under the
    /// content.
    fn paint(&self, ui: &Ui, group: &GroupBoxConfiguration<'_>);

    /// The space between the surface's edge and the content, its border
    /// included, in points.
    fn padding(&self) -> f32 {
        16.0
    }

    /// The space between the title and the surface, in points.
    fn title_gap(&self) -> f32 {
        12.0
    }

    /// The text style the title is set in, such as the theme's
    /// [`section`](crate::TextStyles::section) caption, or `None` for the
    /// title as given, wrapping, in the muted colour.
    fn title_style(&self, theme: &crate::Tokens) -> Option<crate::TextStyle> {
        let _ = theme;
        None
    }
}

/// Everything a [`GroupBoxStyle`] needs to draw one surface.
pub struct GroupBoxConfiguration<'a> {
    /// The surface, around the content, not the title or footer.
    pub rect: Rect,
    /// Whether a title shows above it.
    pub titled: bool,
    painter: &'a Painter,
    behind: ShapeIdx,
}

impl<'a> std::fmt::Debug for GroupBoxConfiguration<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GroupBoxConfiguration")
            .finish_non_exhaustive()
    }
}

impl GroupBoxConfiguration<'_> {
    /// A painter for anything drawn over the content.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// Paints `shape` under the content. Calling it again replaces what it
    /// painted; pass a [`Shape::Vec`] for several shapes.
    pub fn paint_behind(&self, shape: impl Into<Shape>) {
        self.painter.set(self.behind, shape);
    }

    /// Fills the surface with the look's corner radius and, with
    /// `border`, a one-point line inside its edge.
    pub fn paint_surface(&self, ui: &Ui, fill: Color32, border: Option<Color32>) {
        let radius = tokens(ui.ctx()).shape.radius;
        let stroke = border.map_or(Stroke::NONE, |color| Stroke::new(1.0, color));
        self.paint_behind(egui::epaint::RectShape::new(
            self.rect,
            radius,
            fill,
            stroke,
            egui::StrokeKind::Inside,
        ));
    }
}

/// gpui-kit's group box surfaces.
pub mod group_box_styles {
    use super::{GroupBoxConfiguration, GroupBoxStyle};
    use crate::tokens;

    /// No surface: the content sits 16 points under the title. The default.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Plain;

    /// A filled surface with 16 points of padding.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Fill;

    /// An outlined surface with 16 points of padding inside its border.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Outline;

    impl GroupBoxStyle for Plain {
        fn paint(&self, _: &egui::Ui, _: &GroupBoxConfiguration<'_>) {}

        fn padding(&self) -> f32 {
            0.0
        }

        fn title_gap(&self) -> f32 {
            16.0
        }
    }

    impl GroupBoxStyle for Fill {
        fn paint(&self, ui: &egui::Ui, group: &GroupBoxConfiguration<'_>) {
            group.paint_surface(ui, tokens(ui.ctx()).group_box.background, None);
        }
    }

    impl GroupBoxStyle for Outline {
        fn paint(&self, ui: &egui::Ui, group: &GroupBoxConfiguration<'_>) {
            let theme = tokens(ui.ctx());
            group.paint_surface(ui, egui::Color32::TRANSPARENT, Some(theme.border));
        }

        fn padding(&self) -> f32 {
            17.0
        }
    }
}

crate::environment::style_key!(
    /// The key of the [`GroupBoxStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    GroupBoxStyleKey,
    GroupBoxStyle,
    "fastframe-ui-env-group-box-style"
);

/// A container that groups related content under an optional title, with
/// an optional footnote below.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{GroupBox, UiExt, group_box_styles};
///
/// GroupBox::new().title("Appearance").outline().show(ui, |ui| {
///     ui.label("Light, dark or system");
/// });
///
/// // Every group box in here, unless it picks its own style.
/// ui.group_box_style(group_box_styles::Fill, |ui| {
///     GroupBox::new().title("Privacy").show(ui, |ui| {
///         ui.label("Hide my activity");
///     });
/// });
/// # }
/// ```
#[must_use = "show it with `group_box.show(ui, |ui| ...)`"]
pub struct GroupBox<'a> {
    title: Option<WidgetText>,
    footer: Option<WidgetText>,
    style: Option<&'a (dyn GroupBoxStyle + 'static)>,
    padding: Option<egui::Vec2>,
}

impl<'a> std::fmt::Debug for GroupBox<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GroupBox").finish_non_exhaustive()
    }
}

impl Default for GroupBox<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> GroupBox<'a> {
    /// A group box with no title, drawn in the style set around it.
    pub fn new() -> Self {
        Self {
            title: None,
            footer: None,
            style: None,
            padding: None,
        }
    }

    /// A muted title above the content.
    pub fn title(mut self, title: impl Into<WidgetText>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Small muted text 8 points under the surface, such as a note on
    /// what the settings above it do.
    pub fn footer(mut self, footer: impl Into<WidgetText>) -> Self {
        self.footer = Some(footer.into());
        self
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn GroupBoxStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// Pads the content by `padding` (across, then down) instead of the
    /// style's padding, as a settings page pads its groups by the look's
    /// metrics.
    pub(crate) fn inner_padding(mut self, padding: egui::Vec2) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Shorthand for [`group_box_styles::Fill`].
    pub fn fill(self) -> Self {
        self.style(&group_box_styles::Fill)
    }

    /// Shorthand for [`group_box_styles::Outline`].
    pub fn outline(self) -> Self {
        self.style(&group_box_styles::Outline)
    }

    /// Shows the group box with `add_contents` on its surface, 16 points
    /// between each item.
    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let theme = tokens(ui.ctx());
        let resolved =
            environment::style::<GroupBoxStyleKey>(ui.ctx(), self.style, &group_box_styles::Plain);
        let style: &dyn GroupBoxStyle = &*resolved;
        let titled = self.title.is_some();
        let title_text = self.title.as_ref().map(|title| title.text().to_owned());
        let id = ui.next_auto_id();
        let padding = self
            .padding
            .unwrap_or_else(|| egui::Vec2::splat(style.padding()));
        let shown = ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            let item_spacing = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some(title) = self.title {
                match style.title_style(&theme) {
                    Some(text_style) => {
                        let galley =
                            text_style.layout(ui.ctx(), title.text(), theme.muted_foreground);
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(galley.size().x, text_style.line_height),
                            Sense::hover(),
                        );
                        let top = crate::paint::text_top(ui.ctx(), rect.center().y, &galley);
                        ui.painter().galley(
                            egui::pos2(rect.left() + padding.x.min(12.0), top),
                            galley,
                            theme.muted_foreground,
                        );
                    }
                    None => {
                        ui.add(
                            egui::Label::new(crate::bidi::label_text(
                                ui,
                                title.color(theme.muted_foreground),
                                egui::TextWrapMode::Wrap,
                            ))
                            .wrap(),
                        );
                    }
                }
                ui.add_space(style.title_gap());
            }
            let behind = ui.painter().add(Shape::Noop);
            let clamp = |value: f32| value.round().clamp(0.0, 127.0) as i8;
            let frame = Frame::new()
                .inner_margin(Margin::symmetric(clamp(padding.x), clamp(padding.y)))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let space = crate::theme::spacing(ui.ctx());
                    ui.spacing_mut().item_spacing = egui::vec2(item_spacing.x, space.large);
                    ui.visuals_mut().override_text_color = Some(theme.group_box.foreground);
                    add_contents(ui)
                });
            let rect = frame.response.rect;
            if ui.is_rect_visible(rect) {
                style.paint(
                    ui,
                    &GroupBoxConfiguration {
                        rect,
                        titled,
                        painter: ui.painter(),
                        behind,
                    },
                );
            }
            let inner = frame.inner;
            if let Some(footer) = self.footer {
                let space = crate::theme::spacing(ui.ctx());
                ui.add_space(space.small);
                ui.scope(|ui| {
                    ui.style_mut().override_font_id =
                        Some(theme.shape.text_styles.body.font_id(ui.ctx()));
                    ui.add(
                        egui::Label::new(crate::bidi::label_text(
                            ui,
                            footer.color(theme.muted_foreground),
                            egui::TextWrapMode::Wrap,
                        ))
                        .wrap(),
                    );
                });
            }
            inner
        });
        let response = ui.interact(shown.response.rect, id, Sense::hover());
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Group,
                ui.is_enabled(),
                title_text.as_deref().unwrap_or(""),
            )
        });
        InnerResponse::new(shown.inner, response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_surface_pads_its_content() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            let styles: [&dyn GroupBoxStyle; 3] = [
                &group_box_styles::Plain,
                &group_box_styles::Outline,
                &group_box_styles::Fill,
            ];
            for style in styles {
                let response = GroupBox::new()
                    .style(style)
                    .show(ui, |ui| ui.add_space(20.0));
                sizes.push(response.response.rect.height());
            }
        });
        assert_eq!(sizes[0], 20.0);
        // 16 points of padding and a 1-point border on each side.
        assert_eq!(sizes[1], 20.0 + 2.0 * 17.0);
        assert_eq!(sizes[2], 20.0 + 2.0 * 16.0);
    }

    #[test]
    fn the_style_around_a_group_box_reaches_it() {
        use crate::UiExt;
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            ui.group_box_style(group_box_styles::Outline, |ui| {
                let around = GroupBox::new().show(ui, |ui| ui.add_space(20.0));
                let own = GroupBox::new()
                    .style(&group_box_styles::Plain)
                    .show(ui, |ui| ui.add_space(20.0));
                heights.push((around.response.rect.height(), own.response.rect.height()));
            });
        });
        assert_eq!(heights[0], (54.0, 20.0));
    }
}
