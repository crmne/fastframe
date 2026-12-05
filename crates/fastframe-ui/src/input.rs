//! Text inputs built on egui's `TextEdit`: a single-line [`Input`], and an
//! [`InputGroup`] that joins text and buttons to a field.
//!
//! An [`InputStyle`] draws a field's frame, as SwiftUI's `TextFieldStyle`
//! does. The multi-line [`crate::Textarea`], the [`crate::NumberInput`] and
//! the [`crate::OtpInput`] draw theirs through it too, so one style set
//! with [`UiExt::input_style`](crate::UiExt::input_style) reaches every
//! field in a part of the window.

pub(crate) mod glyphs;

use std::borrow::Cow;

use egui::layers::ShapeIdx;
use egui::text::{CCursor, CCursorRange};
use egui::{
    Align, Color32, CornerRadius, FontId, Id, Key, KeyboardShortcut, Layout, Modifiers, Painter,
    Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2,
    WidgetInfo, WidgetText, emath::GuiRounding as _, pos2, vec2,
};

use crate::bidi::base_rtl;
use crate::button::{self, GlyphFn, Rounded, Scheme};
use crate::checkbox::input_background;
use crate::color::with_opacity;
use crate::keys::consume_plain_key;
use crate::{ControlSizes, Size, Tokens, environment, paint, tokens};

/// The height of a text field, in points: the look's control height, so a
/// field lines up with the buttons beside it.
pub(crate) fn input_height(ctx: &egui::Context, size: Size) -> f32 {
    tokens(ctx).shape.controls.heights[size]
}

/// The vertical padding of a multi-line field, in points.
pub(crate) fn input_padding_y(size: Size) -> f32 {
    match size {
        Size::XSmall => 0.0,
        Size::Small => 2.0,
        Size::Medium => 8.0,
        Size::Large => 10.0,
    }
}

/// The gap between a field's text and the things beside it.
fn slot_gap(size: Size) -> f32 {
    match size {
        Size::Small => 4.0,
        Size::Large => 8.0,
        Size::XSmall | Size::Medium => 6.0,
    }
}

/// Draws the frame of a text field, like SwiftUI's `TextFieldStyle`.
///
/// The field does everything else: it lays out its text and what sits
/// at its start and end, follows the pointer and the keyboard, and tells
/// screen readers what it is. The style is handed the field's rect and state in an
/// [`InputConfiguration`] and paints the box around them. [`Input`],
/// [`crate::Textarea`], [`InputGroup`], [`crate::NumberInput`] and each
/// cell of an [`crate::OtpInput`] draw their frames through it.
///
/// ```
/// use egui::Stroke;
/// use fastframe_ui::{InputConfiguration, InputStyle};
///
/// /// A soft well that fills in while it has the keyboard.
/// struct Well;
///
/// impl InputStyle for Well {
///     fn paint(&self, ui: &egui::Ui, field: &InputConfiguration<'_>) {
///         let theme = fastframe_ui::tokens(ui.ctx());
///         let fill = if field.state.focused {
///             theme.accent
///         } else {
///             theme.muted
///         };
///         let line = if field.state.invalid {
///             Stroke::new(1.0, theme.danger.background)
///         } else {
///             Stroke::NONE
///         };
///         field.paint_behind(egui::epaint::RectShape::new(
///             field.rect,
///             field.corner_radius,
///             fill,
///             line,
///             egui::StrokeKind::Inside,
///         ));
///     }
/// }
/// ```
pub trait InputStyle: Send + Sync + std::any::Any {
    /// Paints the field's frame, usually with
    /// [`InputConfiguration::paint_behind`] so it sits under the text.
    fn paint(&self, ui: &Ui, field: &InputConfiguration<'_>);

    /// The space between the frame's sides and the text, in points: the
    /// look's [`ControlSizes::paddings`] unless the style says otherwise.
    fn padding(&self, controls: &ControlSizes, size: Size) -> f32 {
        controls.paddings[size]
    }

    /// How far inside its rect the frame draws its border, so the controls
    /// a field puts inside it (a number field's step buttons) leave it
    /// showing.
    fn inset(&self) -> f32 {
        1.0
    }
}

/// What a field is doing, for its style to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputState {
    /// The pointer is over it.
    pub hovered: bool,
    /// It has the keyboard. A one-time code's cell has it while it is the
    /// one the next digit goes into and the code asks for a focus ring.
    pub focused: bool,
    /// It takes input. A disabled field is greyed out.
    pub enabled: bool,
    /// Its value fails validation.
    pub invalid: bool,
}

/// Which kind of field a frame belongs to, for a style that draws them
/// apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InputKind {
    /// An [`Input`] or a [`crate::Textarea`].
    #[default]
    Field,
    /// An [`InputGroup`], with text and buttons joined to its field.
    Group,
    /// A [`crate::NumberInput`], its step buttons inside the frame.
    Number,
    /// One cell of a [`crate::OtpInput`].
    Code,
}

/// Everything an [`InputStyle`] needs to draw one field's frame.
pub struct InputConfiguration<'a> {
    /// Where the frame goes: the whole field, rows above and below its text
    /// included.
    pub rect: Rect,
    /// What kind of field it is.
    pub kind: InputKind,
    /// Its size.
    pub size: Size,
    /// What it is doing.
    pub state: InputState,
    /// The radius its corners ask for, from [`Input::rounded`].
    pub corner_radius: f32,
    /// Whether it may draw a ring outside its edge, which
    /// [`Input::focus_ring`] turns off.
    pub focus_ring: bool,
    painter: &'a Painter,
    behind: ShapeIdx,
}

impl<'a> std::fmt::Debug for InputConfiguration<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InputConfiguration").finish_non_exhaustive()
    }
}

impl InputConfiguration<'_> {
    /// A painter for anything drawn over the text.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// Paints `shape` under the field's text and controls. Calling it again
    /// replaces what it painted; pass a [`Shape::Vec`] for several shapes.
    pub fn paint_behind(&self, shape: impl Into<Shape>) {
        self.painter.set(self.behind, shape);
    }

    /// Paints the box every bordered field draws: `fill`, a one-point
    /// `border` inside the edge and, when the field allows one, a two-point
    /// `ring` just outside it.
    pub fn paint_box(&self, fill: Color32, border: Color32, ring: Option<Color32>) {
        let look = FieldLook {
            background: fill,
            border,
            ring,
            text: Color32::PLACEHOLDER,
        };
        self.paint_behind(field_shape(
            self.rect,
            self.corner_radius,
            look,
            self.focus_ring,
        ));
    }
}

/// The styles a text field's frame can draw in.
pub mod input_styles {
    use egui::{Shape, Stroke};

    use super::{FieldState, InputConfiguration, InputKind, InputStyle, field_look};
    use crate::color::with_opacity;
    use crate::{Size, tokens};

    /// The bordered box, and the default: the input colour's border,
    /// the ring colour's border and ring when focused, the danger colour's
    /// when invalid.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Bordered;

    /// No box; a line under the text while hovered or focused, for a value
    /// typed in place, such as a name in an inspector (TonePush's fields).
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Inline;

    /// No box at all and no padding, for a field inside another control.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Plain;

