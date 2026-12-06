//! Form layout in the shadcn look: labelled fields with descriptions and
//! errors, stacked or with a label column, in one or more columns.

use egui::{
    Align, FontId, Layout, Rect, Response, Role, Sense, Ui, UiBuilder, WidgetInfo, WidgetText,
    pos2, vec2,
};

use crate::input::input_height;
use crate::{Size, alert, tokens};

/// The gap between a form's rows in `theme`'s look, in points (its
/// [`form_row_gaps`](crate::Metrics::form_row_gaps)); its columns are
/// three times as far apart.
pub(crate) fn form_gap(theme: &crate::Tokens, size: Size) -> f32 {
    theme.shape.metrics.form_row_gaps[size]
}

/// The gap inside a field, between its label, its control and its
/// description.
pub(crate) fn field_gap(size: Size, horizontal: bool) -> f32 {
    let gap = if size == Size::Large { 8.0 } else { 4.0 };
    if horizontal { gap } else { gap / 2.0 }
}

/// Where a field goes in a form's grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cell {
    /// The column it starts in.
    pub(crate) column: usize,
    /// Whether it starts a new row.
    pub(crate) new_row: bool,
}

/// Places a field spanning `span` columns after one that ended at
/// `column`, in a grid of `columns`: on the same row while it fits, at the
/// start of the next otherwise.
pub(crate) fn place(column: usize, span: usize, columns: usize) -> Cell {
    let span = span.clamp(1, columns.max(1));
    if column > 0 && column + span > columns {
        Cell {
            column: 0,
            new_row: true,
        }
    } else {
        Cell {
            column,
            new_row: false,
        }
    }
}

/// One field of a [`Form`]: a label, the control, a description and an
/// error.
#[must_use = "add it with `form.field(field, |ui| ...)`"]
#[derive(Debug)]
pub struct Field {
    label: Option<WidgetText>,
    required: bool,
    description: Option<WidgetText>,
    error: Option<WidgetText>,
    label_indent: bool,
    col_span: usize,
}

impl Default for Field {
    fn default() -> Self {
        Self::new()
    }
}

impl Field {
    /// A field without a label.
    pub fn new() -> Self {
        Self {
            label: None,
            required: false,
            description: None,
            error: None,
            label_indent: true,
            col_span: 1,
        }
    }

