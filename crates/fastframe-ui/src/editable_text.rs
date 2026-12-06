//! Text renamed in place: a name that turns into a field when clicked, as
//! TonePush's titles and Solco's playlist rows do, drawn by a style.

use std::sync::Arc;

use egui::text::{CCursor, CCursorRange};
use egui::{
    Align, Align2, FontId, Id, IdSalt, Key, Layout, Painter, Rect, Response, Role, Sense, TextEdit,
    Ui, UiBuilder, Vec2, WidgetInfo, vec2,
};

use crate::{environment, tokens};

/// What starts renaming an [`EditableText`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditableTextActivation {
    /// A click, as TonePush's titles. The default.
    #[default]
    Click,
    /// A double click, as Solco's rows and a file manager's names, so a
    /// single click is left to select the row.
    DoubleClick,
}

/// Draws an [`EditableText`]: what shows behind and around its text, at
/// rest and while it is being renamed. The component lays out and draws
/// the text itself.
///
/// ```
/// use egui::Stroke;
/// use fastframe_ui::{EditableTextConfiguration, EditableTextStyle};
///
/// /// A dotted underline at rest, a solid one while renaming.
/// struct Dotted;
///
/// impl EditableTextStyle for Dotted {
///     fn paint(&self, ui: &egui::Ui, field: &EditableTextConfiguration) {
///         let theme = fastframe_ui::tokens(ui.ctx());
///         let y = field.rect.bottom();
///         let line = Stroke::new(1.0, theme.ring);
///         if field.state.editing {
///             field.painter().hline(field.rect.x_range(), y, line);
///         } else if field.state.hovered {
///             let points = [field.rect.left_bottom(), field.rect.right_bottom()];
///             field.painter().extend(egui::Shape::dotted_line(&points, theme.border, 3.0, 0.75));
///         }
///     }
/// }
/// ```
pub trait EditableTextStyle: Send + Sync + std::any::Any {
    /// Paints what goes behind and around the text.
    fn paint(&self, ui: &Ui, field: &EditableTextConfiguration);

    /// The room between the edge and the text: across, then down.
    fn margin(&self) -> Vec2 {
        vec2(5.0, 2.0)
    }
}

/// What an [`EditableText`] is doing, for its style to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditableTextState {
    /// The pointer is over it.
    pub hovered: bool,
    /// It is being renamed: a field with the keyboard.
    pub editing: bool,
    /// It has keyboard focus while at rest.
    pub focused: bool,
    /// It can be renamed.
    pub enabled: bool,
}

/// Everything an [`EditableTextStyle`] needs to draw one text.
pub struct EditableTextConfiguration {
    /// Where it is, margins included.
    pub rect: Rect,
    /// What it is doing.
    pub state: EditableTextState,
    painter: Painter,
}

impl std::fmt::Debug for EditableTextConfiguration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditableTextConfiguration")
            .finish_non_exhaustive()
    }
}

impl EditableTextConfiguration {
    /// A painter for its rect, clipped as the text is.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        &self.painter
    }
}

/// The built-in styles for [`EditableText`].
pub mod editable_text_styles {
    use egui::{CornerRadius, Stroke, StrokeKind, Vec2, vec2};

    use super::{EditableTextConfiguration, EditableTextStyle};
    use crate::paint;

    /// Solco's rename field, and the default: plain text at rest with a
    /// faint wash under the pointer, then a field with the background
    /// colour and a one-point ring while renaming.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Field;

    /// TonePush's text typed in place: no frame at all, only an
    /// underline, faint under the pointer and in the ring colour while
    /// renaming.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Underline;

    impl EditableTextStyle for Field {
        fn paint(&self, ui: &egui::Ui, field: &EditableTextConfiguration) {
            let theme = crate::tokens(ui.ctx());
            let radius = CornerRadius::from(theme.shape.radius / 2.0);
            let painter = field.painter();
            if field.state.editing {
                painter.rect(
                    field.rect,
                    radius,
                    theme.background,
                    Stroke::new(1.0, theme.ring),
                    StrokeKind::Inside,
                );
            } else {
                if field.state.hovered && field.state.enabled {
                    painter.rect_filled(field.rect, radius, theme.list.hover);
                }
                if field.state.focused {
                    paint::focus_ring(painter, field.rect, theme.shape.radius / 2.0, &theme);
                }
            }
        }
    }