    impl InputStyle for Bordered {
        fn paint(&self, ui: &egui::Ui, field: &InputConfiguration<'_>) {
            let theme = tokens(ui.ctx());
            let s = field.state;
            let mut look = field_look(
                &theme,
                FieldState {
                    focused: s.focused,
                    disabled: !s.enabled,
                    invalid: s.invalid,
                },
                field.kind == InputKind::Group,
            );
            // When disabled, a standalone control halves its border too.
            if !s.enabled && matches!(field.kind, InputKind::Number | InputKind::Code) {
                look.border = with_opacity(theme.input, 0.5);
            }
            field.paint_box(look.background, look.border, look.ring);
        }

        /// shadcn's `px-3`, 8 when extra small: a field's text sits as far
        /// in as a picker's or a combobox's (the look's
        /// [`field_paddings`](crate::Metrics::field_paddings)), not a
        /// button's 16 or 24.
        fn padding(&self, _: &crate::ControlSizes, size: Size) -> f32 {
            match size {
                Size::XSmall => 8.0,
                Size::Small | Size::Medium | Size::Large => 12.0,
            }
        }
    }

    impl InputStyle for Inline {
        fn paint(&self, ui: &egui::Ui, field: &InputConfiguration<'_>) {
            let theme = tokens(ui.ctx());
            let s = field.state;
            let color = if s.invalid {
                Some(theme.danger.background)
            } else if s.focused {
                Some(theme.ring)
            } else if s.hovered {
                Some(theme.input)
            } else {
                None
            };
            if let Some(color) = color {
                let y = field.rect.bottom() - 0.5;
                field.paint_behind(Shape::hline(
                    field.rect.x_range(),
                    y,
                    Stroke::new(1.0, color),
                ));
            }
        }

        fn padding(&self, _: &crate::ControlSizes, _: Size) -> f32 {
            0.0
        }

        fn inset(&self) -> f32 {
            0.0
        }
    }

    impl InputStyle for Plain {
        fn paint(&self, _: &egui::Ui, _: &InputConfiguration<'_>) {}

        fn padding(&self, _: &crate::ControlSizes, _: Size) -> f32 {
            0.0
        }

        fn inset(&self) -> f32 {
            0.0
        }
    }
}

crate::environment::style_key!(
    /// The key of the [`InputStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    InputStyleKey,
    InputStyle,
    "fastframe-ui-env-input-style"
);

/// The style a field draws with: `own`, else the one set around it, else
/// [`input_styles::Bordered`]. The environment's is held in `shared`, so
/// the reference stays valid.
pub(crate) fn resolve_style<'s>(
    own: Option<&'s (dyn InputStyle + 'static)>,
    shared: &'s mut Option<environment::Styled<'s, dyn InputStyle>>,
    ctx: &egui::Context,
) -> &'s (dyn InputStyle + 'static) {
    &**shared.insert(environment::style::<InputStyleKey>(
        ctx,
        own,
        &input_styles::Bordered,
    ))
}

/// Paints a field's frame with `style` into the `behind` slot.
#[allow(clippy::too_many_arguments, reason = "the configuration's parts")]
pub(crate) fn paint_frame(
    ui: &Ui,
    style: &dyn InputStyle,
    behind: ShapeIdx,
    rect: Rect,
    kind: InputKind,
    size: Size,
    state: InputState,
    corner_radius: f32,
    focus_ring: bool,
) {
    let painter = ui.painter();
    style.paint(
        ui,
        &InputConfiguration {
            rect,
            kind,
            size,
            state,
            corner_radius,
            focus_ring,
            painter,
            behind,
        },
    );
}

/// The state a field draws in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FieldState {
    pub(crate) focused: bool,
    pub(crate) disabled: bool,
    pub(crate) invalid: bool,
}

/// The colours of a field's box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FieldLook {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    /// The ring outside the border: the focus ring, or the danger ring of an
    /// invalid field.
    pub(crate) ring: Option<Color32>,
    pub(crate) text: Color32,
}

/// The colours of a field in `state`: the input background, the input
/// border and the ring colour when focused, and, when `group`, an input
/// group's colours (a clear background in light themes, and a danger
/// border and ring when invalid).
pub(crate) fn field_look(theme: &Tokens, state: FieldState, group: bool) -> FieldLook {
    let background = if state.disabled {
        if group {
            with_opacity(theme.input, if theme.dark { 0.8 } else { 0.5 })
        } else {
            // `input.mix(transparent, 0.8)`, then half again.
            with_opacity(theme.input, 0.4)
        }
    } else if group {
        if theme.dark {
            with_opacity(theme.input, 0.3)
        } else {
            Color32::TRANSPARENT
        }
    } else {
        input_background(theme)
    };
    let (border, ring) = if state.invalid {
        (
            theme.danger.background,
            Some(with_opacity(
                theme.danger.background,
                if theme.dark { 0.4 } else { 0.2 },
            )),
        )
    } else if state.focused && !state.disabled {
        (theme.ring, Some(with_opacity(theme.ring, 0.6)))
    } else {
        (theme.input, None)
    };
    let text = if state.disabled {
        theme.muted_foreground
    } else {
        theme.foreground
    };
    FieldLook {
        background,
        border,
        ring,
        text,
    }
}

/// A field's box in `rect` with corner `radius`, and its ring when
/// `focus_ring` allows one.
pub(crate) fn field_shape(rect: Rect, radius: f32, look: FieldLook, focus_ring: bool) -> Shape {
    let mut shapes = vec![Shape::Rect(egui::epaint::RectShape::new(
        rect,
        CornerRadius::from(radius),
        look.background,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    ))];
    if let Some(ring) = look.ring.filter(|_| focus_ring) {
        // The same two points, just outside the edge, as `paint::focus_ring`.
        shapes.push(Shape::Rect(egui::epaint::RectShape::stroke(
            rect.expand(1.0),
            CornerRadius::from(radius + 1.0),
            Stroke::new(2.0, ring),
            StrokeKind::Outside,
        )));
    }
    Shape::Vec(shapes)
}

/// The corner radius of a field `height` points tall.
pub(crate) fn field_radius(theme: &Tokens, rounded: Rounded, height: f32) -> f32 {
    match rounded {
        Rounded::None => 0.0,
        Rounded::Small => theme.shape.radius * 0.5,
        Rounded::Medium => theme.shape.radius,
        Rounded::Large => theme.shape.radius * 2.0,
        Rounded::Full => height / 2.0,
        Rounded::Points(points) => points,
    }
}

/// A small borderless icon button inside a field, such as the clear button
/// or the password toggle: an extra-small text button. Not a tab stop;
/// the field keeps the keyboard.
pub(crate) fn field_button(ui: &mut Ui, glyph: GlyphFn, icon: f32, label: &str) -> Response {
    let side = input_height(ui.ctx(), Size::XSmall);
    let enabled = ui.is_enabled();
    let (rect, response) = ui.allocate_exact_size(
        Vec2::splat(side),
        if enabled {
            Sense::CLICK
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let theme = tokens(ui.ctx());
        let state = if !enabled {
            button::State::Disabled
        } else if response.is_pointer_button_down_on() {
            button::State::Active
        } else if response.hovered() {
            button::State::Hovered
        } else {
            button::State::Normal
        };
        let look = button::look(&theme, Scheme::Text, false, state);
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon));
        glyph(ui.painter(), icon_rect, look.foreground);
    }
    response
}

