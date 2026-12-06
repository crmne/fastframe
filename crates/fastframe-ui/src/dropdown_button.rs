//! Dropdown buttons: a button that opens a menu, whole or split into a
//! main action and a caret.

use std::borrow::Cow;

use egui::{Color32, Painter, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo};

use crate::alert::icons;
use crate::button::{Corners, Edges};
use crate::color::with_opacity;
use crate::{Button, Menu, MenuUi, tokens};

/// A button that opens a [`Menu`]. [`DropdownButton::new`] adds a caret
/// after the button's label and opens the menu from the whole button;
/// [`DropdownButton::split`] keeps the button as the main action and
/// opens the menu from a caret beside it. The caret works while the main
/// action is disabled (Solco, TonePush).
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Button, DropdownButton};
///
/// DropdownButton::new(Button::new("Options")).show(ui, |menu| {
///     menu.item("Rename");
///     menu.item("Duplicate");
/// });
///
/// let export = DropdownButton::split(Button::primary("Export")).show(ui, |menu| {
///     menu.item("Export all rows (.csv)");
///     menu.item("Download report (.pdf)");
/// });
/// if export.clicked() {
///     // export the current view
/// }
/// # }
/// ```
#[must_use = "show it with `dropdown.show(ui, |menu| ...)`"]
#[derive(Debug)]
pub struct DropdownButton<'a> {
    button: Button<'a>,
    split: bool,
    menu: Menu,
    menu_label: Cow<'a, str>,
    disabled: bool,
}

/// What a [`DropdownButton`] did this frame.
#[derive(Debug)]
pub struct DropdownButtonResponse<R> {
    /// The button, or the main half of a split one.
    pub response: Response,
    /// The caret half of a split button; the whole button otherwise.
    pub caret: Response,
    /// What the menu's closure returned, while it is open.
    pub inner: Option<R>,
}

impl<R> DropdownButtonResponse<R> {
    /// Whether the main action was clicked: the main half of a split
    /// button. Always `false` for a whole dropdown button, whose click
    /// opens the menu.
    pub fn clicked(&self) -> bool {
        self.response.clicked() && self.response.id != self.caret.id
    }
}

impl<'a> DropdownButton<'a> {
    /// `button` with a caret after its label, opening the menu.
    pub fn new(button: Button<'a>) -> Self {
        Self {
            button,
            split: false,
            menu: Menu::new(),
            menu_label: Cow::Borrowed("More options"),
            disabled: false,
        }
    }

    /// `button` as the main action, with a caret beside it opening the
    /// menu, in the button's colours and size.
    pub fn split(button: Button<'a>) -> Self {
        Self {
            split: true,
            ..Self::new(button)
        }
    }

    /// The menu's placement, width and other options.
    pub fn menu(mut self, menu: Menu) -> Self {
        self.menu = menu;
        self
    }

    /// What a screen reader calls a split button's caret, instead of
    /// "More options".
    pub fn menu_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.menu_label = label.into();
        self
    }

    /// Greys out the main action and the caret. Disable only the main
    /// action with [`Button::disabled`] to keep the caret live.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows the button, and the menu while it is open.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut MenuUi<'_>) -> R,
    ) -> DropdownButtonResponse<R> {
        // The app's own id, when it gave the menu one, so it can open,
        // close or read the menu by it.
        let menu_id = self
            .menu
            .given_id()
            .unwrap_or_else(|| ui.next_auto_id().with("fastframe-dropdown-menu"));
        let open = crate::menu::is_open(ui.ctx(), menu_id);
        let menu = self.menu.id(menu_id);
        let mut button = self.button;
        if self.disabled {
            button = button.disabled(true);
        }

        if !self.split {
            if open {
                button = button.selected(true);
            }
            let response = ui.add(button.glyph(caret, true));
            let inner = menu.show(&response, add);
            return DropdownButtonResponse {
                caret: response.clone(),
                response,
                inner,
            };
        }

        // Halves that read as one button (a ghost, link or plain style)
        // measure as the whole button would: the label's padding before
        // it, the look's gap between the label and the chevron, and the
        // padding after the chevron. Halves split by a line or a border
        // keep their own padding, the caret a square.
        let look = button.look_parts();
        let size = look
            .3
            .or_else(|| crate::environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let seamless = button.resolved_style(ui.ctx()).seamless_split();
        let gap = tokens(ui.ctx()).shape.controls.gaps[size];
        let before = (gap / 2.0).floor();
        let (main_trailing, caret_leading) = if seamless {
            (Some(before), Some(gap - before))
        } else {
            (None, None)
        };
        // While the menu is open the whole button is held down, both
        // halves in the one selected fill, as a whole dropdown button is.
        let button = if open { button.selected(true) } else { button };
        let main = button
            .padding_sides(None, main_trailing)
            .corners(Corners {
                top_left: true,
                top_right: false,
                bottom_left: true,
                bottom_right: false,
            })
            .edges(Edges::ALL);
        let caret_button = Button::glyph_only(caret)
            .with_look_parts(look)
            .padding_sides(caret_leading, None)
            .selected(open)
            .disabled(self.disabled)
            .corners(Corners {
                top_left: false,
                top_right: true,
                bottom_left: false,
                bottom_right: true,
            })
            .edges(Edges {
                left: false,
                top: true,
                right: true,
                bottom: true,
            });
        let height = tokens(ui.ctx()).shape.controls.heights[size];
        let (response, caret_response) = crate::paint::row(ui, height, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            (ui.add(main), ui.add(caret_button))
        })
        .inner;
        let enabled = ui.is_enabled() && !self.disabled;
        let label = self.menu_label;
        caret_response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &label));

        let probe = Button::glyph_only(caret)
            .with_look_parts(look)
            .padding_sides(caret_leading, None)
            .disabled(self.disabled);
        let style = probe.resolved_style(ui.ctx());
        let configuration = probe.configuration(ui, caret_response.rect);
        if let Some(color) = style.split_divider(&tokens(ui.ctx()), &configuration) {
            let rect = caret_response.rect;
            let inset = (rect.height() / 4.0).round();
            ui.painter().vline(
                rect.left(),
                (rect.top() + inset)..=(rect.bottom() - inset),
                Stroke::new(1.0, color),
            );
        }

        let anchor = response.rect.union(caret_response.rect);
        // One control of two buttons, as a button group is: screen readers
        // hear the halves as one group.
        ui.interact(anchor, caret_response.id.with("split"), Sense::hover())
            .widget_info(|| WidgetInfo::new(Role::Group));
        let inner = menu.show_beside(&caret_response, anchor, add);
        DropdownButtonResponse {
            response,
            caret: caret_response,
            inner,
        }
    }
}