    impl EditableTextStyle for Underline {
        fn paint(&self, ui: &egui::Ui, field: &EditableTextConfiguration) {
            let theme = crate::tokens(ui.ctx());
            let color = if field.state.editing || field.state.focused {
                theme.ring
            } else if field.state.hovered && field.state.enabled {
                theme.border
            } else {
                return;
            };
            field.painter().hline(
                field.rect.x_range(),
                field.rect.bottom() - 0.5,
                Stroke::new(1.0, color),
            );
        }

        fn margin(&self) -> Vec2 {
            vec2(0.0, 3.0)
        }
    }
}

crate::environment::style_key!(
    /// The key of the [`EditableTextStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    EditableTextStyleKey,
    EditableTextStyle,
    "fastframe-ui-env-editable-text-style"
);

/// Sets `style` for every [`EditableText`] `add_contents` draws.
pub(crate) fn with_style<R>(
    ui: &mut Ui,
    style: Arc<dyn EditableTextStyle>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    environment::with::<EditableTextStyleKey, R>(ui, style, add_contents)
}

/// What a rename in progress holds: the text being typed.
#[derive(Clone, Debug, Default)]
struct Draft {
    text: String,
    /// Give the field the keyboard with all of it selected, next frame.
    select_all: bool,
}

/// What an [`EditableText`] did this frame.
#[derive(Debug)]
pub struct EditableTextResponse {
    /// The text, or the field while renaming.
    pub response: Response,
    /// Whether it is being renamed.
    pub editing: bool,
    /// Whether a new name was kept this frame and written to the text.
    pub renamed: bool,
    /// Whether a rename was given up with Escape this frame.
    pub cancelled: bool,
}

/// A name renamed in place, like SwiftUI's `TextField` in a `List` row or
/// a file manager's names: plain text until clicked (or double-clicked,
/// or F2 or Enter while focused), then a field with all of it selected.
/// Enter or clicking elsewhere keeps the new name, Escape gives it up, and
/// an empty name keeps the field open unless [`allow_empty`](Self::allow_empty).
///
/// The text is only written when a new name is kept, so the rest of the
/// app never sees a name half typed.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, name: &mut String) {
/// use fastframe_ui::EditableText;
///
/// if EditableText::new(name).id_salt("preset-name").show(ui).renamed {
///     // Save the new name.
/// }
/// # }
/// ```
#[must_use = "show it with `.show(ui)`"]
pub struct EditableText<'a> {
    text: &'a mut String,
    salt: Option<IdSalt>,
    placeholder: &'a str,
    font: Option<FontId>,
    width: Option<f32>,
    activation: EditableTextActivation,
    allow_empty: bool,
    start: bool,
    style: Option<&'a (dyn EditableTextStyle + 'static)>,
}

impl<'a> std::fmt::Debug for EditableText<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditableText").finish_non_exhaustive()
    }
}

impl<'a> EditableText<'a> {
    /// Renames `text` in place.
    pub fn new(text: &'a mut String) -> Self {
        Self {
            text,
            salt: None,
            placeholder: "",
            font: None,
            width: None,
            activation: EditableTextActivation::Click,
            allow_empty: false,
            start: false,
            style: None,
        }
    }