/// Something shown beside a field's text, or above or below it.
pub(crate) enum Slot<'a> {
    /// Muted text, such as a unit or a URL scheme.
    Text(WidgetText),
    /// A painted icon in the muted colour.
    Glyph(GlyphFn),
    /// Anything the caller adds.
    Ui(Box<dyn FnOnce(&mut Ui) + 'a>),
    /// The loading spinner.
    Spinner,
    /// One of the field's own buttons.
    Button(GlyphFn, &'static str, Action),
}

/// What one of a field's own buttons does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// Clears the text.
    Clear,
    /// Shows or hides a password.
    ToggleMask,
}

impl Slot<'_> {
    /// Shows the slot, and returns the action of a field button clicked.
    fn show(self, ui: &mut Ui, size: Size, theme: &Tokens) -> Option<Action> {
        match self {
            Slot::Spinner => {
                let side = theme.shape.controls.icon_sizes[size];
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                paint::spinner(ui, ui.painter(), rect, theme.muted_foreground);
            }
            Slot::Button(glyph, label, action) => {
                if field_button(
                    ui,
                    glyph,
                    theme.shape.controls.icon_sizes[Size::XSmall],
                    label,
                )
                .clicked()
                {
                    return Some(action);
                }
            }
            Slot::Text(text) => {
                let font = egui::FontId::proportional(theme.shape.controls.text_sizes[size]);
                let galley = crate::bidi::reorder(text.into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    font,
                ));
                let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley_with_override_text_color(
                    rect.min,
                    galley,
                    theme.muted_foreground,
                );
            }
            Slot::Glyph(glyph) => {
                let side = theme.shape.controls.icon_sizes[size];
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                glyph(ui.painter(), rect, theme.muted_foreground);
            }
            Slot::Ui(add) => add(ui),
        }
        None
    }
}

/// The id of the `TextEdit` inside the field whose base id is `id`.
fn edit_id(id: Id) -> Id {
    id.with("edit")
}

/// How a multi-line field sizes itself and treats Enter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Multiline {
    /// Rows shown when empty.
    pub(crate) min_rows: usize,
    /// Rows the field grows to before it scrolls; `None` grows without end.
    pub(crate) max_rows: Option<usize>,
    /// Enter submits and Shift+Enter starts a new line.
    pub(crate) submit_on_enter: bool,
    /// Shows the number of characters under the text.
    pub(crate) counter: bool,
}

/// What a field did this frame.
#[derive(Debug)]
pub struct InputResponse {
    /// The text field's response: `changed()` when the text changed,
    /// `has_focus()` while it has the keyboard.
    pub response: Response,
    /// Enter was pressed in the field: in a single-line field, or in a
    /// [`crate::Textarea`] that submits on Enter.
    pub submitted: bool,
}

/// A single-line text field: sizes, a placeholder, a
/// start and an end, a clear button, a password with a show and hide
/// toggle, and disabled, read-only, invalid and loading states. It edits a
/// `String` through egui's `TextEdit`, so selection, the clipboard, undo and
/// IME all work as in any egui field. An [`InputStyle`] draws its frame:
/// the default bordered box unless it or the area around it picks another.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, name: &mut String, query: &mut String, secret: &mut String) {
/// use fastframe_ui::{Input, UiExt, input_styles};
///
/// ui.add(Input::new(name).placeholder("Your name").cleanable(true));
/// ui.add(Input::search(query).placeholder("Search tracks"));
/// ui.add(Input::new(secret).mask_toggle().placeholder("Password"));
/// if Input::new(name).show(ui).submitted {
///     // Enter was pressed
/// }
///
/// // Every field in here, unless it picks its own style.
/// ui.input_style(input_styles::Inline, |ui| {
///     ui.add(Input::new(name));
/// });
/// # }
/// ```
#[must_use = "add it with `ui.add(input)`"]
pub struct Input<'a> {
    text: &'a mut String,
    id: Option<Id>,
    id_salt: Option<egui::IdSalt>,
    placeholder: WidgetText,
    label: Option<Cow<'a, str>>,
    pub(crate) size: Option<Size>,
    rounded: Rounded,
    pub(crate) style: Option<&'a (dyn InputStyle + 'static)>,
    pub(crate) start: Vec<Slot<'a>>,
    pub(crate) end: Vec<Slot<'a>>,
    pub(crate) top: Vec<Slot<'a>>,
    pub(crate) bottom: Vec<Slot<'a>>,
    cleanable: bool,
    clear_on_escape: bool,
    masked: bool,
    mask_toggle: bool,
    disabled: bool,
    readonly: bool,
    invalid: bool,
    loading: bool,
    focus_ring: bool,
    width: Option<f32>,
    fit_width: bool,
    align: Option<Align>,
    char_limit: Option<usize>,
    select_all: bool,
    pub(crate) multiline: Option<Multiline>,
    pub(crate) group: bool,
}

impl<'a> std::fmt::Debug for Input<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Input").finish_non_exhaustive()
    }
}

impl<'a> Input<'a> {
    /// A field editing `text`.
    pub fn new(text: &'a mut String) -> Self {
        Self {
            text,
            id: None,
            id_salt: None,
            placeholder: WidgetText::default(),
            label: None,
            size: None,
            rounded: Rounded::Medium,
            style: None,
            start: Vec::new(),
            end: Vec::new(),
            top: Vec::new(),
            bottom: Vec::new(),
            cleanable: false,
            clear_on_escape: false,
            masked: false,
            mask_toggle: false,
            disabled: false,
            readonly: false,
            invalid: false,
            loading: false,
            focus_ring: true,
            width: None,
            fit_width: false,
            align: None,
            char_limit: None,
            select_all: false,
            multiline: None,
            group: false,
        }
    }

    /// A search field: a pill with a magnifier, a clear button, and Escape
    /// to clear, as the search fields in ZapFast, Spotifast, TonePush and
    /// Solco are.
    pub fn search(text: &'a mut String) -> Self {
        let mut input = Self::new(text)
            .rounded(Rounded::Full)
            .cleanable(true)
            .clear_on_escape(true);
        input.start.push(Slot::Glyph(glyphs::search));
        input
    }