/// The default dropdown caret: a chevron in the button's text colour at
/// 75%.
pub(crate) fn caret(painter: &Painter, rect: Rect, color: Color32) {
    icons::chevron_down(painter, rect, with_opacity(color, 0.75));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tokens;

    #[test]
    fn only_filled_split_buttons_draw_a_divider() {
        use crate::button::{Scheme, split_divider};
        let theme = Tokens::light();
        let primary = split_divider(&theme, Scheme::Primary, true);
        assert_eq!(
            primary,
            Some(with_opacity(theme.button.primary.foreground, 0.35))
        );
        assert_eq!(split_divider(&theme, Scheme::Default, true), None);
        assert_eq!(split_divider(&theme, Scheme::Ghost, true), None);
    }

    #[test]
    fn a_seamless_split_button_measures_as_the_whole_one() {
        let mut shown = Vec::new();
        crate::test_ui(|ui| {
            let whole = DropdownButton::new(Button::ghost("Open")).show(ui, |menu| {
                menu.item("CSV");
            });
            let split = DropdownButton::split(Button::ghost("Open")).show(ui, |menu| {
                menu.item("CSV");
            });
            let filled = DropdownButton::split(Button::primary("Export")).show(ui, |menu| {
                menu.item("CSV");
            });
            shown.push((
                whole.response.rect,
                split.response.rect,
                split.caret.rect,
                filled.caret.rect,
            ));
        });
        let (whole, main, caret, filled) = shown[0];
        assert_eq!(main.right(), caret.left());
        assert_eq!(caret.height(), 36.0);
        // Half the gap after the label, half before the chevron, then the
        // padding: 4 + 16 + 16.
        assert_eq!(caret.width(), 36.0);
        assert_eq!(main.union(caret).width(), whole.width());
        // Split by a line, the caret is a square of its own.
        assert_eq!(filled.size(), egui::vec2(36.0, 36.0));
    }

    /// The fills painted in `half` that cover most of it: what it reads as.
    fn fills_in(shapes: &[egui::Shape], half: egui::Rect) -> Vec<Color32> {
        let mut fills: Vec<Color32> = shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(rect)
                    if rect.fill.a() > 0
                        && rect.blur_width == 0.0
                        && half.expand(0.5).contains_rect(rect.rect)
                        && rect.rect.area() > half.area() * 0.3 =>
                {
                    Some(rect.fill)
                }
                _ => None,
            })
            .collect();
        fills.sort_by_key(|color| color.to_array());
        fills.dedup();
        fills
    }

    fn flatten(shape: egui::Shape, into: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    flatten(shape, into);
                }
            }
            shape => into.push(shape),
        }
    }

    /// A filled split button draws one line between its halves in every
    /// look: Studio, whose halves keep their outlines, draws none more.
    #[test]
    fn a_split_button_draws_one_divider_at_most() {
        use crate::geometry_tests::LOOKS;
        for (look_name, look) in LOOKS {
            let ctx = egui::Context::default();
            crate::look::set_look_in(&ctx, look(), false);
            let mut lines = 0;
            for _ in 0..2 {
                let mut caret = egui::Rect::NOTHING;
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    caret = DropdownButton::split(Button::primary("Run"))
                        .show(ui, |menu| {
                            menu.item("Run release");
                        })
                        .caret
                        .rect;
                });
                output.textures_delta.clear();
                let mut shapes = Vec::new();
                for clipped in output.shapes {
                    flatten(clipped.shape, &mut shapes);
                }
                lines = shapes
                    .iter()
                    .filter(|shape| {
                        matches!(shape, egui::Shape::LineSegment { points, .. }
                            if (points[0].x - caret.left()).abs() < 1.0
                                && (points[1].x - caret.left()).abs() < 1.0)
                    })
                    .count();
            }
            let expected = usize::from(look_name != "Studio");
            assert_eq!(lines, expected, "{look_name}");
        }
    }

    #[test]
    fn an_open_split_button_is_held_down_whole_in_every_look_and_tint() {
        use crate::Tint;
        use crate::geometry_tests::LOOKS;
        let tints = [
            ("primary", None),
            ("danger", Some(Tint::Danger)),
            ("warning", Some(Tint::Warning)),
            ("success", Some(Tint::Success)),
            ("info", Some(Tint::Info)),
        ];
        let mut failures = Vec::new();
        for (look_name, look) in LOOKS {
            for dark in [false, true] {
                for (tint_name, tint) in tints {
                    let ctx = egui::Context::default();
                    crate::look::set_look_in(&ctx, look(), dark);
                    ctx.global_style_mut(|style| style.animation_time = 0.0);
                    let halves = std::cell::Cell::new((egui::Rect::NOTHING, egui::Rect::NOTHING));
                    let open = std::cell::Cell::new(false);
                    let run = |events: Vec<egui::Event>| {
                        let input = egui::RawInput {
                            events,
                            ..Default::default()
                        };
                        let mut output = ctx.run_ui(input, |ui| {
                            let button = match tint {
                                Some(tint) => Button::new("Delete").tint(tint),
                                None => Button::primary("Delete"),
                            };
                            let shown = DropdownButton::split(button).show(ui, |menu| {
                                menu.item("Delete all");
                            });
                            halves.set((shown.response.rect, shown.caret.rect));
                            open.set(shown.inner.is_some());
                        });
                        output.textures_delta.clear();
                        let mut shapes = Vec::new();
                        for clipped in output.shapes {
                            flatten(clipped.shape, &mut shapes);
                        }
                        shapes
                    };
                    let closed = run(Vec::new());
                    let (main, caret) = halves.get();
                    let at = caret.center();
                    let press = |pressed| egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    };
                    run(vec![egui::Event::PointerMoved(at), press(true)]);
                    run(vec![press(false)]);
                    let shapes = run(Vec::new());
                    let what = format!(
                        "{tint_name} split button in {look_name} {}",
                        if dark { "dark" } else { "light" }
                    );
                    if !open.get() {
                        failures.push(format!("{what}: the menu did not open"));
                        continue;
                    }
                    let (main_fills, caret_fills) =
                        (fills_in(&shapes, main), fills_in(&shapes, caret));
                    if main_fills.is_empty() || main_fills != caret_fills {
                        failures.push(format!(
                            "{what}: the main half reads {main_fills:?}, the caret {caret_fills:?}"
                        ));
                    }
                    if main_fills == fills_in(&closed, main) {
                        failures.push(format!("{what}: the main half is not held down"));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// TonePush's Keep split button opens its menu by its own id, from
    /// code: the menu keeps the id the app gave it.
    #[test]
    fn a_dropdown_menu_keeps_the_id_the_app_gives_it() {
        use std::cell::Cell;
        let ctx = egui::Context::default();
        let id = egui::Id::NULL.with("keep menu");
        let open = Cell::new(false);
        let run = |open_it: bool| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                if open_it {
                    Menu::open_at(ui.ctx(), id, egui::pos2(40.0, 40.0));
                }
                for split in [true, false] {
                    let button = if split {
                        DropdownButton::split(Button::primary("Keep"))
                    } else {
                        DropdownButton::new(Button::new("More"))
                    };
                    let menu_id = if split { id } else { id.with("other") };
                    let shown = button.menu(Menu::new().id(menu_id)).show(ui, |menu| {
                        menu.item("Keep both");
                    });
                    if split {
                        open.set(shown.inner.is_some());
                    }
                }
            });
            output.textures_delta.clear();
        };
        run(false);
        assert!(!open.get());
        run(true);
        run(false);
        assert!(open.get(), "the menu opened by its id is drawn");
        assert!(egui::Popup::is_id_open(&ctx, id));
    }

    #[test]
    fn the_caret_stays_live_while_the_main_action_is_disabled() {
        use std::cell::Cell;
        let ctx = egui::Context::default();
        let caret = Cell::new(egui::Rect::NOTHING);
        let open = Cell::new(false);
        let main_clicked = Cell::new(false);
        let run = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output =
                ctx.run_ui(input, |ui| {
                    let shown = DropdownButton::split(Button::primary("Export").disabled(true))
                        .show(ui, |menu| {
                            menu.item("CSV");
                        });
                    caret.set(shown.caret.rect);
                    open.set(shown.inner.is_some());
                    main_clicked.set(main_clicked.get() || shown.clicked());
                });
            output.textures_delta.clear();
        };
        run(Vec::new());
        let at = caret.get().center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run(vec![egui::Event::PointerMoved(at), press(true)]);
        run(vec![press(false)]);
        assert!(open.get());
        assert!(!main_clicked.get());
    }
}
