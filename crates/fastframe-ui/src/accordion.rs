//! Accordions: a stack of headers that each open a panel below them, as
//! gpui-kit's `Accordion`.

use std::f32::consts::PI;
use std::sync::Arc;

use egui::collapsing_header::CollapsingState;
use egui::{
    CornerRadius, Frame, Id, Image, InnerResponse, Margin, Rect, Response, RichText, Role, Sense,
    Stroke, Ui, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::alert::{icons, weighted_font};
use crate::{Size, Theme, paint, theme};

/// A vertical stack of items, each a header that opens its content below
/// it. One item opens at a time unless [`Accordion::multiple`] is set.
///
/// The open items live in egui's memory under the accordion's id, or in a
/// caller's list given with [`Accordion::open`].
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Accordion;
///
/// Accordion::new("faq").default_open([0]).show(ui, |accordion| {
///     accordion.item("Is it accessible?", |ui| {
///         ui.label("Yes. Each header is a button that reports whether it is expanded.");
///     });
///     accordion.item("Is it animated?", |ui| {
///         ui.label("Yes. The content slides open and the chevron turns.");
///     });
/// });
/// # }
/// ```
#[must_use = "show it with `accordion.show(ui, |accordion| ...)`"]
pub struct Accordion<'a> {
    id_salt: egui::IdSalt,
    multiple: bool,
    bordered: bool,
    size: Size,
    disabled: bool,
    open: Option<&'a mut Vec<usize>>,
    default_open: Vec<usize>,
}

impl<'a> Accordion<'a> {
    /// An accordion whose open items egui remembers under `id_salt`.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
            multiple: false,
            bordered: true,
            size: Size::Medium,
            disabled: false,
            open: None,
            default_open: Vec::new(),
        }
    }

    /// Lets several items stay open at once. Off by default: opening one
    /// closes the others.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Draws the accordion as one rounded, outlined card. On by default.
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// The size: padding and text size.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Stops every item from opening or closing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keeps the indices of the open items in `open` instead of egui's
    /// memory.
    pub fn open(mut self, open: &'a mut Vec<usize>) -> Self {
        self.open = Some(open);
        self
    }

    /// The items open the first time the accordion shows, when it keeps
    /// its state in egui's memory.
    pub fn default_open(mut self, items: impl IntoIterator<Item = usize>) -> Self {
        self.default_open = items.into_iter().collect();
        self
    }

    /// Shows the accordion; add its items in `add_items`. The response is
    /// marked changed when an item opened or closed.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        add_items: impl FnOnce(&mut AccordionUi<'_>) -> R,
    ) -> InnerResponse<R> {
        let theme = theme(ui.ctx());
        let id = ui.make_persistent_id(self.id_salt);
        let open = match &self.open {
            Some(open) => (*open).clone(),
            None => ui
                .data(|data| data.get_temp::<Vec<usize>>(id))
                .unwrap_or(self.default_open),
        };
        let frame = Frame::new()
            .fill(theme.accordion)
            .stroke(if self.bordered {
                Stroke::new(1.0, theme.border)
            } else {
                Stroke::NONE
            })
            .corner_radius(CornerRadius::from(if self.bordered {
                theme.radius_lg
            } else {
                0.0
            }));
        let enabled = ui.is_enabled() && !self.disabled;
        let shown = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let item_spacing = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let mut accordion = AccordionUi {
                ui,
                theme,
                id,
                index: 0,
                open,
                multiple: self.multiple,
                size: self.size,
                enabled,
                item_spacing,
                changed: false,
            };
            let inner = add_items(&mut accordion);
            (inner, accordion.open, accordion.changed)
        });
        let (inner, open, changed) = shown.inner;
        match self.open {
            Some(target) => *target = open,
            None => {
                ui.data_mut(|data| data.insert_temp(id, open));
            }
        }
        let mut response = shown.response;
        if changed {
            response.mark_changed();
        }
        InnerResponse::new(inner, response)
    }
}