    /// Names the field's state, so two fields at the same place in
    /// different frames keep their cursor and password toggle apart.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Gives the field this id, so the app can reach it from elsewhere:
    /// [`Input::focus`] with the same id gives it the keyboard, as a
    /// shortcut that jumps to a search field does. Takes the place of
    /// [`id_salt`](Self::id_salt).
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui, query: &mut String) {
    /// use fastframe_ui::Input;
    ///
    /// let search = egui::Id::unique("search");
    /// if ui.input(|input| input.modifiers.command && input.key_pressed(egui::Key::F)) {
    ///     Input::focus(ui.ctx(), search);
    /// }
    /// Input::search(query).id(search).show(ui);
    /// # }
    /// ```
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Gives the keyboard to the field shown with [`id`](Self::id)`(id)`,
    /// from this frame on.
    pub fn focus(ctx: &egui::Context, id: Id) {
        ctx.memory_mut(|memory| memory.request_focus(edit_id(id)));
    }

    /// The muted hint shown while the field is empty. Screen readers read
    /// it as the field's name unless [`Self::accessibility_label`] gives one.
    pub fn placeholder(mut self, placeholder: impl Into<WidgetText>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The name screen readers announce for the field.
    pub fn accessibility_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The size: height, padding and text size, instead of the one set
    /// around it with [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Shorthand for [`Size::XSmall`].
    pub fn xsmall(self) -> Self {
        self.size(Size::XSmall)
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// Shorthand for [`Size::Large`].
    pub fn large(self) -> Self {
        self.size(Size::Large)
    }

    /// How round the corners are. [`Rounded::Full`] makes a pill.
    pub fn rounded(mut self, rounded: Rounded) -> Self {
        self.rounded = rounded;
        self
    }

    /// Draws its frame with `style` instead of the style set around it,
    /// such as [`input_styles::Inline`] for a value typed in place.
    pub fn style(mut self, style: &'a (dyn InputStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// Adds something before the text, such as an icon or a menu.
    pub fn start(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.start.push(Slot::Ui(Box::new(add)));
        self
    }

    /// Adds something after the text, such as a button.
    pub fn end(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.end.push(Slot::Ui(Box::new(add)));
        self
    }

    /// Adds muted text before the text, such as `https://`.
    pub fn start_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.start.push(Slot::Text(text.into()));
        self
    }

    /// Adds muted text after the text, such as a unit.
    pub fn end_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.end.push(Slot::Text(text.into()));
        self
    }

    /// Shows a button that clears the field while it holds text.
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.cleanable = cleanable;
        self
    }

    /// Clears the field when Escape is pressed in it while it holds text.
    pub fn clear_on_escape(mut self, clear: bool) -> Self {
        self.clear_on_escape = clear;
        self
    }

    /// Masks the text, for a password. Copying from it is refused.
    pub fn password(mut self) -> Self {
        self.masked = true;
        self
    }

    /// Masks the text, with an eye button that shows and hides it.
    pub fn mask_toggle(mut self) -> Self {
        self.masked = true;
        self.mask_toggle = true;
        self
    }

    /// Greys the field out and ignores input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The text can be selected and copied, but not changed.
    pub fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    /// Draws the field in the danger colour, for a value that fails
    /// validation.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Shows a spinner after the text, for a field checking or fetching
    /// something.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// With `false`, draws no ring around the field when it has focus.
    pub fn focus_ring(mut self, focus_ring: bool) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// This wide, in points. Without it the field fills the width
    /// available.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// As wide as its text, or its placeholder when empty: a word typed
    /// into a sentence.
    pub fn fit_width(mut self) -> Self {
        self.fit_width = true;
        self
    }

    /// Aligns the text. Without it, text aligns to the side it is read
    /// from: right for Hebrew or Arabic, left otherwise.
    pub fn align(mut self, align: Align) -> Self {
        self.align = Some(align);
        self
    }

    /// Accepts at most this many characters.
    pub fn char_limit(mut self, limit: usize) -> Self {
        self.char_limit = Some(limit);
        self
    }

    /// While `true`, gives the field the keyboard with all its text
    /// selected, so typing replaces it: set it for the one frame a rename
    /// starts.
    pub fn select_all(mut self, select_all: bool) -> Self {
        self.select_all = select_all;
        self
    }

    /// Shows the field and reports what it did.
    pub fn show(mut self, ui: &mut Ui) -> InputResponse {
        let size = self
            .size
            .or_else(|| environment::control_size(ui.ctx()))
            .unwrap_or_default();
        self.size = Some(size);
        let mut shared = None;
        let style = resolve_style(self.style, &mut shared, ui.ctx());
        let theme = tokens(ui.ctx());
        let width = self.resolve_width(ui, style, &theme);
        let height = theme.shape.controls.heights[size];
        ui.allocate_ui_with_layout(vec2(width, height), Layout::top_down(Align::Min), |ui| {
            self.show_inside(ui, width, style, &theme)
        })
        .inner
    }

    /// The size, once [`Self::show`] resolved it.
    fn resolved_size(&self) -> Size {
        self.size.unwrap_or_default()
    }

    fn resolve_width(&self, ui: &Ui, style: &dyn InputStyle, theme: &Tokens) -> f32 {
        let size = self.resolved_size();
        let height = theme.shape.controls.heights[size];
        if self.fit_width {
            let shown = if self.text.is_empty() {
                self.placeholder.clone()
            } else {
                WidgetText::from(self.text.as_str())
            };
            let font = FontId::proportional(theme.shape.controls.text_sizes[size]);
            let text = crate::rich_text::no_wrap(ui, shown, font, Color32::PLACEHOLDER)
                .size()
                .x;
            let padding = 2.0 * style.padding(&theme.shape.controls, size);
            return (text + padding + 4.0).max(40.0);
        }
        self.width
            .unwrap_or_else(|| ui.available_width())
            .max(height)
    }

    fn show_inside(
        mut self,
        ui: &mut Ui,
        width: f32,
        style: &dyn InputStyle,
        theme: &Tokens,
    ) -> InputResponse {
        let size = self.resolved_size();
        let enabled = ui.is_enabled() && !self.disabled;
        let height = theme.shape.controls.heights[size];
        let padding = style.padding(&theme.shape.controls, size);
        let gap = slot_gap(size);
        let font = FontId::proportional(theme.shape.controls.text_sizes[size]);
        let row_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let ppp = ui.pixels_per_point();

        let id = self.id.unwrap_or_else(|| match self.id_salt {
            Some(salt) => ui.make_persistent_id(salt),
            // Positional, as egui's own widgets are: the scope alone is
            // shared by every field in one ui and by sibling uis (a form's
            // fields), whose fields would then share their text state.
            None => ui.next_auto_id().with("input"),
        });
        let edit_id = edit_id(id);
        let origin = ui.max_rect().min;

        // The whole box focuses the field, as ZapFast's search pill does.
        // It is registered first, so the text and the buttons inside win
        // their own clicks; its rect is last frame's, since a multi-line or
        // grouped field learns its height only once drawn.
        let frame_key = id.with("frame");
        let predicted = ui
            .data(|data| data.get_temp::<Rect>(frame_key))
            .filter(|rect| rect.min == origin && rect.width() == width)
            .unwrap_or_else(|| Rect::from_min_size(origin, vec2(width, height)));
        let frame = ui.interact(
            predicted,
            id.with("box"),
            if enabled {
                Sense::CLICK
            } else {
                Sense::hover()
            },
        );
        if frame.clicked() {
            ui.memory_mut(|memory| memory.request_focus(edit_id));
        }
        if enabled {
            frame.clone().on_hover_cursor(egui::CursorIcon::Text);
        }
        let background = ui.painter().add(Shape::Noop);

        let focused_before = enabled && ui.memory(|memory| memory.has_focus(edit_id));
        // egui drops focus on Escape before any widget runs, so whether the
        // field had the keyboard is remembered from the frame before.
        let focus_key = id.with("focused");
        let had_focus = enabled
            && ui
                .data(|data| data.get_temp::<bool>(focus_key))
                .unwrap_or(false);
        let mut changed = false;
        let mut submitted = false;
        let editable = enabled && !self.readonly;
        if editable
            && had_focus
            && self.clear_on_escape
            && !self.text.is_empty()
            && ui.input_mut(|input| consume_plain_key(input, Key::Escape))
        {
            self.text.clear();
            changed = true;
            ui.memory_mut(|memory| memory.request_focus(edit_id));
        }
        if editable
            && focused_before
            && self.multiline.is_some_and(|multi| multi.submit_on_enter)
            && ui.input_mut(|input| consume_plain_key(input, Key::Enter))
        {
            submitted = true;
        }
        if self.select_all && enabled {
            ui.memory_mut(|memory| memory.request_focus(edit_id));
            let mut state = TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(self.text.chars().count()),
            )));
            TextEdit::store_state(ui.ctx(), edit_id, state);
        }

        let block_padding = style.padding(&theme.shape.controls, size);
        let mut y = origin.y;
        let top = std::mem::take(&mut self.top);
        if !top.is_empty() {
            let rect = Rect::from_min_max(
                pos2(origin.x + block_padding, y + 8.0),
                pos2(origin.x + width - block_padding, y + 8.0 + height),
            );
            y = self
                .show_slots(
                    ui,
                    top,
                    rect,
                    Layout::left_to_right(Align::Min),
                    theme,
                    enabled,
                    id.with("top"),
                )
                .0
                .bottom();
        }

        let revealed_key = id.with("revealed");
        let revealed = self.mask_toggle
            && ui
                .data(|data| data.get_temp::<bool>(revealed_key))
                .unwrap_or(false);
        let align = self.align.unwrap_or_else(|| {
            let shown = if self.text.is_empty() {
                self.placeholder.text()
            } else {
                self.text.as_str()
            };
            if base_rtl(shown) {
                Align::RIGHT
            } else {
                Align::LEFT
            }
        });
        let foreground = field_look(
            theme,
            FieldState {
                disabled: !enabled,
                ..FieldState::default()
            },
            self.group,
        )
        .text;
        let hint = crate::rich_text::widget_text(
            ui,
            self.placeholder.clone(),
            font.clone(),
            theme.muted_foreground,
        );

        let response = if let Some(multi) = self.multiline {
            // The rows the text takes once wrapped, held between the field's
            // least and most rows; past the most, the field scrolls.
            let wrapped_rows = ui
                .painter()
                .layout(
                    self.text.clone(),
                    font.clone(),
                    foreground,
                    width - 2.0 * padding,
                )
                .rows
                .len()
                .max(1);
            let rows = wrapped_rows.max(multi.min_rows);
            let rows = multi
                .max_rows
                .map_or(rows, |most| rows.min(most.max(multi.min_rows)));
            // Whole pixels tall, so the field's edge and everything below
            // it stay on the pixel grid: a row of text is rarely a whole
            // number of points.
            let max_height = (rows as f32 * row_height * ppp).ceil() / ppp;
            // One row is exactly as tall as a one-line field of its size,
            // so it lines up with the buttons beside it (a chat's
            // composer); more rows pad as the size says.
            let (padding_top, padding_bottom) =
                if rows == 1 && !multi.counter && max_height <= height {
                    let top = ((height - max_height) / 2.0 * ppp).floor() / ppp;
                    (top, height - max_height - top)
                } else {
                    (input_padding_y(size), input_padding_y(size))
                };
            let inner = Rect::from_min_max(
                pos2(origin.x + padding, y + padding_top),
                pos2(origin.x + width - padding, f32::INFINITY),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .id_salt(id.with("text"))
                    .max_rect(inner)
                    .layout(Layout::top_down(Align::Min)),
            );
            if !enabled {
                child.disable();
            }
            style_text(&mut child, theme);
            let text = &mut *self.text;
            let readonly = self.readonly;
            let char_limit = self.char_limit;
            let output = egui::ScrollArea::vertical()
                .id_salt(id.with("scroll"))
                .max_height(max_height)
                .auto_shrink([false, true])
                .min_scrolled_height(max_height)
                .show(&mut child, |ui| {
                    let mut shown: &str = text.as_str();
                    let buffer: &mut dyn egui::TextBuffer =
                        if readonly { &mut shown } else { &mut *text };
                    let mut edit = TextEdit::multiline(buffer)
                        .id(edit_id)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .font(font.clone())
                        .text_color(foreground)
                        .hint_text(hint)
                        .desired_rows(multi.min_rows)
                        .desired_width(inner.width())
                        .align(egui::Align2([align, Align::TOP]));
                    if multi.submit_on_enter {
                        edit = edit.return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
                    }
                    if let Some(limit) = char_limit {
                        edit = edit.char_limit(limit);
                    }
                    edit.show(ui).response.response
                });
            // The scroll area shrinks to its text, which is rarely a whole
            // number of pixels tall: the field ends on the next pixel.
            let mut bottom = (output.inner_rect.bottom() * ppp).ceil() / ppp;
            if multi.counter {
                let count = self.text.chars().count();
                let label = counter_text(count, self.char_limit);
                let galley = ui.painter().layout_no_wrap(
                    label,
                    theme.shape.type_scale.caption.font_id(ui.ctx()),
                    theme.muted_foreground,
                );
                let pos = pos2(inner.right() - galley.size().x, bottom + 4.0).round_to_pixels(ppp);
                bottom = pos.y + galley.size().y;
                ui.painter().galley(pos, galley, theme.muted_foreground);
            }
            y = bottom + padding_bottom;
            output.inner
        } else {
            let row = Rect::from_min_size(pos2(origin.x, y), vec2(width, height));
            y = row.bottom();
            let group_inset = 6.0;
            let start = std::mem::take(&mut self.start);
            let has_start = !start.is_empty();
            let mut text_left = row.left() + padding;
            if has_start {
                let left = if self.group {
                    row.left() + group_inset
                } else {
                    row.left() + padding
                };
                let rect = Rect::from_min_max(pos2(left, row.top()), row.max);
                let (used, _) = self.show_slots(
                    ui,
                    start,
                    rect,
                    Layout::left_to_right(Align::Center),
                    theme,
                    enabled,
                    id.with("start"),
                );
                text_left = used.right() + if self.group { 8.0 } else { gap };
            }

            let mut end = Vec::new();
            if self.loading {
                end.push(Slot::Spinner);
            }
            if self.mask_toggle {
                end.push(if revealed {
                    Slot::Button(glyphs::eye_off, "Hide password", Action::ToggleMask)
                } else {
                    Slot::Button(glyphs::eye, "Show password", Action::ToggleMask)
                });
            }
            if self.cleanable && editable && !self.loading && !self.text.is_empty() {
                end.push(Slot::Button(crate::alert::icons::x, "Clear", Action::Clear));
            }
            end.append(&mut self.end);
            let has_end = !end.is_empty();
            let mut text_right = row.right() - padding;
            let mut action = None;
            if has_end {
                let right = if self.group {
                    row.right() - group_inset
                } else {
                    row.right() - padding
                };
                let rect = Rect::from_min_max(row.min, pos2(right, row.bottom()));
                end.reverse();
                let (used, clicked) = self.show_slots(
                    ui,
                    end,
                    rect,
                    Layout::right_to_left(Align::Center),
                    theme,
                    enabled,
                    id.with("end"),
                );
                text_right = used.left() - if self.group { 8.0 } else { gap };
                action = clicked;
            }
            if action == Some(Action::ToggleMask) {
                ui.data_mut(|data| data.insert_temp(revealed_key, !revealed));
                ui.memory_mut(|memory| memory.request_focus(edit_id));
            }
            if action == Some(Action::Clear) {
                self.text.clear();
                changed = true;
                ui.memory_mut(|memory| memory.request_focus(edit_id));
            }

            // Centred on the capitals, as the icons and buttons beside the
            // text are, not on egui's text box (see `paint::line_rect`).
            let text_rect = crate::paint::line_rect(
                ui.ctx(),
                row.center().y,
                &font,
                egui::Rangef::new(
                    (text_left * ppp).round() / ppp,
                    text_right.max(text_left + 24.0),
                ),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .id_salt(id.with("text"))
                    .max_rect(text_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            if !enabled {
                child.disable();
            }
            // One style for every field alike, not a copy each.
            let key = (
                "fastframe_ui::input_text",
                theme.selection,
                theme.caret,
                row_height.to_bits(),
            );
            crate::derived_style::set_derived_style(&mut child, key, |style| {
                text_style(&mut style.visuals, theme);
                // egui grows a text field to its control height (20 points)
                // from the top, which would drop the text below the icons and
                // buttons beside it; the field is one line of text tall
                // instead.
                style.spacing.interact_size.y = row_height;
                // Laid out as the text typed into it and `paint::line_rect`
                // are, on the line's baseline, not centred in egui's rounded
                // row.
                style.override_text_valign = Some(egui::Align::BOTTOM);
            });
            let mut shown: &str = self.text.as_str();
            let buffer: &mut dyn egui::TextBuffer = if self.readonly {
                &mut shown
            } else {
                &mut *self.text
            };
            let mut edit = TextEdit::singleline(buffer)
                .id(edit_id)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .font(font.clone())
                .text_color(foreground)
                .hint_text(hint)
                .desired_width(text_rect.width())
                .align(egui::Align2([align, Align::Center]))
                .password(self.masked && !revealed);
            if let Some(limit) = self.char_limit {
                edit = edit.char_limit(limit);
            }
            let response = edit.show(&mut child).response.response;
            if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                submitted = true;
            }
            response
        };

        let bottom = std::mem::take(&mut self.bottom);
        if !bottom.is_empty() {
            let rect = Rect::from_min_max(
                pos2(origin.x + block_padding, y),
                pos2(origin.x + width - block_padding, y + height),
            );
            y = self
                .show_slots(
                    ui,
                    bottom,
                    rect,
                    Layout::left_to_right(Align::Min),
                    theme,
                    enabled,
                    id.with("bottom"),
                )
                .0
                .bottom()
                + 8.0;
        }

        let total = Rect::from_min_max(origin, pos2(origin.x + width, y.max(origin.y + height)));
        ui.data_mut(|data| data.insert_temp(frame_key, total));
        ui.advance_cursor_after_rect(total);

        let focused = enabled && response.has_focus();
        ui.data_mut(|data| data.insert_temp(focus_key, focused));
        let radius = field_radius(theme, self.rounded, height);
        let state = InputState {
            hovered: enabled && ui.rect_contains_pointer(total),
            focused,
            enabled,
            invalid: self.invalid,
        };
        let kind = if self.group {
            InputKind::Group
        } else {
            InputKind::Field
        };
        paint_frame(
            ui,
            style,
            background,
            total,
            kind,
            size,
            state,
            radius,
            self.focus_ring,
        );

        if let Some(label) = self.label.as_deref() {
            ui.ctx()
                .accesskit_node_builder(edit_id, |node| node.set_label(label));
        }
        let mut response = response.union(frame).with_new_rect(total);
        if changed {
            response.mark_changed();
        }
        InputResponse {
            response,
            submitted,
        }
    }

    /// Shows `slots` in `rect` with `layout` and returns the rect they took
    /// and the action of a field button clicked.
    #[allow(clippy::too_many_arguments, reason = "an internal layout step")]
    fn show_slots(
        &self,
        ui: &mut Ui,
        slots: Vec<Slot<'a>>,
        rect: Rect,
        layout: Layout,
        theme: &Tokens,
        enabled: bool,
        id: Id,
    ) -> (Rect, Option<Action>) {
        let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect).layout(layout));
        let size = self.resolved_size();
        let gap = if self.group { 8.0 } else { slot_gap(size) };
        crate::derived_style::set_derived_style(
            &mut child,
            ("fastframe_ui::input_slots", gap.to_bits()),
            |style| style.spacing.item_spacing.x = gap,
        );
        if !enabled {
            child.disable();
            child.multiply_opacity(0.5);
        }
        let mut action = None;
        for slot in slots {
            action = slot.show(&mut child, size, theme).or(action);
        }
        (child.min_rect(), action)
    }
}

