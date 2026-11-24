//! Group boxes: related controls under a muted title, on a filled or
//! outlined surface, as gpui-kit's `GroupBox`.

use egui::{
    Color32, CornerRadius, Frame, InnerResponse, Margin, Role, Sense, Stroke, Ui, WidgetInfo,
    WidgetText,
};

use crate::{Theme, theme};

/// How a group box draws its surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GroupBoxVariant {
    /// No surface: the content sits under the title. The default.
    #[default]
    Normal,
    /// A filled surface with padding.
    Fill,
    /// An outlined surface with padding.
    Outline,
}

/// A container that groups related content under an optional title, with
/// an optional footnote below.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::GroupBox;
///
/// GroupBox::new().title("Appearance").outline().show(ui, |ui| {
///     ui.label("Light, dark or system");
/// });
/// # }
/// ```
#[must_use = "show it with `group_box.show(ui, |ui| ...)`"]
pub struct GroupBox {
    title: Option<WidgetText>,
    footer: Option<WidgetText>,
    variant: GroupBoxVariant,
}

impl Default for GroupBox {
    fn default() -> Self {
        Self::new()
    }
}

impl GroupBox {
    /// A group box with no title and no surface.
    pub fn new() -> Self {
        Self {
            title: None,
            footer: None,
            variant: GroupBoxVariant::Normal,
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

    /// How the surface draws.
    pub fn variant(mut self, variant: GroupBoxVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Shorthand for [`GroupBoxVariant::Fill`].
    pub fn fill(self) -> Self {
        self.variant(GroupBoxVariant::Fill)
    }

    /// Shorthand for [`GroupBoxVariant::Outline`].
    pub fn outline(self) -> Self {
        self.variant(GroupBoxVariant::Outline)
    }

    /// Shows the group box with `add_contents` on its surface, 16 points
    /// between each item.
    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let theme = theme(ui.ctx());
        let look = look(&theme, self.variant);
        let title_text = self.title.as_ref().map(|title| title.text().to_owned());
        let id = ui.next_auto_id();
        let shown = ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            let item_spacing = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some(title) = self.title {
                ui.add(egui::Label::new(title.color(theme.muted_foreground)).wrap());
                ui.add_space(look.title_gap);
            }
            let padding = look.padding as i8;
            let inner = Frame::new()
                .fill(look.fill)
                .stroke(look.stroke)
                .corner_radius(CornerRadius::from(theme.radius))
                .inner_margin(Margin::same(padding))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing = egui::vec2(item_spacing.x, 16.0);
                    ui.visuals_mut().override_text_color = Some(theme.group_box_foreground);
                    add_contents(ui)
                })
                .inner;
            if let Some(footer) = self.footer {
                ui.add_space(8.0);
                ui.scope(|ui| {
                    ui.style_mut().override_font_id = Some(egui::FontId::proportional(14.0));
                    ui.add(egui::Label::new(footer.color(theme.muted_foreground)).wrap());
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

/// How a group box variant draws: its surface, padding and the gap under
/// the title.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) fill: Color32,
    pub(crate) stroke: Stroke,
    pub(crate) padding: f32,
    pub(crate) title_gap: f32,
}

/// gpui-kit's variants: a plain group sits 16 points under its title with
/// no padding; a filled or outlined one has 16 points of padding and sits
/// 12 points under its title.
pub(crate) fn look(theme: &Theme, variant: GroupBoxVariant) -> Look {
    match variant {
        GroupBoxVariant::Normal => Look {
            fill: Color32::TRANSPARENT,
            stroke: Stroke::NONE,
            padding: 0.0,
            title_gap: 16.0,
        },
        GroupBoxVariant::Fill => Look {
            fill: theme.group_box,
            stroke: Stroke::NONE,
            padding: 16.0,
            title_gap: 12.0,
        },
        GroupBoxVariant::Outline => Look {
            fill: Color32::TRANSPARENT,
            stroke: Stroke::new(1.0, theme.border),
            padding: 16.0,
            title_gap: 12.0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_variant_draws_its_own_surface() {
        let theme = Theme::light();
        assert_eq!(look(&theme, GroupBoxVariant::Fill).fill, theme.group_box);
        assert_eq!(
            look(&theme, GroupBoxVariant::Outline).stroke,
            Stroke::new(1.0, theme.border)
        );
        let normal = look(&theme, GroupBoxVariant::Normal);
        assert_eq!(normal.fill, Color32::TRANSPARENT);
        assert_eq!(normal.padding, 0.0);
    }

    #[test]
    fn a_surface_pads_its_content() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            for variant in [GroupBoxVariant::Normal, GroupBoxVariant::Outline] {
                let response = GroupBox::new()
                    .variant(variant)
                    .show(ui, |ui| ui.add_space(20.0));
                sizes.push(response.response.rect.height());
            }
        });
        assert_eq!(sizes[0], 20.0);
        // 16 points of padding and a 1-point border on each side.
        assert_eq!(sizes[1], 20.0 + 2.0 * 17.0);
    }
}