/// One accordion item's header: its title, an optional icon and whether
/// it can open.
pub struct AccordionItem<'a> {
    title: WidgetText,
    icon: Option<Image<'a>>,
    disabled: bool,
}

impl<'a> AccordionItem<'a> {
    /// An item headed by `title`.
    pub fn new(title: impl Into<WidgetText>) -> Self {
        Self {
            title: title.into(),
            icon: None,
            disabled: false,
        }
    }

    /// An icon before the title.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Stops this item from opening or closing, and hides its chevron.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl From<&str> for AccordionItem<'_> {
    fn from(title: &str) -> Self {
        Self::new(title)
    }
}

impl From<String> for AccordionItem<'_> {
    fn from(title: String) -> Self {
        Self::new(title)
    }
}

impl From<RichText> for AccordionItem<'_> {
    fn from(title: RichText) -> Self {
        Self::new(title)
    }
}

impl From<WidgetText> for AccordionItem<'_> {
    fn from(title: WidgetText) -> Self {
        Self::new(title)
    }
}

/// Adds items to an [`Accordion`].
pub struct AccordionUi<'u> {
    ui: &'u mut Ui,
    theme: Arc<Theme>,
    id: Id,
    index: usize,
    open: Vec<usize>,
    multiple: bool,
    size: Size,
    enabled: bool,
    item_spacing: Vec2,
    changed: bool,
}

impl AccordionUi<'_> {
    /// Adds an item: its header, then `add_contents` while it is open.
    /// Returns the header's response, clicked when it toggled.
    pub fn item<'i, R>(
        &mut self,
        item: impl Into<AccordionItem<'i>>,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> Response {
        let item = item.into();
        let index = self.index;
        self.index += 1;
        let theme = Arc::clone(&self.theme);
        let metrics = metrics(self.size);
        let enabled = self.enabled && !item.disabled;
        let ui = &mut *self.ui;
        let width = ui.available_width();

        if index > 0 {
            let (line, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
            let y = ui.painter().round_to_pixel_center(line.center().y);
            ui.painter()
                .hline(line.x_range(), y, Stroke::new(1.0, theme.border));
        }

        let font = weighted_font(ui.ctx(), metrics.text_size, "inter-medium");
        let icon_size = self.size.icon_size();
        let icon_room = if item.icon.is_some() {
            icon_size + metrics.icon_gap
        } else {
            0.0
        };
        let chevron = 12.0;
        let wrap_width = (width - 2.0 * metrics.padding.x - icon_room - chevron - 12.0).max(1.0);
        let title_text = item.title.text().to_owned();
        let galley = item
            .title
            .into_galley(ui, Some(egui::TextWrapMode::Wrap), wrap_width, font);
        let height = (galley.size().y + 2.0 * metrics.padding.y).round();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);

        if response.clicked() {
            toggle(&mut self.open, index, self.multiple);
            self.changed = true;
        }
        let open = self.open.contains(&index);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &title_text));
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_expanded(open));

        let mut state =
            CollapsingState::load_with_default_open(ui.ctx(), self.id.with(index), open);
        state.set_open(open);
        let openness = state.openness(ui.ctx());

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            if response.has_focus() {
                paint::focus_ring(painter, rect.shrink(3.0), theme.radius, &theme);
            }
            let color = if enabled {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            let mut x = rect.left() + metrics.padding.x;
            if let Some(icon) = item.icon {
                let icon_rect = Rect::from_center_size(
                    pos2(x + icon_size / 2.0, rect.center().y),
                    Vec2::splat(icon_size),
                );
                icon.tint(color).paint_at(ui, icon_rect);
                x += icon_room;
            }
            let position = pos2(
                x,
                crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
            );
            ui.painter()
                .galley_with_override_text_color(position, galley, color);
            // A disabled item has no chevron, as in gpui-kit.
            if enabled {
                let center = pos2(
                    rect.right() - metrics.padding.x - chevron / 2.0,
                    rect.center().y,
                );
                let chevron_rect = Rect::from_center_size(center, Vec2::splat(chevron));
                icons::chevron_rotated(
                    ui.painter(),
                    chevron_rect,
                    theme.muted_foreground,
                    openness * PI,
                );
            }
        }
        let response = if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        };

        let item_spacing = self.item_spacing;
        let margin = Margin {
            left: metrics.padding.x as i8,
            right: metrics.padding.x as i8,
            top: 0,
            bottom: metrics.padding.y as i8,
        };
        let text_size = metrics.text_size;
        state.show_body_unindented(ui, |ui| {
            Frame::new().inner_margin(margin).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = item_spacing;
                ui.style_mut().override_font_id = Some(egui::FontId::proportional(text_size));
                add_contents(ui)
            })
        });
        response
    }
}