    /// The label above the control, or beside it in a horizontal form.
    pub fn label(mut self, label: impl Into<WidgetText>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Adds a red asterisk after the label.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Muted help text under the control.
    pub fn description(mut self, description: impl Into<WidgetText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An error under the control, in the danger colour.
    pub fn error(mut self, error: impl Into<WidgetText>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// With `false`, the control takes the label column's space too in a
    /// horizontal form, for a full-width row.
    pub fn label_indent(mut self, indent: bool) -> Self {
        self.label_indent = indent;
        self
    }

    /// Spans this many columns of a multi-column form.
    pub fn col_span(mut self, span: usize) -> Self {
        self.col_span = span.max(1);
        self
    }
}

/// A form: fields laid out with their labels above them (vertical) or in
/// a column beside them (horizontal), in one or more columns. Spotifast
/// labels its fields above; Solco uses a label column.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, name: &mut String, email: &mut String, valid: bool) {
/// use fastframe_ui::{Field, Form, Input};
///
/// Form::horizontal().label_width(120.0).show(ui, |form| {
///     form.field(Field::new().label("Name"), |ui| ui.add(Input::new(name)));
///     let email_field = Field::new().label("Email").required(true);
///     let email_field = if valid {
///         email_field.description("We never share it.")
///     } else {
///         email_field.error("Enter an email address.")
///     };
///     form.field(email_field, |ui| ui.add(Input::new(email).invalid(!valid)));
/// });
/// # }
/// ```
#[must_use = "show it with `form.show(ui, |form| ...)`"]
#[derive(Debug)]
pub struct Form {
    horizontal: bool,
    size: Size,
    label_width: f32,
    label_text_size: Option<f32>,
    columns: usize,
}

impl Form {
    /// A form with labels above the fields.
    pub fn vertical() -> Self {
        Self {
            horizontal: false,
            size: Size::Medium,
            label_width: 140.0,
            label_text_size: None,
            columns: 1,
        }
    }

    /// A form with labels in a column beside the fields.
    pub fn horizontal() -> Self {
        Self {
            horizontal: true,
            ..Self::vertical()
        }
    }

    /// The size: the gaps between and inside fields.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// The width of a horizontal form's label column, in points. 140 by
    /// default.
    pub fn label_width(mut self, width: f32) -> Self {
        self.label_width = width;
        self
    }

    /// The labels' text size, in points. 14 by default.
    pub fn label_text_size(mut self, size: f32) -> Self {
        self.label_text_size = Some(size);
        self
    }

    /// Lays the fields out in this many columns.
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// Shows the form, adding its fields with `add`.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut FormUi<'_>) -> R) -> R {
        let origin = ui.cursor().min;
        crate::dialog::note_form(ui.ctx(), origin.y);
        let width = ui.available_width();
        let mut form = FormUi {
            ui,
            form: self,
            origin,
            width,
            column: 0,
            row_top: origin.y,
            row_bottom: origin.y,
            any: false,
        };
        let result = add(&mut form);
        let bottom = form.row_bottom;
        let rect = Rect::from_min_max(origin, pos2(origin.x + width, bottom));
        form.ui.advance_cursor_after_rect(rect);
        result
    }
}

/// Adds fields to a [`Form`].
pub struct FormUi<'u> {
    ui: &'u mut Ui,
    form: Form,
    origin: egui::Pos2,
    width: f32,
    column: usize,
    row_top: f32,
    row_bottom: f32,
    any: bool,
}

impl<'u> std::fmt::Debug for FormUi<'u> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormUi").finish_non_exhaustive()
    }
}