/// Runs one frame of `add` in `ctx` with `input`, for tests that span
/// several frames, and returns what the platform should do.
#[cfg(test)]
pub(crate) fn test_frame(
    ctx: &egui::Context,
    input: egui::RawInput,
    mut add: impl FnMut(&mut Ui),
) -> egui::PlatformOutput {
    let mut output = ctx.run_ui(input, |ui| add(ui));
    output.textures_delta.clear();
    output.platform_output
}

/// Gives a field's text the theme's selection and caret colours.
pub(crate) fn style_text(ui: &mut Ui, theme: &Tokens) {
    text_style(ui.visuals_mut(), theme);
}

/// [`style_text`] on `visuals`.
fn text_style(visuals: &mut egui::Visuals, theme: &Tokens) {
    visuals.selection.bg_fill = theme.selection;
    visuals.text_cursor.stroke = Stroke::new(2.0, theme.caret);
    visuals.extreme_bg_color = Color32::TRANSPARENT;
}

/// The character counter under a text area: the count, out of the limit
/// when there is one.
pub(crate) fn counter_text(count: usize, limit: Option<usize>) -> String {
    match limit {
        Some(limit) => format!("{count} / {limit}"),
        None => count.to_string(),
    }
}

impl egui::Widget for Input<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response
    }
}

