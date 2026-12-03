//! A button that copies a value, in the shadcn look.

use std::borrow::Cow;
use std::time::Duration;

use egui::{Response, Role, Ui, WidgetInfo, WidgetText};

use crate::button::{Button, GlyphFn};
use crate::input::glyphs;
use crate::{Size, alert};

/// How long the check shows after a copy, in seconds (gpui-kit's two).
const CHECK_SECONDS: f64 = 2.0;

/// Whether the check still shows at `now`, for a copy made at `copied_at`.
pub(crate) fn shows_check(copied_at: Option<f64>, now: f64) -> bool {
    copied_at.is_some_and(|at| now >= at && now - at < CHECK_SECONDS)
}

/// A ghost button with a copy icon that puts a value on the clipboard,
/// through egui's [`egui::Context::copy_text`], and shows a check for two
/// seconds after: gpui-kit's `Clipboard`. As there, a click while the
/// check shows copies nothing again.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, command: &str) {
/// use fastframe_ui::Clipboard;
///
/// ui.label(command);
/// ui.add(Clipboard::new(command).tooltip("Copy command"));
/// ui.add(Clipboard::new("https://example.com").label("Copy link"));
/// # }
/// ```
#[must_use = "add it with `ui.add(clipboard)`"]
#[derive(Debug)]
pub struct Clipboard<'a> {
    value: Cow<'a, str>,
    label: Option<WidgetText>,
    tooltip: Option<WidgetText>,
    accessibility_label: Option<Cow<'a, str>>,
    size: Size,
    id_salt: Option<egui::IdSalt>,
}

impl<'a> Clipboard<'a> {
    /// A button copying `value`.
    pub fn new(value: impl Into<Cow<'a, str>>) -> Self {
        Self {
            value: value.into(),
            label: None,
            tooltip: None,
            accessibility_label: None,
            size: Size::XSmall,
            id_salt: None,
        }
    }

    /// A label after the icon.
    pub fn label(mut self, label: impl Into<WidgetText>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Text shown on hover.
    pub fn tooltip(mut self, tooltip: impl Into<WidgetText>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// The name screen readers announce. "Copy" for a button without a
    /// label.
    pub fn accessibility_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The size. Extra small by default, as in gpui-kit.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Names the button's state, so the check stays with this button.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }
}

impl egui::Widget for Clipboard<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        // The button takes the next automatic id; its state lives beside it.
        let id = self
            .id_salt
            .map_or_else(|| ui.next_auto_id(), |salt| ui.make_persistent_id(salt));
        let key = id.with("copied");
        let now = ui.input(|input| input.time);
        let copied_at = ui.data(|data| data.get_temp::<f64>(key));
        let copied = shows_check(copied_at, now);
        let glyph: GlyphFn = if copied {
            alert::icons::check
        } else {
            glyphs::copy
        };
        let button = match self.label.clone() {
            Some(label) => Button::new(label).glyph(glyph, false),
            None => Button::glyph_only(glyph),
        };
        let response = ui.add(button.style(&crate::button_styles::Ghost).size(self.size));

        let label = self.accessibility_label.clone().unwrap_or_else(|| {
            self.label.as_ref().map_or(Cow::Borrowed("Copy"), |label| {
                Cow::Owned(label.text().to_owned())
            })
        });
        let enabled = ui.is_enabled();
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::Button, enabled, &label);
            info.selected = copied.then_some(true);
            info
        });

        if response.clicked() && !copied {
            ui.ctx().copy_text(self.value.into_owned());
            ui.data_mut(|data| data.insert_temp(key, now));
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(CHECK_SECONDS));
        } else if let Some(at) = copied_at.filter(|_| copied) {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(CHECK_SECONDS - (now - at)));
        }
        match self.tooltip {
            Some(tooltip) => response.on_hover_text(tooltip),
            None => response,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_shows_for_two_seconds() {
        assert!(!shows_check(None, 5.0));
        assert!(shows_check(Some(5.0), 5.0));
        assert!(shows_check(Some(5.0), 6.9));
        assert!(!shows_check(Some(5.0), 7.0));
        assert!(!shows_check(Some(5.0), 4.0));
    }

    #[test]
    fn clicking_copies_the_value_through_egui() {
        let ctx = egui::Context::default();
        let mut rect = egui::Rect::NOTHING;
        let frame = |events: Vec<egui::Event>, rect: &mut egui::Rect| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                *rect = ui.add(Clipboard::new("secret-value")).rect;
            })
            .commands
        };
        frame(Vec::new(), &mut rect);
        let at = rect.center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(at), press(true)], &mut rect);
        let commands = frame(vec![press(false)], &mut rect);
        assert!(
            commands
                .iter()
                .any(|command| *command == egui::OutputCommand::CopyText("secret-value".into())),
            "{commands:?}"
        );
    }
}