    /// A salt for its id. Give one in a list, where rows come and go, so a
    /// rename stays with its row.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.salt = Some(IdSalt::new(salt));
        self
    }

    /// Muted text shown while the text is empty.
    pub fn placeholder(mut self, placeholder: &'a str) -> Self {
        self.placeholder = placeholder;
        self
    }

    /// The font, instead of the body text's.
    pub fn font(mut self, font: FontId) -> Self {
        self.font = Some(font);
        self
    }

    /// Always this wide, in points. Otherwise it fits its text, growing
    /// as a new name is typed, up to the width on offer.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// What starts renaming: a click (the default) or a double click.
    pub fn activation(mut self, activation: EditableTextActivation) -> Self {
        self.activation = activation;
        self
    }

    /// Lets an empty name be kept. Otherwise Enter on an empty name keeps
    /// the field open, and clicking away gives the rename up.
    pub fn allow_empty(mut self, allow: bool) -> Self {
        self.allow_empty = allow;
        self
    }

    /// Starts renaming this frame when `start` is true, for a "Rename"
    /// command in a menu.
    pub fn start_editing(mut self, start: bool) -> Self {
        self.start = start;
        self
    }

    /// Draws it in `style` instead of the one set around it.
    pub fn style(mut self, style: &'a (dyn EditableTextStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// Shows the text, or the field while renaming.
    pub fn show(self, ui: &mut Ui) -> EditableTextResponse {
        let resolved = environment::style::<EditableTextStyleKey>(
            ui.ctx(),
            self.style,
            &editable_text_styles::Field,
        );
        let style: &dyn EditableTextStyle = &*resolved;
        let id = match self.salt {
            Some(salt) => ui.make_persistent_id(salt),
            None => ui.next_auto_id(),
        }
        .with("fastframe-editable-text");
        let theme = tokens(ui.ctx());
        let font = self
            .font
            .clone()
            .unwrap_or_else(|| egui::TextStyle::Body.resolve(ui.style()));
        let margin = style.margin();
        let enabled = ui.is_enabled();
        let mut draft: Option<Draft> = ui.data_mut(|data| data.remove_temp(id));
        if self.start && enabled && draft.is_none() {
            draft = Some(Draft {
                text: self.text.clone(),
                select_all: true,
            });
        }

        let Some(mut draft) = draft else {
            return self.show_at_rest(ui, style, id, font, margin, &theme);
        };

        // Renaming: a frameless field over the style's background.
        let shown_width = text_width(ui, &draft.text, self.placeholder, &font);
        let height = ui.fonts_mut(|fonts| fonts.row_height(&font)) + margin.y * 2.0;
        let width = self
            .width
            .unwrap_or(shown_width + margin.x * 2.0 + 8.0)
            .min(ui.available_width().max(margin.x * 2.0 + 8.0));
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        style.paint(
            ui,
            &EditableTextConfiguration {
                rect,
                state: EditableTextState {
                    hovered: ui.rect_contains_pointer(rect),
                    editing: true,
                    focused: true,
                    enabled,
                },
                painter: ui.painter().clone(),
            },
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(margin.x, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        let field_id = id.with("field");
        let mut output = TextEdit::singleline(&mut draft.text)
            .id(field_id)
            .font(font.clone())
            .text_color(theme.foreground)
            .hint_text(egui::RichText::new(self.placeholder).font(font))
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(f32::INFINITY)
            .align(Align2::LEFT_CENTER)
            .show(&mut child);
        let response = output.response.response.clone();
        if draft.select_all {
            response.request_focus();
            let end = CCursor::new(draft.text.chars().count());
            output
                .state
                .cursor
                .set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
            output.state.store(ui.ctx(), field_id);
            draft.select_all = false;
        }

        let (escape, enter) = ui.input(|input| {
            (
                input.key_pressed(Key::Escape),
                input.key_pressed(Key::Enter),
            )
        });
        let empty = draft.text.trim().is_empty() && !self.allow_empty;
        let mut result = EditableTextResponse {
            response,
            editing: true,
            renamed: false,
            cancelled: false,
        };
        if result.response.lost_focus() {
            if escape {
                result.cancelled = true;
                result.editing = false;
            } else if empty && enter {
                // An empty name is not a name: keep typing.
                draft.select_all = true;
            } else if empty {
                result.cancelled = true;
                result.editing = false;
            } else {
                let typed = if self.allow_empty {
                    draft.text.clone()
                } else {
                    draft.text.trim().to_owned()
                };
                result.renamed = typed != *self.text;
                *self.text = typed;
                result.editing = false;
            }
        }
        if result.editing {
            ui.data_mut(|data| data.insert_temp(id, draft));
        }
        result
    }

    fn show_at_rest(
        self,
        ui: &mut Ui,
        style: &dyn EditableTextStyle,
        id: Id,
        font: FontId,
        margin: Vec2,
        theme: &crate::Tokens,
    ) -> EditableTextResponse {
        let enabled = ui.is_enabled();
        let (shown, color) = if self.text.is_empty() {
            (self.placeholder, theme.muted_foreground)
        } else {
            (self.text.as_str(), theme.foreground)
        };
        let room = (self.width.unwrap_or(ui.available_width()) - margin.x * 2.0).max(0.0);
        let mut job = egui::text::LayoutJob::simple_singleline(shown.to_owned(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = crate::bidi::reorder(ui.fonts_mut(|fonts| fonts.layout_job(job)));
        let height = galley
            .size()
            .y
            .max(galley.rows.first().map_or(0.0, |row| row.height()))
            + margin.y * 2.0;
        let width = self.width.unwrap_or(galley.size().x + margin.x * 2.0);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        let start = enabled
            && (match self.activation {
                EditableTextActivation::Click => response.clicked(),
                EditableTextActivation::DoubleClick => response.double_clicked(),
            } || (response.has_focus()
                && ui.input(|input| input.key_pressed(Key::F2) || input.key_pressed(Key::Enter))));
        if ui.is_rect_visible(rect) {
            style.paint(
                ui,
                &EditableTextConfiguration {
                    rect,
                    state: EditableTextState {
                        hovered: response.hovered(),
                        editing: false,
                        focused: response.has_focus(),
                        enabled,
                    },
                    painter: ui.painter().clone(),
                },
            );
            let text_rect = Align2::LEFT_CENTER
                .align_size_within_rect(galley.size(), rect.shrink2(vec2(margin.x, 0.0)));
            ui.painter().galley(text_rect.min, galley.clone(), color);
        }
        let elided = galley.elided;
        let spoken = self.text.clone();
        response.widget_info(|| WidgetInfo::labeled(Role::Label, enabled, &spoken));
        let response = if elided {
            response.on_hover_text(self.text.as_str())
        } else {
            response
        };
        if start {
            ui.data_mut(|data| {
                data.insert_temp(
                    id,
                    Draft {
                        text: self.text.clone(),
                        select_all: true,
                    },
                );
            });
            ui.ctx().request_repaint();
        }
        EditableTextResponse {
            response,
            editing: start,
            renamed: false,
            cancelled: false,
        }
    }
}

/// How wide `text` (or the placeholder, while it is empty) lays out.
fn text_width(ui: &Ui, text: &str, placeholder: &str, font: &FontId) -> f32 {
    let shown = if text.is_empty() { placeholder } else { text };
    ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(shown.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        name: &mut String,
    ) -> EditableTextResponse {
        let mut result = None;
        let raw = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(raw, |ui| {
            result = Some(EditableText::new(name).id_salt("name").show(ui));
        });
        output.textures_delta.clear();
        result.expect("shown")
    }

    fn key(key: Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn enter_keeps_a_new_name_and_escape_gives_it_up() {
        let ctx = egui::Context::default();
        let mut name = "Glass Lead".to_owned();
        // Start renaming, as a menu's Rename would.
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = EditableText::new(&mut name)
                .id_salt("name")
                .start_editing(true)
                .show(ui);
        });
        output.textures_delta.clear();
        // The field takes the keyboard with everything selected; typing
        // replaces it.
        let _ = frame(&ctx, vec![], &mut name);
        let typing = frame(&ctx, vec![egui::Event::Text("Amber".to_owned())], &mut name);
        assert!(typing.editing);
        assert_eq!(name, "Glass Lead", "nothing is written while typing");
        let kept = frame(&ctx, vec![key(Key::Enter)], &mut name);
        assert!(kept.renamed);
        assert_eq!(name, "Amber");

        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = EditableText::new(&mut name)
                .id_salt("name")
                .start_editing(true)
                .show(ui);
        });
        output.textures_delta.clear();
        let _ = frame(&ctx, vec![], &mut name);
        let _ = frame(&ctx, vec![egui::Event::Text("Tin".to_owned())], &mut name);
        let cancelled = frame(&ctx, vec![key(Key::Escape)], &mut name);
        assert!(cancelled.cancelled);
        assert_eq!(name, "Amber");
    }
}