/// An input group: an [`Input`] or a [`crate::Textarea`] with
/// text, icons and buttons joined to it inside one border, and rows above
/// or below it for a toolbar.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, site: &mut String) {
/// use fastframe_ui::{Button, Input, InputGroup};
///
/// InputGroup::new()
///     .start_text("https://")
///     .end_text(".com")
///     .show(ui, Input::new(site).placeholder("example"));
///
/// let mut searched = false;
/// InputGroup::new()
///     .end(|ui| searched = ui.add(Button::ghost("Search").xsmall()).clicked())
///     .show(ui, Input::new(site));
/// # }
/// ```
#[must_use = "show it with `group.show(ui, input)`"]
#[derive(Default)]
pub struct InputGroup<'a> {
    start: Vec<Slot<'a>>,
    end: Vec<Slot<'a>>,
    top: Vec<Slot<'a>>,
    bottom: Vec<Slot<'a>>,
    size: Option<Size>,
    style: Option<&'a (dyn InputStyle + 'static)>,
    disabled: bool,
    invalid: bool,
}

impl<'a> std::fmt::Debug for InputGroup<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InputGroup").finish_non_exhaustive()
    }
}

impl<'a> InputGroup<'a> {
    /// An empty group.
    pub fn new() -> Self {
        Self::default()
    }

