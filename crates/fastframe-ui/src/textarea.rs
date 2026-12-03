//! A multi-line text field, its frame drawn by an
//! [`InputStyle`](crate::InputStyle).

use std::borrow::Cow;

use egui::{Response, Ui};

use crate::Size;
use crate::input::{Input, InputResponse, InputStyle, Multiline};

/// A multi-line text field: gpui-kit's `Textarea`, on egui's `TextEdit`.
/// It shows a fixed number of rows, or grows with its text between a
/// minimum and a maximum, and scrolls past that. It can count characters
/// and submit on Enter, like a chat composer.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, bio: &mut String, message: &mut String) {
/// use fastframe_ui::Textarea;
///
/// ui.add(Textarea::new(bio).rows(4).char_limit(200).counter(true));
///
/// let composer = Textarea::new(message)
///     .auto_grow(1, 5)
///     .submit_on_enter(true)
///     .placeholder("Message")
///     .show(ui);
/// if composer.submitted {
///     // send, then clear
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(textarea)`"]
#[derive(Debug)]
pub struct Textarea<'a> {
    input: Input<'a>,
    multiline: Multiline,
}

impl<'a> Textarea<'a> {
    /// A text area editing `text`, three rows tall.
    pub fn new(text: &'a mut String) -> Self {
        Self {
            input: Input::new(text),
            multiline: Multiline {
                min_rows: 3,
                max_rows: Some(3),
                submit_on_enter: false,
                counter: false,
            },
        }
    }

    /// Shows exactly this many rows, scrolling past them. One row is as
    /// tall as a one-line [`Input`](crate::Input) of the same size, so it
    /// lines up with the buttons beside it.
    pub fn rows(mut self, rows: usize) -> Self {
        self.multiline.min_rows = rows.max(1);
        self.multiline.max_rows = Some(rows.max(1));
        self
    }

    /// Grows with the text from `min` rows to `max`, then scrolls.
    pub fn auto_grow(mut self, min: usize, max: usize) -> Self {
        self.multiline.min_rows = min.max(1);
        self.multiline.max_rows = Some(max.max(min).max(1));
        self
    }

    /// Enter submits ([`InputResponse::submitted`]) and Shift+Enter starts
    /// a new line.
    pub fn submit_on_enter(mut self, submit: bool) -> Self {
        self.multiline.submit_on_enter = submit;
        self
    }

    /// Shows how many characters the text holds, out of the
    /// [`Self::char_limit`] when there is one.
    pub fn counter(mut self, counter: bool) -> Self {
        self.multiline.counter = counter;
        self
    }

    /// Accepts at most this many characters.
    pub fn char_limit(mut self, limit: usize) -> Self {
        self.input = self.input.char_limit(limit);
        self
    }

    /// Names the text area's state.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.input = self.input.id_salt(salt);
        self
    }

    /// The muted hint shown while the text area is empty.
    pub fn placeholder(mut self, placeholder: impl Into<egui::WidgetText>) -> Self {
        self.input = self.input.placeholder(placeholder);
        self
    }

    /// The name screen readers announce for the text area.
    pub fn accessibility_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.input = self.input.accessibility_label(label);
        self
    }

    /// The size: padding and text size, instead of the one set around it
    /// with [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.input = self.input.size(size);
        self
    }

    /// This wide, in points. Without it the text area fills the width
    /// available.
    pub fn width(mut self, width: f32) -> Self {
        self.input = self.input.width(width);
        self
    }

    /// Draws its frame with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn InputStyle + 'static)) -> Self {
        self.input = self.input.style(style);
        self
    }

    /// Greys the text area out and ignores input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.input = self.input.disabled(disabled);
        self
    }

    /// The text can be selected and copied, but not changed.
    pub fn readonly(mut self, readonly: bool) -> Self {
        self.input = self.input.readonly(readonly);
        self
    }

    /// Draws the text area in the danger colour.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.input = self.input.invalid(invalid);
        self
    }

    /// With `false`, draws no ring when it has focus.
    pub fn focus_ring(mut self, focus_ring: bool) -> Self {
        self.input = self.input.focus_ring(focus_ring);
        self
    }

    pub(crate) fn into_input(self) -> Input<'a> {
        let mut input = self.input;
        input.multiline = Some(self.multiline);
        input
    }

    /// Shows the text area and reports what it did.
    pub fn show(self, ui: &mut Ui) -> InputResponse {
        self.into_input().show(ui)
    }
}

impl egui::Widget for Textarea<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn height(text: &str, textarea: fn(&mut String) -> Textarea<'_>) -> f32 {
        // Two frames: the scroll area learns its content's height in the
        // first.
        let ctx = egui::Context::default();
        let mut height = 0.0;
        for _ in 0..2 {
            crate::input::test_frame(&ctx, egui::RawInput::default(), |ui| {
                let mut text = text.to_owned();
                height = ui
                    .add(textarea(&mut text).id_salt("textarea").width(300.0))
                    .rect
                    .height();
            });
        }
        height
    }

    #[test]
    fn a_text_area_is_a_whole_number_of_points_tall() {
        for rows in 1..=4 {
            let tall = match rows {
                1 => height("one", |text| Textarea::new(text).rows(1)),
                2 => height("one", |text| Textarea::new(text).rows(2)),
                3 => height("one", |text| Textarea::new(text).rows(3)),
                _ => height("one", |text| Textarea::new(text).rows(4)),
            };
            assert_eq!(tall, tall.round(), "{rows} rows: {tall} points tall");
        }
    }

    #[test]
    fn a_text_area_ends_on_a_whole_pixel_in_every_look() {
        for look in [crate::Look::shadcn, crate::Look::studio] {
            for ppp in [1.0, 2.0] {
                let ctx = egui::Context::default();
                ctx.set_pixels_per_point(ppp);
                crate::set_look(&ctx, look());
                let mut rect = egui::Rect::NOTHING;
                for _ in 0..2 {
                    crate::input::test_frame(&ctx, egui::RawInput::default(), |ui| {
                        let mut text = "one".to_owned();
                        rect = ui
                            .add(Textarea::new(&mut text).rows(4).id_salt("textarea"))
                            .rect;
                    });
                }
                let pixels = rect.height() * ppp;
                assert!((pixels - pixels.round()).abs() < 0.01, "{rect:?} at {ppp}x");
            }
        }
    }

    #[test]
    fn a_one_row_text_area_is_as_tall_as_a_field() {
        let one = height("", |text| Textarea::new(text).rows(1));
        let field = crate::ControlSizes::default().heights[Size::Medium];
        assert_eq!(one, field);
        let grow = height("", |text| Textarea::new(text).auto_grow(1, 4));
        assert_eq!(grow, field);
    }

    #[test]
    fn a_fixed_text_area_keeps_its_rows() {
        let short = height("one", |text| Textarea::new(text).rows(3));
        let long = height("1\n2\n3\n4\n5\n6", |text| Textarea::new(text).rows(3));
        assert_eq!(short, long);
    }

    #[test]
    fn an_auto_growing_text_area_grows_between_its_rows() {
        fn grow(text: &mut String) -> Textarea<'_> {
            Textarea::new(text).auto_grow(1, 4)
        }
        let one = height("one", grow);
        let three = height("1\n2\n3", grow);
        let many = height("1\n2\n3\n4\n5\n6\n7\n8", grow);
        let five = height("1\n2\n3\n4\n5", grow);
        assert!(three > one);
        assert!(many > three);
        assert_eq!(many, five, "stops growing at its maximum");
    }

    #[test]
    fn rows_are_never_fewer_than_one() {
        let mut text = String::new();
        let textarea = Textarea::new(&mut text).auto_grow(0, 0).into_input();
        let multiline = textarea.multiline.unwrap();
        assert_eq!(multiline.min_rows, 1);
        assert_eq!(multiline.max_rows, Some(1));
    }
}