impl FormUi<'_> {
    fn column_width(&self) -> f32 {
        let columns = self.form.columns as f32;
        let gap = 3.0 * form_gap(&tokens(self.ui.ctx()), self.form.size);
        (self.width - gap * (columns - 1.0)) / columns
    }

    /// The rect for the next item spanning `span` columns, starting a new
    /// row when it does not fit.
    fn next_rect(&mut self, span: usize) -> Rect {
        let gap_y = form_gap(&tokens(self.ui.ctx()), self.form.size);
        let gap_x = 3.0 * gap_y;
        let cell = place(self.column, span, self.form.columns);
        if self.any && (cell.new_row || self.column == 0) {
            self.row_top = self.row_bottom + gap_y;
            self.row_bottom = self.row_top;
        }
        self.any = true;
        let span = span.clamp(1, self.form.columns);
        let column_width = self.column_width();
        let left = self.origin.x + cell.column as f32 * (column_width + gap_x);
        let width = span as f32 * column_width + (span - 1) as f32 * gap_x;
        self.column = (cell.column + span) % self.form.columns;
        Rect::from_min_size(pos2(left, self.row_top), vec2(width, f32::INFINITY))
    }

    /// Adds a field whose control `add` draws.
    pub fn field<R>(&mut self, field: Field, add: impl FnOnce(&mut Ui) -> R) -> R {
        let rect = self.next_rect(field.col_span);
        let theme = tokens(self.ui.ctx());
        let size = self.form.size;
        let horizontal = self.form.horizontal;
        let inner_gap = field_gap(size, horizontal);
        let label_font = alert::weighted_font(
            self.ui.ctx(),
            self.form
                .label_text_size
                .unwrap_or(theme.shape.type_scale.body.size),
            "inter-medium",
        );
        let small = theme.shape.type_scale.caption.font_id(self.ui.ctx());
        let wrap = |ui: &Ui, text: WidgetText, font: FontId, width: f32| {
            crate::bidi::reorder(text.into_galley(ui, Some(egui::TextWrapMode::Wrap), width, font))
        };

        let indent = horizontal && field.label_indent;
        let label_column = if indent { self.form.label_width } else { 0.0 };
        let control_left = rect.left()
            + if indent {
                label_column + inner_gap
            } else {
                0.0
            };
        let mut y = rect.top();

        let label = field.label.filter(|_| field.label_indent).map(|label| {
            let width = if horizontal {
                label_column
            } else {
                rect.width()
            };
            let galley = wrap(self.ui, label, label_font.clone(), width);
            (galley, label_font.clone())
        });
        if let (Some((galley, _)), false) = (&label, horizontal) {
            // A label's line is rarely whole pixels tall: the control
            // starts on the next pixel, so it and the fields after it
            // stay on the grid.
            let ppp = self.ui.pixels_per_point();
            y = ((y + galley.size().y + inner_gap) * ppp).ceil() / ppp;
        }

        let control_rect =
            Rect::from_min_max(pos2(control_left, y), pos2(rect.right(), f32::INFINITY));
        let mut child = self.ui.new_child(
            UiBuilder::new()
                .max_rect(control_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        let result = add(&mut child);
        let control = child.min_rect();
        let control = Rect::from_min_max(
            control_rect.min,
            pos2(
                control_rect.right(),
                control.bottom().max(control_rect.top()),
            ),
        );
        y = control.bottom();

        if let Some((galley, font)) = label {
            let height = galley.size().y;
            let top = if !horizontal {
                rect.top()
            } else if control.height() < 2.0 * input_height(self.ui.ctx(), size) {
                control.center().y - height / 2.0
            } else {
                control.top() + (input_height(self.ui.ctx(), size) - height).max(0.0) / 2.0
            };
            let pos = egui::emath::GuiRounding::round_to_pixels(
                pos2(rect.left(), top),
                self.ui.pixels_per_point(),
            );
            let painter = self.ui.painter();
            let text = galley.text().to_owned();
            let label_width = galley.size().x;
            painter.galley(pos, galley, theme.foreground);
            if field.required {
                let star = painter.layout_no_wrap("*".to_owned(), font, theme.danger.background);
                painter.galley(
                    pos + vec2(label_width + 4.0, 0.0),
                    star,
                    theme.danger.background,
                );
            }
            let response: Response = self.ui.interact(
                Rect::from_min_size(pos, vec2(label_width, height)),
                self.ui
                    .scope_id()
                    .with(("form-label", rect.left() as i32, rect.top() as i32)),
                Sense::hover(),
            );
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
        }

        let below_left = control_left;
        let below_width = rect.right() - below_left;
        for (text, color) in [
            (field.description, theme.muted_foreground),
            (field.error, theme.danger.background),
        ] {
            if let Some(text) = text {
                let galley = wrap(self.ui, text, small.clone(), below_width);
                y += field_gap(size, false);
                let pos = pos2(below_left, y);
                y += galley.size().y;
                self.ui.painter().galley(pos, galley, color);
            }
        }
        self.row_bottom = self.row_bottom.max(y);
        result
    }

    /// Adds a row across every column, its content aligned to the end, for
    /// the form's buttons. They stand the look's
    /// [`small`](crate::Spacing::small) step apart, as a dialog's footer
    /// does, whatever spacing the form sits in.
    pub fn footer<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        if self.column != 0 {
            self.column = 0;
        }
        let rect = self.next_rect(self.form.columns);
        let mut child = self.ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_size(rect.min, vec2(rect.width(), 0.0)))
                .layout(Layout::right_to_left(Align::Min)),
        );
        let gap = crate::theme::spacing(child.ctx()).small;
        child.spacing_mut().item_spacing = vec2(gap, gap);
        let result = add(&mut child);
        self.row_bottom = self.row_bottom.max(child.min_rect().bottom());
        self.column = 0;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vertical_forms_controls_start_on_whole_pixels() {
        for look in [
            crate::Look::shadcn,
            crate::Look::signal,
            crate::Look::studio,
        ] {
            for ppp in [1.0, 2.0] {
                let ctx = egui::Context::default();
                ctx.set_pixels_per_point(ppp);
                crate::set_look(&ctx, look());
                let mut tops = Vec::new();
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    tops.clear();
                    Form::vertical().show(ui, |form| {
                        for label in ["Title", "Description", "Label"] {
                            form.field(Field::new().label(label), |ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(100.0, 20.0),
                                    egui::Sense::hover(),
                                );
                                tops.push(rect.top());
                            });
                        }
                    });
                });
                output.textures_delta.clear();
                for top in tops {
                    let pixels = top * ppp;
                    assert!((pixels - pixels.round()).abs() < 0.01, "{top} at {ppp}x");
                }
            }
        }
    }

    #[test]
    fn gaps_follow_the_size() {
        let theme = crate::Look::shadcn().tokens(false);
        // shadcn's dialog-demo: fields `gap-4` apart at the default size.
        assert_eq!(form_gap(&theme, Size::Small), 12.0);
        assert_eq!(form_gap(&theme, Size::Medium), 16.0);
        assert_eq!(form_gap(&theme, Size::Large), 24.0);
        assert_eq!(field_gap(Size::Medium, false), 2.0);
        assert_eq!(field_gap(Size::Medium, true), 4.0);
        assert_eq!(field_gap(Size::Large, true), 8.0);
    }

    #[test]
    fn fields_fill_a_row_then_wrap() {
        assert_eq!(
            place(0, 1, 2),
            Cell {
                column: 0,
                new_row: false
            }
        );
        assert_eq!(
            place(1, 1, 2),
            Cell {
                column: 1,
                new_row: false
            }
        );
        assert_eq!(
            place(1, 2, 2),
            Cell {
                column: 0,
                new_row: true
            }
        );
        assert_eq!(
            place(0, 5, 2),
            Cell {
                column: 0,
                new_row: false
            }
        );
    }

    #[test]
    fn a_horizontal_form_puts_controls_after_the_label_column() {
        let mut lefts = Vec::new();
        crate::test_ui(|ui| {
            ui.set_width(500.0);
            let left = ui.cursor().min.x;
            Form::horizontal().label_width(100.0).show(ui, |form| {
                let rect = form.field(Field::new().label("Name"), |ui| {
                    ui.allocate_exact_size(vec2(50.0, 32.0), Sense::hover()).0
                });
                lefts.push(rect.left() - left);
                let rect = form.field(Field::new().label("Wide").label_indent(false), |ui| {
                    ui.allocate_exact_size(vec2(50.0, 32.0), Sense::hover()).0
                });
                lefts.push(rect.left() - left);
            });
        });
        assert_eq!(lefts, vec![104.0, 0.0]);
    }

    #[test]
    fn a_two_column_form_wraps_its_fields() {
        let mut rects = Vec::new();
        crate::shadcn_test_ui(|ui| {
            ui.set_width(424.0);
            Form::vertical().columns(2).show(ui, |form| {
                for _ in 0..3 {
                    rects.push(form.field(Field::new(), |ui| {
                        ui.allocate_exact_size(vec2(10.0, 32.0), Sense::hover()).0
                    }));
                }
            });
        });
        // Two columns of 188 with 48 between them.
        assert_eq!(rects[1].left() - rects[0].left(), 236.0);
        assert_eq!(rects[2].left(), rects[0].left());
        assert_eq!(rects[2].top() - rects[0].top(), 32.0 + 16.0);
    }

    #[test]
    fn a_footers_buttons_stand_apart_in_a_ui_without_spacing() {
        let mut rects = Vec::new();
        let mut small = 0.0;
        crate::test_ui(|ui| {
            small = crate::theme::spacing(ui.ctx()).small;
            ui.set_width(400.0);
            // An app that lays its window out edge to edge.
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            Form::horizontal().show(ui, |form| {
                form.footer(|ui| {
                    rects.push(ui.add(crate::Button::primary("Save")).rect);
                    rects.push(ui.add(crate::Button::new("Cancel")).rect);
                });
            });
        });
        assert!(small > 0.0);
        // Right to left: Save at the end, Cancel before it.
        assert_eq!(rects[0].left() - rects[1].right(), small);
    }
}
