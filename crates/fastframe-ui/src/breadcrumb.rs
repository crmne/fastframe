//! A breadcrumb trail: where the user is in a hierarchy, as gpui-kit's
//! `Breadcrumb`, with shadcn's ellipsis for a long trail.

use egui::{FontId, Id, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo, WidgetText, pos2, vec2};

use crate::picker::list::{self, Entry, Metrics, Row, Trailing};
use crate::{Size, paint, tokens};

/// One level of a [`Breadcrumb`].
#[must_use = "add it to a breadcrumb with `.item(item)`"]
#[derive(Debug)]
pub struct BreadcrumbItem {
    label: WidgetText,
    clickable: bool,
    disabled: bool,
}

impl BreadcrumbItem {
    /// A level labelled `label`, not clickable.
    pub fn new(label: impl Into<WidgetText>) -> Self {
        Self {
            label: label.into(),
            clickable: false,
            disabled: false,
        }
    }

    /// Makes the level a link: it reports clicks, takes keyboard focus and
    /// brightens under the pointer.
    pub fn clickable(mut self, clickable: bool) -> Self {
        self.clickable = clickable;
        self
    }

    /// Shows the level muted and keeps it from being clicked.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl From<&str> for BreadcrumbItem {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for BreadcrumbItem {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

impl From<egui::RichText> for BreadcrumbItem {
    fn from(label: egui::RichText) -> Self {
        Self::new(label)
    }
}

/// What a breadcrumb did this frame.
#[derive(Debug)]
pub struct BreadcrumbResponse {
    /// The whole trail.
    pub response: Response,
    /// The level clicked, counting from the first.
    pub clicked: Option<usize>,
}

/// A trail of levels with chevrons between them, the last one the current
/// page in the foreground colour, the earlier ones muted. A long trail can
/// fold its middle into an ellipsis that lists the hidden levels.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Breadcrumb, BreadcrumbItem};
///
/// let trail = Breadcrumb::new()
///     .item(BreadcrumbItem::new("Home").clickable(true))
///     .item(BreadcrumbItem::new("Documents").clickable(true))
///     .item("Projects")
///     .show(ui);
/// if let Some(level) = trail.clicked {
///     // go to `level`
/// }
/// # }
/// ```
#[must_use = "show it with `breadcrumb.show(ui)`"]
#[derive(Debug)]
pub struct Breadcrumb {
    items: Vec<BreadcrumbItem>,
    max_items: Option<usize>,
    id_salt: Option<egui::IdSalt>,
}

impl Default for Breadcrumb {
    fn default() -> Self {
        Self::new()
    }
}

/// What a breadcrumb lays out: a level, or the ellipsis standing for the
/// levels in its range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Crumb {
    Item(usize),
    Ellipsis(std::ops::Range<usize>),
}

/// The crumbs of a trail of `len` levels showing at most `max`: the
/// first, an ellipsis, then the last `max - 1`, as shadcn folds a long
/// breadcrumb. A trail that fits, or a `max` under 2, shows every level.
pub(crate) fn crumbs(len: usize, max: Option<usize>) -> Vec<Crumb> {
    match max {
        Some(max) if max >= 2 && len > max => {
            let tail = len - (max - 1);
            let mut crumbs = vec![Crumb::Item(0), Crumb::Ellipsis(1..tail)];
            crumbs.extend((tail..len).map(Crumb::Item));
            crumbs
        }
        _ => (0..len).map(Crumb::Item).collect(),
    }
}

/// What the ellipsis remembers: whether its list is open and which row
/// the keyboard is on.
#[derive(Clone, Copy, Debug, Default)]
struct Memory {
    open: bool,
    highlighted: Option<usize>,
}

