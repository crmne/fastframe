//! Pagination: previous and next buttons around the page numbers, with
//! ellipses for the pages in between, as gpui-kit's `Pagination`.

use std::ops::Range;

use egui::{Frame, Response, Role, Sense, Ui, WidgetInfo};

use crate::alert::icons;
use crate::{Button, Size, Tooltip, TooltipPlacement, button_styles};

/// The most pages an ellipsis menu lists.
const MAX_ELLIPSIS_MENU_PAGES: usize = 100;

/// Page navigation: Previous, the page numbers and Next. Pages count from
/// 1; with many pages the ones far from the current page fold into an
/// ellipsis that opens a menu of them.
///
/// The response is marked changed when the page changes.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, page: &mut usize) {
/// use fastframe_ui::Pagination;
///
/// if ui.add(Pagination::new(page, 10)).changed() {
///     // load the page
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(pagination)`"]
#[derive(Debug)]
pub struct Pagination<'a> {
    page: &'a mut usize,
    total_pages: usize,
    visible_pages: usize,
    compact: bool,
    size: Size,
    disabled: bool,
}

impl<'a> Pagination<'a> {
    /// Navigation over `total_pages` pages, with the current one, from 1,
    /// in `page`.
    pub fn new(page: &'a mut usize, total_pages: usize) -> Self {
        Self {
            page,
            total_pages,
            visible_pages: 5,
            compact: false,
            size: Size::Medium,
            disabled: false,
        }
    }

    /// How many page buttons show, counting the first and last, before
    /// the rest fold into ellipses. At least 5, the default.
    pub fn visible_pages(mut self, pages: usize) -> Self {
        self.visible_pages = pages;
        self
    }

    /// Only the previous and next buttons, as icons.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// The size of the buttons.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Greys every button out and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// One slot in the page list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PageItem {
    /// A page button.
    Page(usize),
    /// An ellipsis standing for these pages.
    Ellipsis(Range<usize>),
}

/// The page list gpui-kit shows: the first and last page always, the
/// current page with its neighbours, and an ellipsis for each run of
/// pages left out. Nothing for a single page.
pub(crate) fn page_items(current: usize, total: usize, visible: usize) -> Vec<PageItem> {
    if total <= 1 {
        return Vec::new();
    }
    let current = current.clamp(1, total);
    let visible = visible.max(5);
    if total <= visible {
        return (1..=total).map(PageItem::Page).collect();
    }
    let side = (visible - 3) / 2;
    let start = if current <= side + 1 {
        2
    } else if current > total - side - 1 {
        total - side - 1
    } else {
        current - side
    };
    let end = if current >= total - side {
        total - 1
    } else if current <= side + 1 {
        side + 2
    } else {
        current + side
    };
    let mut items = vec![PageItem::Page(1)];
    if start > 2 {
        items.push(PageItem::Ellipsis(2..start));
    }
    items.extend((start..=end).map(PageItem::Page));
    if end < total - 1 {
        items.push(PageItem::Ellipsis(end + 1..total));
    }
    items.push(PageItem::Page(total));
    items
}

/// The pages an ellipsis menu lists: all of them, or the 100 nearest the
/// current page.
pub(crate) fn ellipsis_menu_pages(hidden: Range<usize>, current: usize) -> Range<usize> {
    if hidden.len() <= MAX_ELLIPSIS_MENU_PAGES {
        hidden
    } else if hidden.start > current {
        hidden.start..hidden.start + MAX_ELLIPSIS_MENU_PAGES
    } else {
        hidden.end - MAX_ELLIPSIS_MENU_PAGES..hidden.end
    }
}

impl egui::Widget for Pagination<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let total = self.total_pages.max(1);
        let current = (*self.page).clamp(1, total);
        let disabled = self.disabled || !ui.is_enabled();
        let size = self.size;
        let mut target = None;
        let id = ui.next_auto_id();

        // No margin of its own: its first and last buttons are its edges,
        // so it lines up with the table or list above it.
        let shown = Frame::new().show(ui, |ui| {
            crate::paint::left_to_right(ui, |ui| {
                let space = crate::theme::spacing(ui.ctx());
                ui.spacing_mut().item_spacing.x = space.xsmall;
                let previous = (!disabled && current > 1).then(|| current - 1);
                let next = (!disabled && current < total).then(|| current + 1);

                let button = if self.compact {
                    Button::glyph_only(icons::chevron_left)
                } else {
                    Button::new("Previous").glyph(icons::chevron_left, false)
                };
                let response = ui.add(nav(button, size, previous.is_none()));
                let response = Tooltip::new("Previous")
                    .placement(TooltipPlacement::Top)
                    .show(response);
                if response.clicked() {
                    target = previous;
                }

                if !self.compact {
                    for item in page_items(current, total, self.visible_pages) {
                        match item {
                            PageItem::Page(page) => {
                                let selected = page == current;
                                let style: &dyn crate::ButtonStyle = if selected {
                                    &button_styles::Outline
                                } else {
                                    &button_styles::Ghost
                                };
                                let button = Button::new(page.to_string())
                                    .style(style)
                                    .size(size)
                                    .compact()
                                    .min_width(crate::tokens(ui.ctx()).shape.controls.heights[size])
                                    .disabled(disabled);
                                if ui.add(button).clicked() && !selected {
                                    target = Some(page);
                                }
                            }
                            PageItem::Ellipsis(hidden) => {
                                let response = ui.add(
                                    Button::glyph_only(icons::ellipsis)
                                        .style(&crate::button_styles::Ghost)
                                        .size(size)
                                        .compact()
                                        .disabled(disabled),
                                );
                                let pages = ellipsis_menu_pages(hidden, current);
                                egui::Popup::menu(&response).show(|ui| {
                                    egui::ScrollArea::vertical()
                                        .max_height(240.0)
                                        .show(ui, |ui| {
                                            let space = crate::theme::spacing(ui.ctx());
                                            ui.spacing_mut().item_spacing.y = space.xxsmall;
                                            for page in pages {
                                                let item = Button::ghost(page.to_string())
                                                    .small()
                                                    .min_width(55.0)
                                                    .selected(page == current);
                                                if ui.add(item).clicked() {
                                                    target = Some(page);
                                                    ui.close();
                                                }
                                            }
                                        });
                                });
                            }
                        }
                    }
                }

                let button = if self.compact {
                    Button::glyph_only(icons::chevron_right)
                } else {
                    Button::new("Next").glyph(icons::chevron_right, true)
                };
                let response = ui.add(nav(button, size, next.is_none()));
                let response = Tooltip::new("Next")
                    .placement(TooltipPlacement::Top)
                    .show(response);
                if response.clicked() {
                    target = next;
                }
            });
        });

        let mut response = ui.interact(shown.response.rect, id, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Navigation, !disabled, "Pagination"));
        if let Some(page) =
            target.filter(|&page| !disabled && page != current && (1..=total).contains(&page))
        {
            *self.page = page;
            response.mark_changed();
        } else if *self.page != current {
            // Keep the caller's page in range.
            *self.page = current;
        }
        response
    }
}

/// A previous or next button: ghost and compact, disabled when there is
/// no page that way.
fn nav(button: Button<'static>, size: Size, disabled: bool) -> Button<'static> {
    button
        .style(&crate::button_styles::Ghost)
        .size(size)
        .compact()
        .disabled(disabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use PageItem::{Ellipsis, Page};

    #[test]
    fn at_the_end_of_a_right_to_left_row_it_still_reads_left_to_right() {
        let ctx = egui::Context::default();
        let mut page = 2;
        let mut shapes = Vec::new();
        for _ in 0..4 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(Pagination::new(&mut page, 3));
                });
            });
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        let mut lefts = std::collections::HashMap::new();
        let mut stack: Vec<egui::Shape> = shapes.into_iter().map(|clipped| clipped.shape).collect();
        while let Some(shape) = stack.pop() {
            match shape {
                egui::Shape::Vec(shapes) => stack.extend(shapes),
                egui::Shape::Text(text) => {
                    lefts.insert(text.galley.job.text.clone(), text.pos.x);
                }
                _ => {}
            }
        }
        assert!(lefts["Previous"] < lefts["1"], "{lefts:?}");
        assert!(lefts["1"] < lefts["3"], "{lefts:?}");
        assert!(lefts["3"] < lefts["Next"], "{lefts:?}");
    }

    #[test]
    fn the_bar_ends_at_its_buttons() {
        let ctx = egui::Context::default();
        let mut rects = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        for _ in 0..3 {
            let mut page = 1;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                rects.0 = ui.add(Pagination::new(&mut page, 3)).rect;
                rects.1 = ui.min_rect();
            });
            output.textures_delta.clear();
        }
        assert_eq!(rects.0.left(), rects.1.left(), "{rects:?}");
        let medium = crate::tokens(&ctx).shape.controls.heights[Size::Medium];
        assert_eq!(rects.0.height(), medium, "{rects:?}");
    }

    #[test]
    fn a_single_page_has_no_page_buttons() {
        assert!(page_items(1, 0, 5).is_empty());
        assert!(page_items(1, 1, 5).is_empty());
    }

    #[test]
    fn few_pages_all_show() {
        assert_eq!(page_items(2, 5, 5), (1..=5).map(Page).collect::<Vec<_>>());
        assert_eq!(page_items(1, 2, 5), vec![Page(1), Page(2)]);
    }

    #[test]
    fn the_first_pages_fold_the_end() {
        assert_eq!(
            page_items(1, 10, 5),
            vec![Page(1), Page(2), Page(3), Ellipsis(4..10), Page(10)]
        );
        assert_eq!(
            page_items(2, 10, 5),
            vec![Page(1), Page(2), Page(3), Ellipsis(4..10), Page(10)]
        );
    }

    #[test]
    fn the_last_pages_fold_the_start() {
        assert_eq!(
            page_items(10, 10, 5),
            vec![Page(1), Ellipsis(2..8), Page(8), Page(9), Page(10)]
        );
        assert_eq!(
            page_items(9, 10, 5),
            vec![Page(1), Ellipsis(2..8), Page(8), Page(9), Page(10)]
        );
    }

    #[test]
    fn a_middle_page_folds_both_sides() {
        assert_eq!(
            page_items(5, 10, 5),
            vec![
                Page(1),
                Ellipsis(2..4),
                Page(4),
                Page(5),
                Page(6),
                Ellipsis(7..10),
                Page(10)
            ]
        );
        assert_eq!(
            page_items(5, 10, 7),
            vec![
                Page(1),
                Ellipsis(2..3),
                Page(3),
                Page(4),
                Page(5),
                Page(6),
                Page(7),
                Ellipsis(8..10),
                Page(10)
            ]
        );
    }

    #[test]
    fn out_of_range_pages_and_small_windows_are_clamped() {
        assert_eq!(page_items(0, 10, 5), page_items(1, 10, 5));
        assert_eq!(page_items(20, 10, 5), page_items(10, 10, 5));
        assert_eq!(page_items(5, 10, 1), page_items(5, 10, 5));
    }

    #[test]
    fn long_ellipses_list_the_pages_nearest_the_current_one() {
        assert_eq!(ellipsis_menu_pages(2..8, 1), 2..8);
        assert_eq!(ellipsis_menu_pages(4..10_000, 1), 4..104);
        assert_eq!(ellipsis_menu_pages(2..9_997, 10_000), 9_897..9_997);
    }

    #[test]
    fn the_caller_page_is_kept_in_range() {
        let mut page = 42;
        crate::test_ui(|ui| {
            let response = ui.add(Pagination::new(&mut page, 10));
            assert!(!response.changed());
        });
        assert_eq!(page, 10);
    }
}
