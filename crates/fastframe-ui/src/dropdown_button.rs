//! Dropdown buttons: a button that opens a menu, whole or split into a
//! main action and a caret, as gpui-kit's `DropdownButton`.

use egui::{Color32, Painter, Rect, Response, Role, Stroke, Ui, WidgetInfo};

use crate::alert::icons;
use crate::button::{Corners, Edges};
use crate::color::with_opacity;
use crate::{Button, Menu, MenuUi, theme};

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
pub struct DropdownButton<'a> {
    button: Button<'a>,
    split: bool,
    menu: Menu,
    menu_label: String,
    disabled: bool,
}

/// What a [`DropdownButton`] did this frame.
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
            menu_label: "More options".to_owned(),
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
    pub fn menu_label(mut self, label: impl Into<String>) -> Self {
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
        let menu_id = ui.next_auto_id().with("fastframe-dropdown-menu");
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
        let gap = theme(ui.ctx()).shape.controls.gap(size);
        let before = (gap / 2.0).floor();
        let (main_trailing, caret_leading) = if seamless {
            (Some(before), Some(gap - before))
        } else {
            (None, None)
        };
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
        let height = theme(ui.ctx()).shape.controls.height(size);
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
        if let Some(color) = style.split_divider(&theme(ui.ctx()), &configuration) {
            let rect = caret_response.rect;
            let inset = (rect.height() / 4.0).round();
            ui.painter().vline(
                rect.left(),
                (rect.top() + inset)..=(rect.bottom() - inset),
                Stroke::new(1.0, color),
            );
        }

        let anchor = response.rect.union(caret_response.rect);
        let inner = menu.show_beside(&caret_response, anchor, add);
        DropdownButtonResponse {
            response,
            caret: caret_response,
            inner,
        }
    }
}

/// gpui-kit's dropdown caret: a chevron in the button's text colour at
/// 75%.
fn caret(painter: &Painter, rect: Rect, color: Color32) {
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
        assert_eq!(caret.height(), 32.0);
        // Half the gap after the label, half before the chevron, then the
        // padding: 3 + 16 + 10.
        assert_eq!(caret.width(), 29.0);
        assert_eq!(main.union(caret).width(), whole.width());
        // Split by a line, the caret is a square of its own.
        assert_eq!(filled.size(), egui::vec2(32.0, 32.0));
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
