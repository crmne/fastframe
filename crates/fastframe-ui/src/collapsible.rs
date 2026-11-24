//! Collapsibles: a header that stays visible and content that slides open
//! below it, as gpui-kit's `Collapsible`.

use egui::collapsing_header::CollapsingState;
use egui::{
    CornerRadius, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::alert::icons;
use crate::{paint, theme};

/// A header that is always shown, and content below it that shows while
/// the collapsible is open, sliding open and closed.
///
/// Unlike an [`Accordion`](crate::Accordion) it draws nothing of its own:
/// the header can be any widgets, and opens the content by setting the
/// `&mut bool` it is given, for example with a [`CollapsibleTrigger`] or
/// a button. The state lives in egui's memory under the id, or in a
/// caller's `bool` given with [`Collapsible::open`].
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Collapsible, CollapsibleTrigger};
///
/// Collapsible::new("api-keys").show(
///     ui,
///     |ui, open| ui.add(CollapsibleTrigger::new(open, "API Keys")),
///     |ui| ui.label("sk-live-..."),
/// );
/// # }
/// ```
#[must_use = "show it with `collapsible.show(ui, header, body)`"]
pub struct Collapsible<'a> {
    id_salt: egui::IdSalt,
    open: Option<&'a mut bool>,
    default_open: bool,
    gap: f32,
}

/// What [`Collapsible::show`] returns.
pub struct CollapsibleResponse<H, B> {
    /// What the header returned.
    pub header: H,
    /// What the content returned, when it showed.
    pub body: Option<B>,
    /// Whether the collapsible is open after this frame.
    pub open: bool,
    /// The whole collapsible, header and content.
    pub response: Response,
}

impl<'a> Collapsible<'a> {
    /// A collapsible whose state egui remembers under `id_salt`.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
            open: None,
            default_open: false,
            gap: 0.0,
        }
    }

    /// Keeps the open state in `open` instead of egui's memory.
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether it starts open, when it keeps its state in egui's memory.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Space between the header and the content, in points; it slides
    /// with the content. None by default.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Shows the header, then the content while open. The header gets the
    /// open state to change.
    pub fn show<H, B>(
        self,
        ui: &mut Ui,
        add_header: impl FnOnce(&mut Ui, &mut bool) -> H,
        add_body: impl FnOnce(&mut Ui) -> B,
    ) -> CollapsibleResponse<H, B> {
        let id = ui.make_persistent_id(self.id_salt);
        let initial = self.open.as_deref().copied().unwrap_or(self.default_open);
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, initial);
        let mut open = match &self.open {
            Some(open) => **open,
            None => state.is_open(),
        };
        let gap = self.gap;
        let shown = ui.vertical(|ui| {
            let item_spacing = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing.y = gap;
            let header = ui
                .vertical(|ui| {
                    ui.spacing_mut().item_spacing = item_spacing;
                    add_header(ui, &mut open)
                })
                .inner;
            state.set_open(open);
            let body = state
                .show_body_unindented(ui, |ui| {
                    ui.spacing_mut().item_spacing = item_spacing;
                    add_body(ui)
                })
                .map(|body| body.inner);
            (header, body)
        });
        if let Some(target) = self.open {
            *target = open;
        }
        let (header, body) = shown.inner;
        CollapsibleResponse {
            header,
            body,
            open,
            response: shown.response,
        }
    }
}

/// A full-width row that opens and closes a [`Collapsible`]: a chevron
/// pointing right when closed and down when open, then a label. The row
/// washes with the accent colour under the pointer.
#[must_use = "add it with `ui.add(trigger)`"]
pub struct CollapsibleTrigger<'a> {
    open: &'a mut bool,
    label: WidgetText,
}

impl<'a> CollapsibleTrigger<'a> {
    /// A row labelled `label` that flips `open` when clicked.
    pub fn new(open: &'a mut bool, label: impl Into<WidgetText>) -> Self {
        Self {
            open,
            label: label.into(),
        }
    }
}

impl egui::Widget for CollapsibleTrigger<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let height = 28.0;
        let padding = 8.0;
        let chevron = 12.0;
        let gap = 8.0;
        let width = ui.available_width();
        let text = self.label.text().to_owned();
        let galley = self.label.into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            (width - 2.0 * padding - chevron - gap).max(1.0),
            egui::FontId::proportional(14.0),
        );
        let enabled = ui.is_enabled();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), sense);
        if response.clicked() {
            *self.open = !*self.open;
            response.mark_changed();
        }
        let open = *self.open;
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &text));
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_expanded(open));

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            if enabled && response.hovered() {
                painter.rect_filled(rect, CornerRadius::from(theme.radius), theme.accent);
            }
            if response.has_focus() {
                paint::focus_ring(painter, rect, theme.radius, &theme);
            }
            let chevron_rect = Rect::from_center_size(
                pos2(rect.left() + padding + chevron / 2.0, rect.center().y),
                Vec2::splat(chevron),
            );
            let muted = theme.muted_foreground;
            if open {
                icons::chevron_down(painter, chevron_rect, muted);
            } else {
                icons::chevron_right(painter, chevron_rect, muted);
            }
            let color = if enabled { theme.foreground } else { muted };
            let position = pos2(
                chevron_rect.right() + gap,
                crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
            );
            painter.galley_with_override_text_color(position, galley, color);
        }
        if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(open: bool) -> (bool, f32) {
        let mut open = open;
        let mut result = (false, 0.0);
        crate::test_ui(|ui| {
            let shown = Collapsible::new("test").open(&mut open).show(
                ui,
                |ui, _| ui.add_space(10.0),
                |ui| ui.add_space(30.0),
            );
            result = (shown.body.is_some(), shown.response.rect.height());
        });
        result
    }

    #[test]
    fn closed_content_is_not_shown() {
        let (shown, height) = show(false);
        assert!(!shown);
        assert_eq!(height, 10.0);
    }

    #[test]
    fn open_content_follows_the_header() {
        let (shown, height) = show(true);
        assert!(shown);
        assert_eq!(height, 40.0);
    }

    #[test]
    fn the_trigger_flips_the_state_and_spans_the_width() {
        let mut rect = Rect::NOTHING;
        crate::test_ui(|ui| {
            ui.set_width(200.0);
            let mut open = false;
            rect = ui.add(CollapsibleTrigger::new(&mut open, "Details")).rect;
        });
        assert_eq!(rect.size(), vec2(200.0, 28.0));
    }
}
