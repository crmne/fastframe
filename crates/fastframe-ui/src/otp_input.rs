//! A one-time code field: one box per digit, in the shadcn look.

use std::borrow::Cow;
use std::time::Duration;

use egui::{
    CornerRadius, Event, FontId, Key, Rect, Response, Role, Sense, Shape, Ui, Vec2, WidgetInfo,
    pos2, vec2,
};

use crate::color::with_opacity;
use crate::input::{InputKind, InputState, InputStyle, glyphs, paint_frame, resolve_style};
use crate::{Size, environment, spinner, tokens};

/// How long the caret stays shown, then hidden, in seconds.
const BLINK: f64 = 0.5;

/// One edit typed into the code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Edit<'s> {
    /// Characters typed.
    Text(&'s str),
    /// Text pasted: it replaces the whole code.
    Paste(&'s str),
    /// Backspace.
    Backspace,
}

/// A digit, with full-width digits (as a Japanese IME types them) read as
/// their ASCII ones, as gpui-kit's `OtpState` reads them.
fn digit(c: char) -> Option<char> {
    if c.is_ascii_digit() {
        return Some(c);
    }
    let offset = (c as u32).checked_sub('０' as u32)?;
    char::from_digit(offset, 10)
}

/// `value` after `edit`, keeping at most `length` digits, or `None` when
/// the edit changes nothing: typing appends digits and ignores anything
/// else, Backspace removes the last, and a paste fills every box from the
/// pasted digits.
pub(crate) fn edit_value(value: &str, edit: &Edit<'_>, length: usize) -> Option<String> {
    let mut chars: Vec<char> = value.chars().collect();
    match edit {
        Edit::Backspace => {
            chars.pop()?;
        }
        Edit::Text(text) => {
            let before = chars.len();
            for c in text.chars().filter_map(digit) {
                if chars.len() >= length {
                    break;
                }
                chars.push(c);
            }
            if chars.len() == before {
                return None;
            }
        }
        Edit::Paste(text) => {
            let pasted: Vec<char> = text.chars().filter_map(digit).take(length).collect();
            if pasted.is_empty() {
                return None;
            }
            chars = pasted;
        }
    }
    Some(chars.into_iter().collect())
}

/// gpui-kit's group count, kept between one and `length`.
pub(crate) fn resolved_groups(length: usize, requested: usize) -> usize {
    requested.max(1).min(length.max(1))
}

/// The side of one box, in points: a control's height, so a code field
/// lines up with the buttons beside it.
fn cell_side(theme: &crate::Tokens, size: Size) -> f32 {
    theme.shape.controls.heights[size]
}

/// The boxes of a code `length` digits long in `groups`, from `left`.
pub(crate) fn cell_rects(origin: egui::Pos2, length: usize, groups: usize, side: f32) -> Vec<Rect> {
    let per_group = length.div_ceil(groups).max(1);
    let mut x = origin.x;
    (0..length)
        .map(|index| {
            if index > 0 {
                x += if index % per_group == 0 { 20.0 } else { 4.0 };
            }
            let rect = Rect::from_min_size(pos2(x, origin.y), Vec2::splat(side));
            x += side;
            rect
        })
        .collect()
}

/// A field for a one-time code: gpui-kit's `OtpInput`, a row of boxes,
/// one per digit. Typing fills the next box, Backspace empties the last,
/// and pasting fills them all. The boxes can be split into groups and the
/// digits masked.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, code: &mut String) {
/// use fastframe_ui::OtpInput;
///
/// let response = ui.add(OtpInput::new(code, 6).groups(2));
/// if response.changed() && code.len() == 6 {
///     // verify the code
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(otp_input)`"]
pub struct OtpInput<'a> {
    value: &'a mut String,
    length: usize,
    groups: usize,
    masked: bool,
    size: Option<Size>,
    style: Option<&'a (dyn InputStyle + 'static)>,
    disabled: bool,
    focus_ring: bool,
    id_salt: Option<egui::IdSalt>,
    label: Cow<'a, str>,
}

impl<'a> std::fmt::Debug for OtpInput<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OtpInput").finish_non_exhaustive()
    }
}

impl<'a> OtpInput<'a> {
    /// A code of `length` digits, held in `value`.
    pub fn new(value: &'a mut String, length: usize) -> Self {
        Self {
            value,
            length: length.max(1),
            groups: 1,
            masked: false,
            size: None,
            style: None,
            disabled: false,
            focus_ring: true,
            id_salt: None,
            label: Cow::Borrowed("One-time code"),
        }
    }

    /// Splits the boxes into this many groups, with a wider gap between.
    pub fn groups(mut self, groups: usize) -> Self {
        self.groups = groups;
        self
    }

    /// Shows an asterisk in place of each digit.
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// The size of the boxes, instead of the one set around it with
    /// [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Draws each box with `style` instead of the
    /// [`InputStyle`] set around it.
    pub fn style(mut self, style: &'a (dyn InputStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// Greys the field out and ignores input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// With `false`, draws no ring around the current box.
    pub fn focus_ring(mut self, focus_ring: bool) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Names the field's state.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// The name screen readers announce. "One-time code" by default.
    pub fn accessibility_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = label.into();
        self
    }
}

impl egui::Widget for OtpInput<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let enabled = ui.is_enabled() && !self.disabled;
        let size = self
            .size
            .or_else(|| environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let side = cell_side(&theme, size);
        let groups = resolved_groups(self.length, self.groups);
        let origin = ui.cursor().min;
        let cells = cell_rects(origin, self.length, groups, side);
        let width = cells.last().map_or(side, |cell| cell.right() - origin.x);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let id = self
            .id_salt
            .map_or_else(|| ui.next_auto_id(), |salt| ui.make_persistent_id(salt));
        let (_, rect) = ui.allocate_space(vec2(width, side));
        let mut response = ui.interact(rect, id, sense);
        let cells = cell_rects(rect.min, self.length, groups, side);
        if response.clicked() {
            response.request_focus();
        }
        let focused = enabled && response.has_focus();

        if focused {
            let events = ui.input(|input| input.events.clone());
            for event in &events {
                let edit = match event {
                    Event::Text(text) => Edit::Text(text),
                    Event::Paste(text) => Edit::Paste(text),
                    Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        ..
                    } => Edit::Backspace,
                    _ => continue,
                };
                if let Some(value) = edit_value(self.value, &edit, self.length) {
                    *self.value = value;
                    response.mark_changed();
                }
            }
        }

        let shown = if self.masked {
            "•".repeat(self.value.chars().count())
        } else {
            self.value.clone()
        };
        let label = self.label.clone();
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::TextInput, enabled, &label);
            info.current_text_value = Some(shown.clone());
            info
        });

        if !ui.is_rect_visible(rect) {
            return response;
        }
        let cursor = self.value.chars().count().min(self.length - 1);
        let radius = theme.shape.radius;
        let font = FontId::proportional(match size {
            Size::XSmall => 12.0,
            Size::Small | Size::Medium => 14.0,
            Size::Large => 16.0,
        });
        let mut shared = None;
        let style = resolve_style(self.style, &mut shared, ui.ctx());
        let still = spinner::reduced_motion(ui);
        let time = ui.input(|input| input.time);
        // As egui's own text cursor: none while the window is in the
        // background, so a focused field there asks for no frames.
        let window = crate::motion::window_active(ui.ctx());
        let caret_shown = window && (still || (time / BLINK) as i64 % 2 == 0);
        let painter = ui.painter();
        for (index, (cell, c)) in cells
            .iter()
            .zip(self.value.chars().map(Some).chain(std::iter::repeat(None)))
            .enumerate()
        {
            let current = focused && index == cursor;
            let behind = painter.add(Shape::Noop);
            let state = InputState {
                hovered: enabled && ui.rect_contains_pointer(*cell),
                focused: current && self.focus_ring,
                enabled,
                invalid: false,
            };
            paint_frame(
                ui,
                style,
                behind,
                *cell,
                InputKind::Code,
                size,
                state,
                radius,
                self.focus_ring,
            );
            match c {
                Some(_) if self.masked => {
                    let icon = Rect::from_center_size(
                        cell.center(),
                        Vec2::splat(theme.shape.controls.icon_sizes[size]),
                    );
                    let color = if enabled {
                        theme.secondary.foreground
                    } else {
                        theme.muted_foreground
                    };
                    glyphs::asterisk(painter, icon, color);
                }
                Some(c) => {
                    let color = if enabled {
                        theme.foreground
                    } else {
                        with_opacity(theme.muted_foreground, 0.5)
                    };
                    let galley = painter.layout_no_wrap(c.to_string(), font.clone(), color);
                    let ppp = ui.pixels_per_point();
                    let x = ((cell.center().x - galley.size().x / 2.0) * ppp).round() / ppp;
                    let y = crate::paint::text_top(ui.ctx(), cell.center().y, &galley);
                    painter.galley(pos2(x, y), galley, color);
                }
                None if current && caret_shown => {
                    let caret = Rect::from_center_size(cell.center(), vec2(3.0, 16.0));
                    painter.rect_filled(caret, CornerRadius::ZERO, theme.caret);
                }
                None => {}
            }
        }
        if focused && window && !still {
            let until_toggle = BLINK - time % BLINK;
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(until_toggle));
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_appends_digits_and_stops_at_the_length() {
        assert_eq!(
            edit_value("12", &Edit::Text("3"), 4).as_deref(),
            Some("123")
        );
        assert_eq!(
            edit_value("12", &Edit::Text("３"), 4).as_deref(),
            Some("123")
        );
        assert_eq!(edit_value("1234", &Edit::Text("5"), 4), None);
        assert_eq!(edit_value("12", &Edit::Text("a"), 4), None);
        assert_eq!(
            edit_value("12", &Edit::Text("3a45"), 4).as_deref(),
            Some("1234")
        );
    }

    #[test]
    fn backspace_empties_the_last_box() {
        assert_eq!(edit_value("12", &Edit::Backspace, 4).as_deref(), Some("1"));
        assert_eq!(edit_value("", &Edit::Backspace, 4), None);
    }

    #[test]
    fn a_paste_fills_every_box() {
        assert_eq!(
            edit_value("9", &Edit::Paste("123-456"), 6).as_deref(),
            Some("123456")
        );
        assert_eq!(
            edit_value("", &Edit::Paste(" 12345678 "), 6).as_deref(),
            Some("123456")
        );
        assert_eq!(edit_value("12", &Edit::Paste("code"), 6), None);
    }

    #[test]
    fn group_counts_are_clamped() {
        assert_eq!(resolved_groups(6, 0), 1);
        assert_eq!(resolved_groups(6, 20), 6);
        assert_eq!(resolved_groups(0, 0), 1);
        assert_eq!(resolved_groups(5, 2), 2);
    }

    #[test]
    fn groups_are_set_apart() {
        let cells = cell_rects(egui::Pos2::ZERO, 6, 2, 32.0);
        let gaps: Vec<f32> = cells
            .windows(2)
            .map(|pair| pair[1].left() - pair[0].right())
            .collect();
        assert_eq!(gaps, vec![4.0, 4.0, 20.0, 4.0, 4.0]);
    }

    #[test]
    fn typing_into_a_focused_field_fills_it() {
        let ctx = egui::Context::default();
        let mut code = String::new();
        let frame = |events: Vec<Event>, code: &mut String| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                let response = ui.add(OtpInput::new(code, 4));
                ui.memory_mut(|memory| memory.request_focus(response.id));
            });
        };
        frame(Vec::new(), &mut code);
        frame(
            vec![Event::Text("4".into()), Event::Text("2".into())],
            &mut code,
        );
        assert_eq!(code, "42");
        frame(vec![Event::Paste("9876".into())], &mut code);
        assert_eq!(code, "9876");
    }
}