impl Breadcrumb {
    /// An empty trail.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            max_items: None,
            id_salt: None,
        }
    }

    /// Adds a level.
    pub fn item(mut self, item: impl Into<BreadcrumbItem>) -> Self {
        self.items.push(item.into());
        self
    }

    /// Adds several levels.
    pub fn items(mut self, items: impl IntoIterator<Item = impl Into<BreadcrumbItem>>) -> Self {
        self.items.extend(items.into_iter().map(Into::into));
        self
    }

    /// Makes every level but the last clickable, or none when `false`.
    pub fn clickable(mut self, clickable: bool) -> Self {
        let last = self.items.len().saturating_sub(1);
        for item in &mut self.items[..last] {
            item.clickable = clickable;
        }
        self
    }

    /// Shows at most this many levels: the first, an ellipsis listing the
    /// hidden ones, then the last.
    pub fn max_items(mut self, max: usize) -> Self {
        self.max_items = Some(max);
        self
    }

    /// Tells the ellipsis's list apart from another breadcrumb's in the
    /// same `Ui`.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Shows the trail on one line.
    pub fn show(self, ui: &mut Ui) -> BreadcrumbResponse {
        let theme = tokens(ui.ctx());
        let id = match self.id_salt {
            Some(salt) => ui.make_persistent_id(salt),
            None => ui.next_auto_id(),
        };
        let font = theme.shape.type_scale.body.font_id(ui.ctx());
        let line = list::line_height(font.size);
        let gap = 6.0;
        let chevron = 14.0;
        let last = self.items.len().saturating_sub(1);
        let mut clicked = None;
        let inner = crate::paint::left_to_right(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(gap, 0.0);
            for (position, crumb) in crumbs(self.items.len(), self.max_items)
                .into_iter()
                .enumerate()
            {
                if position > 0 {
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(chevron, line), Sense::hover());
                    crate::alert::icons::chevron_right(
                        ui.painter(),
                        Rect::from_center_size(rect.center(), Vec2::splat(chevron)),
                        theme.muted_foreground,
                    );
                }
                match crumb {
                    Crumb::Item(index) => {
                        let item = &self.items[index];
                        let current = index == last;
                        let active = item.clickable && !item.disabled && ui.is_enabled();
                        let galley = crate::bidi::reorder(crate::rich_text::no_wrap(
                            ui,
                            item.label.clone(),
                            font.clone(),
                            egui::Color32::PLACEHOLDER,
                        ));
                        let size = vec2(galley.size().x.ceil(), line);
                        let sense = if active {
                            Sense::click()
                        } else {
                            Sense::hover()
                        };
                        let (rect, response) = ui.allocate_exact_size(size, sense);
                        let label = item.label.text().to_owned();
                        response.widget_info(|| {
                            let role = if active { Role::Link } else { Role::ListItem };
                            WidgetInfo::labeled(role, !item.disabled, &label)
                        });
                        let color = if item.disabled {
                            theme.muted_foreground
                        } else if current || (active && response.hovered()) {
                            theme.foreground
                        } else {
                            theme.muted_foreground
                        };
                        let position = pos2(
                            rect.left(),
                            crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
                        );
                        crate::rich_text::paint(
                            ui.painter(),
                            egui::emath::GuiRounding::round_to_pixels(
                                position,
                                ui.painter().pixels_per_point(),
                            ),
                            galley,
                            color,
                            &item.label,
                        );
                        if crate::keyboard_focused(&response) {
                            paint::focus_ring(ui.painter(), rect.expand(2.0), 2.0, &theme);
                        }
                        if active {
                            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if response.clicked() {
                                clicked = Some(index);
                            }
                        }
                    }
                    Crumb::Ellipsis(hidden) => {
                        if let Some(index) = self.ellipsis(ui, id, hidden) {
                            clicked = Some(index);
                        }
                    }
                }
            }
        });
        BreadcrumbResponse {
            response: inner.response,
            clicked,
        }
    }

    /// The ellipsis and, while open, the list of the levels it hides.
    /// Returns the level chosen from the list.
    fn ellipsis(&self, ui: &mut Ui, id: Id, hidden: std::ops::Range<usize>) -> Option<usize> {
        let theme = tokens(ui.ctx());
        let popup_id = id.with("popup");
        let list_id = id.with("list");
        let mut memory: Memory = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        let levels: Vec<usize> = hidden.collect();
        let enabled: Vec<bool> = levels
            .iter()
            .map(|index| {
                let item = &self.items[*index];
                item.clickable && !item.disabled
            })
            .collect();
        let button_id = id.with("ellipsis");
        let focused = ui.memory(|memory| memory.has_focus(button_id));
        let mut chosen = None;
        let mut close = false;
        if memory.open && focused {
            crate::picker::menu::lock_keys(ui, button_id);
            let keys = ui.input_mut(|input| list::take_keys(input, true));
            if keys.step != 0 || keys.escape {
                list::hold_focus(ui);
            }
            if keys.step != 0 {
                memory.highlighted = list::step(&enabled, memory.highlighted, keys.step);
            }
            if keys.home {
                memory.highlighted = list::first(&enabled);
            }
            if keys.end {
                memory.highlighted = list::last(&enabled);
            }
            if keys.enter {
                chosen = memory.highlighted;
            }
            if keys.escape || keys.tab {
                close = true;
            }
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        let response = ui.interact(rect, button_id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), "More"));
        ui.ctx()
            .accesskit_node_builder(button_id, |node| node.set_expanded(memory.open));
        let color = if response.hovered() || memory.open {
            theme.foreground
        } else {
            theme.muted_foreground
        };
        crate::alert::icons::ellipsis(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
            color,
        );
        if crate::keyboard_focused(&response) {
            paint::focus_ring(ui.painter(), rect, theme.shape.radius / 2.0, &theme);
        }
        if response.clicked() {
            if memory.open {
                close = true;
            } else {
                memory.open = true;
                memory.highlighted = list::first(&enabled);
            }
        }
        if memory.open && list::pressed_outside(ui.ctx(), popup_id, rect) {
            close = true;
        }
        if memory.open && !close {
            let metrics = Metrics::dropdown(&theme, Size::Small);
            let widest = levels
                .iter()
                .map(|index| {
                    crate::rich_text::no_wrap(
                        ui,
                        self.items[*index].label.clone(),
                        FontId::proportional(metrics.text_size),
                        theme.foreground,
                    )
                    .size()
                    .x
                })
                .fold(0.0, f32::max);
            let width = (widest + 2.0 * (metrics.padding_x + list::PADDING) + 2.0)
                .ceil()
                .max(128.0);
            let dropdown = list::Dropdown {
                id: popup_id,
                anchor: rect,
                width,
                padding: list::PADDING,
            };
            let entries: Vec<Entry<'_>> = levels
                .iter()
                .zip(&enabled)
                .map(|(index, enabled)| {
                    Entry::Row(Row {
                        key: *index,
                        label: &self.items[*index].label,
                        icon: None,
                        disabled: !enabled,
                        trailing: Trailing::Nothing,
                        matches: Vec::new(),
                        selected: false,
                    })
                })
                .collect();
            let highlighted = memory.highlighted;
            let output = list::show(ui, &dropdown, |ui| {
                list::rows(ui, list_id, entries, metrics, highlighted, false, 320.0)
            });
            if let Some(row) = output.and_then(|output| output.clicked) {
                chosen = Some(row);
            }
        } else {
            list::closed(ui.ctx(), popup_id);
        }
        let level = chosen
            .and_then(|row| levels.get(row).copied())
            .filter(|index| {
                let item = &self.items[*index];
                item.clickable && !item.disabled
            });
        if level.is_some() || close {
            memory.open = false;
            memory.highlighted = None;
        }
        ui.data_mut(|data| data.insert_temp(id, memory));
        level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_trail_folds_its_middle_into_an_ellipsis() {
        assert_eq!(
            crumbs(5, Some(3)),
            vec![
                Crumb::Item(0),
                Crumb::Ellipsis(1..3),
                Crumb::Item(3),
                Crumb::Item(4)
            ]
        );
        assert_eq!(
            crumbs(3, Some(3)),
            vec![Crumb::Item(0), Crumb::Item(1), Crumb::Item(2)]
        );
        assert_eq!(
            crumbs(4, Some(2)),
            vec![Crumb::Item(0), Crumb::Ellipsis(1..3), Crumb::Item(3)]
        );
        assert_eq!(crumbs(4, Some(1)).len(), 4);
        assert_eq!(crumbs(2, None).len(), 2);
    }

    #[test]
    fn clickable_makes_every_level_but_the_last_a_link() {
        let trail = Breadcrumb::new()
            .items(["Home", "Docs", "Here"])
            .clickable(true);
        let clickable: Vec<bool> = trail.items.iter().map(|item| item.clickable).collect();
        assert_eq!(clickable, vec![true, true, false]);
    }

    #[test]
    fn a_trail_is_one_twenty_point_line() {
        let mut height = 0.0;
        crate::test_ui(|ui| {
            height = Breadcrumb::new()
                .items(["Home", "Documents", "Projects", "fastframe"])
                .max_items(3)
                .show(ui)
                .response
                .rect
                .height();
        });
        assert_eq!(height, 20.0);
    }
}