/// Opens item `index` if it is closed and closes it if it is open. Without
/// `multiple`, opening an item closes every other.
pub(crate) fn toggle(open: &mut Vec<usize>, index: usize, multiple: bool) {
    if let Some(position) = open.iter().position(|&item| item == index) {
        open.remove(position);
    } else {
        if !multiple {
            open.clear();
        }
        open.push(index);
    }
}

/// An item's padding, gap between icon and title, and text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Metrics {
    pub(crate) padding: Vec2,
    pub(crate) icon_gap: f32,
    pub(crate) text_size: f32,
}

/// gpui-kit's item sizes: 4 by 6 points of padding when extra small, 6 by
/// 8 when small, 8 by 12 at medium and 12 by 16 when large.
pub(crate) fn metrics(size: Size) -> Metrics {
    let (padding_y, padding_x) = match size {
        Size::XSmall => (4.0, 6.0),
        Size::Small => (6.0, 8.0),
        Size::Medium => (8.0, 12.0),
        Size::Large => (12.0, 16.0),
    };
    Metrics {
        padding: vec2(padding_x, padding_y),
        icon_gap: if matches!(size, Size::XSmall | Size::Small) {
            4.0
        } else {
            8.0
        },
        text_size: match size {
            Size::XSmall => 12.0,
            Size::Large => 16.0,
            Size::Small | Size::Medium => 14.0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_accordion_keeps_one_item_open() {
        let mut open = vec![0];
        toggle(&mut open, 2, false);
        assert_eq!(open, vec![2]);
        toggle(&mut open, 2, false);
        assert!(open.is_empty());
    }

    #[test]
    fn a_multiple_accordion_keeps_every_item_open() {
        let mut open = vec![0];
        toggle(&mut open, 2, true);
        assert_eq!(open, vec![0, 2]);
        toggle(&mut open, 0, true);
        assert_eq!(open, vec![2]);
    }

    #[test]
    fn item_padding_follows_the_size() {
        assert_eq!(metrics(Size::Medium).padding, vec2(12.0, 8.0));
        assert_eq!(metrics(Size::Large).text_size, 16.0);
        assert_eq!(metrics(Size::XSmall).icon_gap, 4.0);
    }

    fn heights(open: Vec<usize>) -> (f32, bool) {
        let mut open = open;
        let mut result = (0.0, false);
        crate::test_ui(|ui| {
            let mut body_shown = false;
            let response = Accordion::new("test")
                .open(&mut open)
                .show(ui, |accordion| {
                    accordion.item("First", |ui| {
                        body_shown = true;
                        ui.add_space(60.0);
                    });
                    accordion.item("Second", |_| {});
                });
            result = (response.response.rect.height(), body_shown);
        });
        result
    }

    #[test]
    fn an_open_item_shows_its_content_between_the_headers() {
        let (closed, closed_shown) = heights(vec![]);
        let (open, open_shown) = heights(vec![0]);
        assert!(!closed_shown);
        assert!(open_shown);
        assert!(open >= closed + 60.0, "{open} >= {closed} + 60");
    }
}