    /// Muted text before the field's text.
    pub fn start_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.start.push(Slot::Text(text.into()));
        self
    }

    /// Muted text after the field's text.
    pub fn end_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.end.push(Slot::Text(text.into()));
        self
    }

    /// Anything before the field's text, such as a [`crate::Button`].
    pub fn start(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.start.push(Slot::Ui(Box::new(add)));
        self
    }

    /// Anything after the field's text, such as a [`crate::Button`] or a
    /// [`crate::Kbd`].
    pub fn end(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.end.push(Slot::Ui(Box::new(add)));
        self
    }

    /// A row above the field, inside the border.
    pub fn top(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.top.push(Slot::Ui(Box::new(add)));
        self
    }

    /// A row below the field, inside the border: a text area's toolbar.
    pub fn bottom(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.bottom.push(Slot::Ui(Box::new(add)));
        self
    }

    /// The size of the field and its text. Without it, the field's own.
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Draws the group's frame with `style` instead of the style set around
    /// it. The field's own style gives way to the group's.
    pub fn style(mut self, style: &'a (dyn InputStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// Greys out the field and everything in the group.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws the group in the danger colour.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Shows the group around a single-line `input`.
    pub fn show(self, ui: &mut Ui, input: Input<'a>) -> InputResponse {
        self.join(input).show(ui)
    }

    /// Shows the group around a multi-line `textarea`.
    pub fn show_textarea(self, ui: &mut Ui, textarea: crate::Textarea<'a>) -> InputResponse {
        self.join(textarea.into_input()).show(ui)
    }

    fn join(self, mut input: Input<'a>) -> Input<'a> {
        input.group = true;
        input.style = self.style;
        if let Some(size) = self.size {
            input.size = Some(size);
        }
        input.disabled |= self.disabled;
        input.invalid |= self.invalid;
        let mut start = self.start;
        start.append(&mut input.start);
        input.start = start;
        input.end.extend(self.end);
        input.top.extend(self.top);
        input.bottom.extend(self.bottom);
        input
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// shadcn's `Input` pads its text by `px-3`, as its pickers and
    /// comboboxes do, not by a button's `px-4`.
    #[test]
    fn a_bordered_field_starts_its_text_12_points_in() {
        let ctx = egui::Context::default();
        crate::set_look(&ctx, crate::Look::shadcn());
        let mut field = Rect::NOTHING;
        let mut text_left = None;
        for _ in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(300.0);
                let mut name = "Fern Post".to_owned();
                field = ui.add(Input::new(&mut name)).rect;
            });
            output.textures_delta.clear();
            let mut stack: Vec<egui::Shape> = output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
            while let Some(shape) = stack.pop() {
                match shape {
                    egui::Shape::Vec(shapes) => stack.extend(shapes),
                    egui::Shape::Text(text) if text.galley.text() == "Fern Post" => {
                        text_left = Some(text.pos.x + text.galley.rect.left());
                    }
                    _ => {}
                }
            }
        }
        let left = text_left.expect("the field draws its text") - field.left();
        assert!((left - 12.0).abs() < 0.5, "text starts {left} in");
    }

    /// A field given an id takes the keyboard when the app asks by that
    /// id, from outside the code that draws it.
    #[test]
    fn a_field_with_an_id_is_focused_from_elsewhere() {
        let ctx = egui::Context::default();
        let search = Id::unique("search");
        let mut focused = Vec::new();
        for frame in 0..3 {
            if frame == 1 {
                Input::focus(&ctx, search);
            }
            test_frame(&ctx, egui::RawInput::default(), |ui| {
                let mut other = String::new();
                ui.add(Input::new(&mut other));
                let mut query = String::new();
                let shown = Input::search(&mut query).id(search).show(ui);
                focused.push(shown.response.has_focus());
            });
        }
        assert_eq!(focused, [false, true, true]);
    }

    #[test]
    fn fields_side_by_side_or_in_sibling_uis_have_their_own_ids() {
        let ctx = egui::Context::default();
        let mut ids = Vec::new();
        test_frame(&ctx, egui::RawInput::default(), |ui| {
            ids.clear();
            let (mut a, mut b, mut c) = (String::new(), String::new(), String::new());
            ids.push(ui.add(Input::new(&mut a)).id);
            ids.push(ui.add(Input::new(&mut b)).id);
            let rect = ui.available_rect_before_wrap();
            let mut sibling = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            ids.push(sibling.add(Input::new(&mut c)).id);
            let mut other = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            ids.push(other.add(Input::new(&mut c)).id);
        });
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "{ids:?}");
    }

    #[test]
    fn the_text_sits_in_the_middle_of_its_field() {
        let ctx = egui::Context::default();
        let mut text = "Rust".to_owned();
        let mut whole = egui::Rect::NOTHING;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            whole = Input::new(&mut text).cleanable(true).show(ui).response.rect;
        });
        output.textures_delta.clear();
        // The ink of the painted capital R, wherever egui put it.
        let capital = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if shape.galley.text() == "Rust" => {
                    let glyph = &shape.galley.rows[0].glyphs[0];
                    let top = shape.pos.y + glyph.pos.y + glyph.uv_rect.offset.y;
                    Some(top..=top + glyph.uv_rect.size.y)
                }
                _ => None,
            })
            .expect("the text is painted");
        let centre = (capital.start() + capital.end()) / 2.0;
        // Within the half pixel egui rounds the text's position to.
        assert!(
            (centre - whole.center().y).abs() <= 0.5,
            "the capitals centred in the field: {capital:?} in {whole:?}"
        );
    }

    #[test]
    fn a_field_uses_the_input_colours() {
        let light = Tokens::light();
        let normal = field_look(&light, FieldState::default(), false);
        assert_eq!(normal.background, light.background);
        assert_eq!(normal.border, light.input);
        assert_eq!(normal.ring, None);
        assert_eq!(normal.text, light.foreground);

        let dark = Tokens::dark();
        let normal = field_look(&dark, FieldState::default(), false);
        assert_eq!(normal.background, with_opacity(dark.input, 0.3));
    }

    #[test]
    fn a_focused_field_borders_and_rings_in_the_ring_colour() {
        let theme = Tokens::light();
        let focused = field_look(
            &theme,
            FieldState {
                focused: true,
                ..FieldState::default()
            },
            false,
        );
        assert_eq!(focused.border, theme.ring);
        assert_eq!(focused.ring, Some(with_opacity(theme.ring, 0.6)));
    }

    #[test]
    fn an_invalid_field_is_drawn_in_the_danger_colour_even_when_focused() {
        for theme in [Tokens::light(), Tokens::dark()] {
            let invalid = field_look(
                &theme,
                FieldState {
                    focused: true,
                    invalid: true,
                    ..FieldState::default()
                },
                true,
            );
            assert_eq!(invalid.border, theme.danger.background);
            let opacity = if theme.dark { 0.4 } else { 0.2 };
            assert_eq!(
                invalid.ring,
                Some(with_opacity(theme.danger.background, opacity))
            );
        }
    }

    #[test]
    fn a_disabled_field_mutes_its_text_and_drops_the_ring() {
        let theme = Tokens::light();
        let disabled = field_look(
            &theme,
            FieldState {
                focused: true,
                disabled: true,
                invalid: false,
            },
            false,
        );
        assert_eq!(disabled.text, theme.muted_foreground);
        assert_eq!(disabled.ring, None);
        assert_eq!(disabled.background, with_opacity(theme.input, 0.4));
    }

    #[test]
    fn a_group_is_clear_in_light_themes_and_washed_in_dark_ones() {
        let light = Tokens::light();
        assert_eq!(
            field_look(&light, FieldState::default(), true).background,
            Color32::TRANSPARENT
        );
        let dark = Tokens::dark();
        assert_eq!(
            field_look(&dark, FieldState::default(), true).background,
            with_opacity(dark.input, 0.3)
        );
    }

    #[test]
    fn right_to_left_text_is_found_by_its_first_letter() {
        assert!(!base_rtl("Hello"));
        assert!(base_rtl("שלום"));
        assert!(base_rtl("مرحبا world"));
        assert!(base_rtl("123 שלום"));
        assert!(!base_rtl("world مرحبا"));
        assert!(!base_rtl(""));
        assert!(!base_rtl("123"));
    }

    #[test]
    fn inputs_are_as_tall_as_buttons() {
        let ctx = egui::Context::default();
        assert_eq!(input_height(&ctx, Size::XSmall), 24.0);
        assert_eq!(input_height(&ctx, Size::Small), 32.0);
        assert_eq!(input_height(&ctx, Size::Medium), 36.0);
        assert_eq!(input_height(&ctx, Size::Large), 40.0);
    }

    #[test]
    fn an_input_takes_its_height_and_width() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                let mut text = String::from("hello");
                rects.push(ui.add(Input::new(&mut text).size(size).width(200.0)).rect);
            }
        });
        let heights: Vec<f32> = rects.iter().map(|rect| rect.height()).collect();
        assert_eq!(heights, vec![24.0, 32.0, 36.0, 40.0]);
        assert!(rects.iter().all(|rect| rect.width() == 200.0));
    }

    #[test]
    fn a_group_with_a_toolbar_grows_to_hold_it() {
        let mut height = 0.0;
        crate::test_ui(|ui| {
            let mut text = String::new();
            height = InputGroup::new()
                .bottom(|ui| {
                    ui.allocate_exact_size(vec2(20.0, 24.0), Sense::hover());
                })
                .show(ui, Input::new(&mut text).width(200.0))
                .response
                .rect
                .height();
        });
        assert_eq!(height, 36.0 + 24.0 + 8.0);
    }

    #[test]
    fn the_counter_shows_the_limit_when_there_is_one() {
        assert_eq!(counter_text(3, Some(100)), "3 / 100");
        assert_eq!(counter_text(3, None), "3");
    }

    /// Records the kinds of field it is asked to paint.
    struct Recorder(std::sync::Mutex<Vec<(InputKind, Size)>>);

    impl InputStyle for &'static Recorder {
        fn paint(&self, _: &Ui, field: &InputConfiguration<'_>) {
            self.0.lock().unwrap().push((field.kind, field.size));
        }
    }

    #[test]
    fn the_style_around_a_field_reaches_every_kind_and_its_own_wins() {
        use crate::UiExt;
        static AROUND: Recorder = Recorder(std::sync::Mutex::new(Vec::new()));
        crate::test_ui(|ui| {
            ui.control_size(Size::Small, |ui| {
                ui.input_style(&AROUND, |ui| {
                    let mut text = String::new();
                    let mut number = 3.0;
                    let mut code = String::new();
                    ui.add(Input::new(&mut text));
                    ui.add(crate::Textarea::new(&mut text));
                    InputGroup::new().show(ui, Input::new(&mut text));
                    ui.add(crate::NumberInput::new(&mut number));
                    ui.add(crate::OtpInput::new(&mut code, 2));
                    ui.add(Input::new(&mut text).style(&input_styles::Plain));
                });
            });
        });
        let small = Size::Small;
        assert_eq!(
            *AROUND.0.lock().unwrap(),
            vec![
                (InputKind::Field, small),
                (InputKind::Field, small),
                (InputKind::Group, small),
                (InputKind::Number, small),
                (InputKind::Code, small),
                (InputKind::Code, small),
            ]
        );
    }

    #[test]
    fn escape_clears_a_search_field() {
        let ctx = egui::Context::default();
        let mut text = String::from("query");
        let run = |events: Vec<egui::Event>, text: &mut String| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut changed = false;
            test_frame(&ctx, input, |ui| {
                let response = ui.add(Input::search(text).id_salt("search").width(200.0));
                changed = response.changed();
            });
            changed
        };
        run(Vec::new(), &mut text);
        // Give the field the keyboard by tabbing to it.
        run(
            vec![egui::Event::Key {
                key: Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            &mut text,
        );
        // Focus moves at the end of that frame; let the field see it.
        run(Vec::new(), &mut text);
        let changed = run(
            vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            &mut text,
        );
        assert!(changed);
        assert!(text.is_empty());
    }

    fn key_event(key: Key, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// Shows `field` for a frame, tabs to it, then sends `event`, and
    /// returns what the field reported for that last frame.
    fn after_key(
        mut field: impl FnMut(&mut Ui) -> InputResponse,
        event: egui::Event,
    ) -> InputResponse {
        let ctx = egui::Context::default();
        let mut last = None;
        for events in [
            Vec::new(),
            vec![key_event(Key::Tab, Modifiers::NONE)],
            Vec::new(),
            vec![event],
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            test_frame(&ctx, input, |ui| last = Some(field(ui)));
        }
        last.expect("the field was shown")
    }

    #[test]
    fn shift_escape_leaves_a_search_field_alone() {
        let mut text = String::from("query");
        let response = after_key(
            |ui| {
                Input::search(&mut text)
                    .id_salt("search")
                    .width(200.0)
                    .show(ui)
            },
            key_event(Key::Escape, Modifiers::SHIFT),
        );
        assert!(!response.response.changed());
        assert_eq!(text, "query");
    }

    #[test]
    fn enter_submits_a_text_area_and_shift_enter_does_not() {
        for (modifiers, submits) in [(Modifiers::NONE, true), (Modifiers::SHIFT, false)] {
            let mut text = String::from("hello");
            let response = after_key(
                |ui| {
                    crate::Textarea::new(&mut text)
                        .submit_on_enter(true)
                        .id_salt("composer")
                        .width(200.0)
                        .show(ui)
                },
                key_event(Key::Enter, modifiers),
            );
            assert_eq!(response.submitted, submits, "{modifiers:?}");
        }
    }
}
