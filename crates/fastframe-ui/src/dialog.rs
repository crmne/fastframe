//! Dialogs and alert dialogs: a modal surface over the theme's overlay
//! scrim, as gpui-kit's `Dialog` and `AlertDialog`.
//!
//! The modal mechanics (the layer that blocks what is beneath and keeps
//! Tab inside, the scrim, Escape and click-outside closing, and focus
//! moving in and back out to the opener) live here too, and the sheet
//! shares them.

use std::cell::Cell;

use egui::epaint::ClippedShape;
use egui::{
    Align, Area, Color32, Context, CornerRadius, Frame, Id, IdMap, Image, LayerId, Layout, Margin,
    Order, Rect, Response, Role, Sense, Shadow, Stroke, Ui, UiBuilder, UiKind, Vec2, ViewportId,
    WidgetInfo, WidgetText, pos2, vec2,
};

use crate::alert::icons;
use crate::color::with_opacity;
use crate::keys::consume_plain_key;
use crate::progress::cubic_bezier;
use crate::{Button, ButtonRole, Tokens, tokens};

/// How far a dialog keeps from the window's edges, in points (gpui-kit's
/// `spacing.lg`).
const MARGIN: f32 = 16.0;

/// How far each dialog opened over another sits below it, in points.
const STACK_OFFSET: f32 = 16.0;

/// A dialog's default width, in points (shadcn's `sm:max-w-lg`).
const DEFAULT_WIDTH: f32 = 512.0;

/// A dialog's smallest height, in points (gpui-kit's `min_h_24`).
const MIN_HEIGHT: f32 = 96.0;

/// How a dialog appears and leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DialogEntrance {
    /// Slides down from the top of the window to its place while fading
    /// in, over 250 ms. The default, as gpui-kit.
    #[default]
    SlideDown,
    /// Fades in place, over 180 ms.
    Fade,
    /// Fades while rising the last four points into place, over 180 ms.
    FadeSlide,
    /// Appears and leaves at once.
    None,
}

impl DialogEntrance {
    /// How long the entrance (and the exit) takes, in seconds.
    pub(crate) fn duration(self) -> f32 {
        match self {
            Self::SlideDown => 0.25,
            Self::Fade | Self::FadeSlide => 0.18,
            Self::None => 0.0,
        }
    }

    fn easing(self) -> fn(f32) -> f32 {
        match self {
            Self::SlideDown => ease_slide_down,
            Self::Fade | Self::FadeSlide | Self::None => ease_enter,
        }
    }
}

/// gpui-kit's slide-down curve, `cubic-bezier(1/3, 0.72, 2/3, 1)`.
fn ease_slide_down(x: f32) -> f32 {
    cubic_bezier((1.0 / 3.0, 0.72), (2.0 / 3.0, 1.0), x)
}

/// gpui-kit's `easing_enter` motion token, `cubic-bezier(0.16, 1, 0.3, 1)`.
pub(crate) fn ease_enter(x: f32) -> f32 {
    cubic_bezier((0.16, 1.0), (0.3, 1.0), x)
}

/// A modal dialog over a dimmed window, as gpui-kit's `Dialog`: a title,
/// a description, a scrolling body and a footer of buttons, with a close
/// button in the corner.
///
/// It shows while `open` is `true` and sets it to `false` when it closes
/// itself: on Escape, on a click outside, on its close button, or when a
/// widget inside calls [`Ui::close`]. Show it every frame with a flag the
/// app keeps, or only while the app holds what it shows (`if let
/// Some(item) = &self.editing { ... }`): either way it animates in, and
/// once the app stops showing it, it fades out its last frame on its own.
/// While it is open nothing beneath takes clicks or focus, and Tab stays
/// inside. Opened from the keyboard, it moves focus to its first control,
/// and on closing gives focus back to the control that had it.
///
/// The body starts the look's group gap under the header, so a
/// confirmation's sentences read on from it; a body that starts with a
/// [`Form`](crate::Form) starts a section gap under it instead.
///
/// The footer lays its buttons out from the right edge, as all four apps
/// do: add the confirming one first, then Cancel, and they read Cancel,
/// then the action.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, open: &mut bool) {
/// use fastframe_ui::{Button, Dialog};
///
/// if ui.add(Button::new("Edit profile")).clicked() {
///     *open = true;
/// }
/// Dialog::new("edit-profile")
///     .title("Edit profile")
///     .description("Make changes to your profile here.")
///     .footer(|ui| {
///         if ui.add(Button::primary("Save")).clicked() {
///             ui.close();
///         }
///         if ui.add(Button::new("Cancel")).clicked() {
///             ui.close();
///         }
///     })
///     .show(ui.ctx(), open, |ui| {
///         ui.label("Your name and email.");
///     });
/// # }
/// ```
#[must_use = "show it with `dialog.show(ctx, &mut open, |ui| ...)`"]
pub struct Dialog<'a> {
    id: Id,
    title: Option<WidgetText>,
    description: Option<WidgetText>,
    icon: Option<Image<'a>>,
    footer: Option<Footer<'a>>,
    width: f32,
    margin_top: Option<f32>,
    centered: bool,
    close_button: bool,
    overlay: bool,
    overlay_closable: bool,
    keyboard: bool,
    entrance: DialogEntrance,
    padding: Option<f32>,
    role: Role,
    footer_takes_focus: bool,
}

impl<'a> std::fmt::Debug for Dialog<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dialog").finish_non_exhaustive()
    }
}

/// What a footer is told about the pass it is drawn in.
#[derive(Clone, Copy, Debug)]
struct FooterPass {
    /// Focus moves into the dialog this pass.
    focus_in: bool,
    /// The dialog is the top modal one and open.
    active: bool,
}

type Footer<'a> = Box<dyn FnOnce(&mut Ui, FooterPass) + 'a>;

/// What [`Dialog::show`] returns.
#[derive(Debug)]
pub struct DialogResponse<R> {
    /// What the body returned, while the dialog is shown.
    pub inner: Option<R>,
    /// The dialog's surface, while it is shown.
    pub response: Option<Response>,
    /// Whether the dialog closed itself this frame (Escape, a click
    /// outside, its close button or [`Ui::close`]).
    pub closed: bool,
}

impl<'a> Dialog<'a> {
    /// A dialog with an id unique among the window's dialogs.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id: Id::unique(id_salt),
            title: None,
            description: None,
            icon: None,
            footer: None,
            width: DEFAULT_WIDTH,
            margin_top: None,
            centered: false,
            close_button: true,
            overlay: true,
            overlay_closable: true,
            keyboard: true,
            entrance: DialogEntrance::SlideDown,
            padding: None,
            role: Role::Dialog,
            footer_takes_focus: false,
        }
    }

    /// The title, in 16-point semibold text. Screen readers name the
    /// dialog by it.
    pub fn title(mut self, title: impl Into<WidgetText>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A line of explanation under the title, in muted 14-point text.
    pub fn description(mut self, description: impl Into<WidgetText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The footer, laid out right to left: add the confirming button
    /// first. A button that should close the dialog calls [`Ui::close`].
    pub fn footer(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.footer = Some(Box::new(move |ui, _| add(ui)));
        self
    }

    /// The width, in points, 512 by default. It narrows to fit a small
    /// window.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// How far below the window's top the dialog sits, in points, instead
    /// of a tenth of the window's height.
    pub fn margin_top(mut self, margin_top: f32) -> Self {
        self.margin_top = Some(margin_top);
        self
    }

    /// Centres the dialog vertically instead.
    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    /// Whether to show the close button in the corner (shown by default).
    pub fn close_button(mut self, close_button: bool) -> Self {
        self.close_button = close_button;
        self
    }

    /// Whether to dim the window behind the dialog (dimmed by default).
    /// Without the scrim a click outside does not close it, and what is
    /// beneath still takes no clicks.
    pub fn overlay(mut self, overlay: bool) -> Self {
        self.overlay = overlay;
        self
    }

    /// Whether a click on the scrim closes the dialog (it does by default).
    pub fn overlay_closable(mut self, overlay_closable: bool) -> Self {
        self.overlay_closable = overlay_closable;
        self
    }

    /// Whether Escape closes the dialog (it does by default).
    pub fn keyboard(mut self, keyboard: bool) -> Self {
        self.keyboard = keyboard;
        self
    }

    /// How the dialog appears and leaves.
    pub fn entrance(mut self, entrance: DialogEntrance) -> Self {
        self.entrance = entrance;
        self
    }

    /// The padding around the content, in points, instead of the theme's
    /// [`dialog`](crate::Metrics::dialog) padding (16 in gpui-kit's).
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Shows the dialog while `open`, with `add_body` drawing its body,
    /// which scrolls when it is taller than the window allows. Shown after
    /// `open` turns `false`, it keeps drawing the body, without taking
    /// input, while it animates out; not shown any more, it fades out the
    /// frame it last drew.
    pub fn show<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> DialogResponse<R> {
        let id = self.id;
        let entrance = self.entrance;
        let options = ModalOptions {
            keyboard: self.keyboard,
            backdrop_closes: self.overlay && self.overlay_closable,
            scrim: self.overlay,
            enter_time: entrance.duration(),
            exit_time: entrance.duration(),
            easing: entrance.easing(),
        };
        let theme = tokens(ctx);
        let output = show_modal(ctx, id, open, &options, |ui, pass| {
            self.surface(ui, pass, &theme, add_body)
        });
        match output {
            Some(output) => DialogResponse {
                inner: Some(output.inner.0),
                response: Some(output.inner.1),
                closed: output.closed,
            },
            None => DialogResponse {
                inner: None,
                response: None,
                closed: false,
            },
        }
    }

    /// The same dialog with `footer`, which may borrow for less long.
    fn with_footer<'b>(self, footer: Footer<'b>) -> Dialog<'b>
    where
        'a: 'b,
    {
        Dialog {
            id: self.id,
            title: self.title,
            description: self.description,
            icon: self.icon,
            footer: Some(footer),
            width: self.width,
            margin_top: self.margin_top,
            centered: self.centered,
            close_button: self.close_button,
            overlay: self.overlay,
            overlay_closable: self.overlay_closable,
            keyboard: self.keyboard,
            entrance: self.entrance,
            padding: self.padding,
            role: self.role,
            footer_takes_focus: self.footer_takes_focus,
        }
    }

    fn surface<R>(
        self,
        ui: &mut Ui,
        pass: &ModalPass,
        theme: &Tokens,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> (R, Response) {
        let ctx = ui.ctx().clone();
        let id = self.id;
        let depth = next_depth(&ctx);
        let height_id = id.with("height");
        let footer_height_id = id.with("footer-height");
        let last_height = ctx.data(|data| data.get_temp::<f32>(height_id));
        if self.centered && last_height.is_none() {
            ctx.request_discard("a centred dialog measures its height");
        }
        let place = place(
            pass.screen,
            self.width,
            self.margin_top,
            self.centered,
            depth,
            last_height.unwrap_or(MIN_HEIGHT),
        );
        let slide = Slide {
            entrance: self.entrance,
            rest: place.min.y,
            top_limit: pass.screen.top() + MARGIN,
        };
        pass.slide.set(Some(slide));
        let top = slide.top(pass.eased);
        let rect = Rect::from_min_size(pos2(place.min.x, top), vec2(place.width(), place.height()));
        let padding = self.padding.unwrap_or(theme.shape.metrics.dialog.padding.x);
        let title = self.title;
        let description = self.description;
        let icon = self.icon;
        let footer = self.footer;
        let footer_takes_focus = self.footer_takes_focus;
        let label = title.as_ref().map(|title| title.text().to_owned());
        if pass.focus_in && !footer_takes_focus {
            move_focus_in(&ctx);
        }
        let footer_pass = FooterPass {
            focus_in: pass.focus_in,
            active: pass.active,
        };
        let max_height = place.height();

        // What the dialog holds cuts itself out of the dialog's colour.
        let scope = crate::environment::with::<crate::environment::BackdropKey, _>(
            ui,
            theme.popover,
            |ui| {
                ui.scope_builder(
                    UiBuilder::new()
                        .id_salt(id.with("surface"))
                        .max_rect(rect)
                        .sense(Sense::click())
                        .layout(Layout::top_down(Align::Min)),
                    |ui| {
                        if self.entrance != DialogEntrance::None {
                            ui.set_opacity(pass.eased);
                        }
                        let frame = frame(theme, padding).show(ui, |ui| {
                            // The frame's hairline border sits outside its padding.
                            let inner_width = (rect.width() - 2.0 * padding - 2.0).max(0.0);
                            ui.set_width(inner_width);
                            ui.set_min_height((MIN_HEIGHT - 2.0 * padding).max(0.0));
                            let space = crate::theme::spacing(ui.ctx());
                            ui.spacing_mut().item_spacing = vec2(space.small, space.small);
                            let header_room = if self.close_button {
                                // Keep the title clear of the close button.
                                24.0 + (padding - 10.0).max(8.0) - padding + 4.0
                            } else {
                                0.0
                            };
                            let has_header = header(
                                ui,
                                theme,
                                title,
                                description,
                                icon,
                                (inner_width - header_room.max(0.0)).max(0.0),
                            );
                            let footer_height = if footer.is_some() {
                                ctx.data(|data| data.get_temp::<f32>(footer_height_id))
                                    .unwrap_or(32.0)
                                    + padding.max(8.0)
                            } else {
                                0.0
                            };
                            // The header stands apart from the body by shadcn's
                            // `gap-4`, the look's group gap, past the item spacing
                            // already under it: text under it reads on from the
                            // description. A form that starts the body stands a
                            // section apart, more than its rows are from each
                            // other, so its first label does not read as part of
                            // the header. An empty body, an alert's, takes no gap,
                            // so its buttons stay where they were.
                            let form_first_id = id.with("form-first");
                            let form_first = ctx
                                .data(|data| data.get_temp::<bool>(form_first_id))
                                .unwrap_or(false);
                            let header_gap = if has_header {
                                (body_gap(space, form_first) - space.small).max(0.0)
                            } else {
                                0.0
                            };
                            let used = ui.min_rect().height();
                            let body_max = (max_height
                                - 2.0 * padding
                                - used
                                - header_gap
                                - footer_height
                                - 8.0)
                                .max(0.0);
                            let body_top = ui.cursor().min;
                            let mut body_ui = ui.new_child(
                                UiBuilder::new()
                                    .max_rect(Rect::from_min_size(
                                        body_top + vec2(0.0, header_gap),
                                        vec2(inner_width, body_max),
                                    ))
                                    .layout(Layout::top_down(Align::Min)),
                            );
                            let inner = egui::ScrollArea::vertical()
                                .id_salt(id.with("body"))
                                .max_height(body_max)
                                .auto_shrink([false, true])
                                .show(&mut body_ui, |ui| {
                                    ui.set_width(inner_width);
                                    let top = ui.cursor().min.y;
                                    let outer = ctx.data_mut(|data| {
                                        let outer =
                                            data.get_temp::<OpenBody>(Id::NULL.with(OPEN_BODY));
                                        data.insert_temp(
                                            Id::NULL.with(OPEN_BODY),
                                            OpenBody {
                                                top,
                                                form_first: false,
                                            },
                                        );
                                        outer
                                    });
                                    let inner = add_body(ui);
                                    let body = ctx.data_mut(|data| {
                                        let key = Id::NULL.with(OPEN_BODY);
                                        let body = data.get_temp::<OpenBody>(key);
                                        if let Some(outer) = outer {
                                            data.insert_temp(key, outer);
                                        } else {
                                            data.remove::<OpenBody>(key);
                                        }
                                        body
                                    });
                                    let now = body.is_some_and(|body| body.form_first);
                                    if now != form_first {
                                        ctx.data_mut(|data| data.insert_temp(form_first_id, now));
                                        ctx.request_discard(
                                            "a dialog's body changed what it starts with",
                                        );
                                    }
                                    inner
                                })
                                .inner;
                            let body_height = body_ui.min_rect().height();
                            let taken = if body_height > 0.0 {
                                header_gap + body_height
                            } else {
                                0.0
                            };
                            ui.allocate_exact_size(vec2(inner_width, taken), Sense::hover());
                            if let Some(footer) = footer {
                                ui.add_space((padding.max(8.0) - 8.0).max(0.0));
                                let footer_ui = ui.allocate_ui_with_layout(
                                    vec2(inner_width, 0.0),
                                    Layout::right_to_left(Align::Center),
                                    |ui| {
                                        let space = crate::theme::spacing(ui.ctx());
                                        ui.spacing_mut().item_spacing =
                                            vec2(space.small, space.small);
                                        footer(ui, footer_pass);
                                    },
                                );
                                let height = footer_ui.response.rect.height();
                                ctx.data_mut(|data| data.insert_temp(footer_height_id, height));
                            }
                            inner
                        });
                        let frame_rect = frame.response.rect;
                        if self.close_button {
                            let inset_top = (padding - 10.0).max(8.0);
                            let inset_right = (padding - 10.0).max(8.0);
                            let button_rect = Rect::from_min_size(
                                pos2(
                                    frame_rect.right() - inset_right - 24.0,
                                    frame_rect.top() + inset_top,
                                ),
                                Vec2::splat(24.0),
                            );
                            let close = ui.place(
                                button_rect,
                                Button::glyph_only(icons::x)
                                    .style(&crate::button_styles::Ghost)
                                    .small(),
                            );
                            close.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Close"));
                            if close.clicked() {
                                ui.close();
                            }
                        }
                        ctx.data_mut(|data| data.insert_temp(height_id, frame_rect.height()));
                        frame.inner
                    },
                )
            },
        );
        let response = scope.response;
        let role = self.role;
        response.widget_info(|| {
            let mut info = WidgetInfo::new(role);
            info.label.clone_from(&label);
            info
        });
        ctx.accesskit_node_builder(response.id, |node| node.set_modal());
        (scope.inner, response)
    }
}

/// The key of the [`OpenBody`] of the dialog whose body is being drawn.
const OPEN_BODY: &str = "fastframe-dialog-open-body";

/// The body a dialog is drawing, so a [`Form`](crate::Form) in it can say
/// it starts it.
#[derive(Clone, Copy, Debug)]
struct OpenBody {
    /// Where the body's content starts.
    top: f32,
    /// Whether a form starts there.
    form_first: bool,
}

/// Tells the dialog whose body is being drawn, if any, that a form starts
/// at `top`; it sets its header a section apart when that is the body's
/// start.
pub(crate) fn note_form(ctx: &Context, top: f32) {
    ctx.data_mut(|data| {
        let key = Id::NULL.with(OPEN_BODY);
        if let Some(mut body) = data.get_temp::<OpenBody>(key)
            && (top - body.top).abs() < 0.5
        {
            body.form_first = true;
            data.insert_temp(key, body);
        }
    });
}

/// The gap from a dialog's header to its body: shadcn's `gap-4`, the
/// look's group gap, before text; the look's section gap before a form.
pub(crate) fn body_gap(space: crate::Spacing, form_first: bool) -> f32 {
    if form_first {
        space.xlarge
    } else {
        space.large
    }
}

/// The title and description, beside an optional icon; whether there
/// was any.
fn header(
    ui: &mut Ui,
    theme: &Tokens,
    title: Option<WidgetText>,
    description: Option<WidgetText>,
    icon: Option<Image<'_>>,
    width: f32,
) -> bool {
    if title.is_none() && description.is_none() && icon.is_none() {
        return false;
    }
    let title_font = theme.shape.type_scale.title3.font_id(ui.ctx());
    let body_font = theme.shape.type_scale.body.font_id(ui.ctx());
    ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::left_to_right(Align::Min), |ui| {
        let space = crate::theme::spacing(ui.ctx());
        ui.spacing_mut().item_spacing = vec2(space.small, space.xsmall);
        if let Some(icon) = icon {
            ui.add(icon.fit_to_exact_size(Vec2::splat(20.0)));
        }
        let text_width = ui.available_width();
        ui.allocate_ui_with_layout(vec2(text_width, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(text_width);
            if let Some(title) = title {
                ui.scope(|ui| {
                    ui.style_mut().override_font_id = Some(title_font);
                    ui.add(
                        egui::Label::new(crate::bidi::label_text(
                            ui,
                            title.color(theme.foreground),
                            egui::TextWrapMode::Wrap,
                        ))
                        .wrap(),
                    );
                });
            }
            if let Some(description) = description {
                ui.scope(|ui| {
                    ui.style_mut().override_font_id = Some(body_font);
                    ui.add(
                        egui::Label::new(crate::bidi::label_text(
                            ui,
                            description.color(theme.muted_foreground),
                            egui::TextWrapMode::Wrap,
                        ))
                        .wrap(),
                    );
                });
            }
        });
    });
    true
}

/// The dialog's surface: the popover colour (a raised surface, lighter
/// than the page in a dark theme), a hairline border, the theme's
/// [`dialog`](crate::Metrics::dialog) corners (the large radius in
/// gpui-kit's) and gpui-kit's extra-large shadow.
fn frame(theme: &Tokens, padding: f32) -> Frame {
    let padding = padding.round().clamp(0.0, 127.0) as i8;
    Frame::new()
        .fill(theme.popover)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::from(
            theme.shape.metrics.dialog.radius.resolve(theme, 0.0),
        ))
        .inner_margin(Margin::same(padding))
        .shadow(surface_shadow(theme))
}

/// Tailwind's `shadow-xl` as one egui shadow: the 20-point drop with its
/// blur, at gpui-kit's ten per cent ink.
pub(crate) fn surface_shadow(theme: &Tokens) -> Shadow {
    theme.shadows().dialog
}

/// Where a dialog goes: its top-left corner, width and the tallest it may
/// grow, in a window of `screen`, as gpui-kit places it.
pub(crate) fn place(
    screen: Rect,
    width: f32,
    margin_top: Option<f32>,
    centered: bool,
    depth: usize,
    height: f32,
) -> Rect {
    let offset = depth as f32 * STACK_OFFSET;
    let width = width.min((screen.width() - 2.0 * MARGIN).max(0.0)).max(0.0);
    let x = ((screen.width() - width) / 2.0).round();
    let max_height = (screen.height() - 2.0 * MARGIN - offset).max(0.0);
    let height = height.min(max_height);
    let y = if centered {
        screen.height() / 2.0 - height / 2.0
    } else {
        margin_top.unwrap_or(screen.height() / 10.0)
    } + offset;
    let bottom_limit = (screen.height() - MARGIN - height).max(MARGIN);
    let y = y.clamp(MARGIN, bottom_limit).round();
    Rect::from_min_size(
        pos2(screen.left() + x, screen.top() + y),
        vec2(width, max_height),
    )
}

/// The surface's top while it is `eased` of the way in: sliding down from
/// the window's top, or rising the last four points, or in place.
pub(crate) fn surface_top(entrance: DialogEntrance, y: f32, eased: f32, top_limit: f32) -> f32 {
    let eased = eased.clamp(0.0, 1.0);
    match entrance {
        DialogEntrance::SlideDown => (y * eased).max(top_limit.min(y)),
        DialogEntrance::FadeSlide => {
            let travel = 4.0_f32.min((y - top_limit).max(0.0));
            y - travel * (1.0 - eased)
        }
        DialogEntrance::Fade | DialogEntrance::None => y,
    }
}

/// How a dialog's surface travels as it comes in and leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slide {
    entrance: DialogEntrance,
    /// The top it rests at, open.
    rest: f32,
    /// The highest it may start from.
    top_limit: f32,
}

impl Slide {
    /// The surface's top, on whole points, while it is `eased` of the way
    /// in.
    fn top(self, eased: f32) -> f32 {
        surface_top(self.entrance, self.rest, eased, self.top_limit).round()
    }
}

/// How many dialogs were shown before this one in this pass, so each one
/// opened over another sits a little lower.
fn next_depth(ctx: &Context) -> usize {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let entry =
            data.get_temp_mut_or_default::<(u64, usize)>(Id::unique("fastframe-ui-dialogs"));
        if entry.0 != pass {
            *entry = (pass, 0);
        }
        let depth = entry.1;
        entry.1 += 1;
        depth
    })
}

/// The confirm-or-cancel answer an [`AlertDialog`] gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlertDialogAction {
    /// The OK button, or Enter.
    Ok,
    /// The Cancel button, or Escape.
    Cancel,
}

/// What [`AlertDialog::show`] returns.
#[derive(Debug)]
pub struct AlertDialogResponse {
    /// The answer given this frame, if any.
    pub action: Option<AlertDialogAction>,
    /// The dialog's surface, while it is shown.
    pub response: Option<Response>,
}

/// A dialog that asks for a decision, as gpui-kit's `AlertDialog`: a
/// title, a description, and OK (or the action it names) with an optional
/// Cancel. A click outside never closes it; Escape answers Cancel and
/// Enter answers OK. Opened from the keyboard, focus starts on Cancel
/// when there is one, so a stray Enter does not confirm a destructive
/// action.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, open: &mut bool) {
/// use fastframe_ui::{AlertDialog, AlertDialogAction, Button};
///
/// if ui.add(Button::new("Delete file")).clicked() {
///     *open = true;
/// }
/// let answer = AlertDialog::new("delete-file")
///     .title("Delete this file?")
///     .description("It goes for good and cannot be restored.")
///     .confirm()
///     .ok_text("Delete")
///     .destructive()
///     .show(ui.ctx(), open);
/// if answer.action == Some(AlertDialogAction::Ok) {
///     // delete it
/// }
/// # }
/// ```
#[must_use = "show it with `alert.show(ctx, &mut open)`"]
#[derive(Debug)]
pub struct AlertDialog<'a> {
    dialog: Dialog<'a>,
    ok_text: WidgetText,
    ok_role: ButtonRole,
    cancel_text: WidgetText,
    show_cancel: bool,
    close_on_ok: bool,
}

impl<'a> AlertDialog<'a> {
    /// An alert dialog with an id unique among the window's dialogs.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        let mut dialog = Dialog::new(id_salt).close_button(false);
        dialog.overlay_closable = false;
        dialog.role = Role::AlertDialog;
        dialog.footer_takes_focus = true;
        Self {
            dialog,
            ok_text: "OK".into(),
            ok_role: ButtonRole::Primary,
            cancel_text: "Cancel".into(),
            show_cancel: false,
            close_on_ok: true,
        }
    }

    /// The title.
    pub fn title(mut self, title: impl Into<WidgetText>) -> Self {
        self.dialog = self.dialog.title(title);
        self
    }

    /// The explanation under the title.
    pub fn description(mut self, description: impl Into<WidgetText>) -> Self {
        self.dialog = self.dialog.description(description);
        self
    }

    /// An icon beside the title, 20 points square.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.dialog.icon = Some(icon.into());
        self
    }

    /// Shows Cancel beside OK, for a confirmation.
    pub fn confirm(self) -> Self {
        self.show_cancel(true)
    }

    /// Whether to show Cancel beside OK.
    pub fn show_cancel(mut self, show_cancel: bool) -> Self {
        self.show_cancel = show_cancel;
        self
    }

    /// The OK button's label, "OK" by default. Name the outcome, such as
    /// "Delete".
    pub fn ok_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.ok_text = text.into();
        self
    }

    /// The OK button's role, [`ButtonRole::Primary`] by default.
    pub fn ok_role(mut self, role: ButtonRole) -> Self {
        self.ok_role = role;
        self
    }

    /// Shorthand for an OK that deletes or discards:
    /// [`ButtonRole::Destructive`].
    pub fn destructive(self) -> Self {
        self.ok_role(ButtonRole::Destructive)
    }

    /// The Cancel button's label, "Cancel" by default.
    pub fn cancel_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.cancel_text = text.into();
        self
    }

    /// Whether OK closes the dialog (it does by default). Without, the
    /// dialog reports [`AlertDialogAction::Ok`] and stays open until the
    /// app sets `open` to `false`, for an action that must finish first.
    pub fn close_on_ok(mut self, close_on_ok: bool) -> Self {
        self.close_on_ok = close_on_ok;
        self
    }

    /// Whether Escape answers Cancel and closes it (it does by default).
    pub fn keyboard(mut self, keyboard: bool) -> Self {
        self.dialog = self.dialog.keyboard(keyboard);
        self
    }

    /// Shows a close button in the corner (hidden by default).
    pub fn close_button(mut self, close_button: bool) -> Self {
        self.dialog = self.dialog.close_button(close_button);
        self
    }

    /// The width, in points, 512 by default.
    pub fn width(mut self, width: f32) -> Self {
        self.dialog = self.dialog.width(width);
        self
    }

    /// How far below the window's top it sits, in points.
    pub fn margin_top(mut self, margin_top: f32) -> Self {
        self.dialog = self.dialog.margin_top(margin_top);
        self
    }

    /// Centres it vertically.
    pub fn centered(mut self) -> Self {
        self.dialog = self.dialog.centered();
        self
    }

    /// How it appears and leaves.
    pub fn entrance(mut self, entrance: DialogEntrance) -> Self {
        self.dialog = self.dialog.entrance(entrance);
        self
    }

    /// Shows the alert while `open`. It animates out on its own once the
    /// app stops showing it, as a [`Dialog`] does.
    pub fn show(self, ctx: &Context, open: &mut bool) -> AlertDialogResponse {
        self.show_with_body(ctx, open, |_| {})
    }

    /// Shows the alert with `add_body` drawn between the description and
    /// the buttons.
    pub fn show_with_body(
        self,
        ctx: &Context,
        open: &mut bool,
        add_body: impl FnOnce(&mut Ui),
    ) -> AlertDialogResponse {
        let Self {
            dialog,
            ok_text,
            ok_role,
            cancel_text,
            show_cancel,
            close_on_ok,
        } = self;
        let action = std::cell::Cell::new(None);
        let action_ref = &action;
        let dialog = dialog.with_footer(Box::new(move |ui: &mut Ui, pass: FooterPass| {
            let ok = ui.add(Button::new(ok_text).role(ok_role));
            let cancel =
                show_cancel.then(|| ui.add(Button::new(cancel_text).role(ButtonRole::Cancel)));
            if pass.focus_in {
                cancel.as_ref().unwrap_or(&ok).request_focus();
            }
            let focused = ui.ctx().memory(|memory| memory.focused());
            let enter = pass.active
                && (focused.is_none() || focused == Some(ok.id))
                && ui.input_mut(|input| consume_plain_key(input, egui::Key::Enter));
            if ok.clicked() || enter {
                action_ref.set(Some(AlertDialogAction::Ok));
                if close_on_ok {
                    ui.close();
                }
            }
            if cancel.is_some_and(|cancel| cancel.clicked()) {
                action_ref.set(Some(AlertDialogAction::Cancel));
                ui.close();
            }
        }));
        let response = dialog.show(ctx, open, add_body);
        let action = action
            .get()
            .or(response.closed.then_some(AlertDialogAction::Cancel));
        AlertDialogResponse {
            action,
            response: response.response,
        }
    }
}

// The modal mechanics, shared with the sheet.

/// How a modal overlay behaves.
pub(crate) struct ModalOptions {
    /// Escape closes it.
    pub(crate) keyboard: bool,
    /// A click on the scrim closes it.
    pub(crate) backdrop_closes: bool,
    /// The window behind is dimmed.
    pub(crate) scrim: bool,
    /// Seconds to appear and to leave.
    pub(crate) enter_time: f32,
    pub(crate) exit_time: f32,
    /// The curve the visibility follows.
    pub(crate) easing: fn(f32) -> f32,
}

/// What an overlay's content is told about this pass.
pub(crate) struct ModalPass {
    /// How far in it is, eased, from 0 to 1.
    pub(crate) eased: f32,
    /// It is open and the top modal overlay, so it takes keys.
    pub(crate) active: bool,
    /// Focus moves into it this pass: it was opened from the keyboard.
    pub(crate) focus_in: bool,
    /// The window's content area.
    pub(crate) screen: Rect,
    /// How the surface travels, for the fade it leaves on its own: the
    /// content sets it, or it only fades.
    pub(crate) slide: Cell<Option<Slide>>,
}

/// What [`show_modal`] returns.
pub(crate) struct ModalOutput<R> {
    pub(crate) inner: R,
    /// It closed itself this pass.
    pub(crate) closed: bool,
}

/// Who had focus when an overlay opened, and when it was last drawn.
#[derive(Clone, Copy, Debug, Default)]
struct Opener {
    open: bool,
    opener: Option<Id>,
    move_in: bool,
    /// The last pass it was shown or faded in.
    drawn: Option<u64>,
}

/// Whether an overlay last drawn in pass `drawn` was drawn the pass before
/// `pass` (or in it), so its animation carries on instead of starting over.
pub(crate) fn drawn_just_before(drawn: Option<u64>, pass: u64) -> bool {
    drawn.is_some_and(|drawn| drawn + 1 >= pass)
}

/// What an overlay does with focus as it opens or closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FocusStep {
    /// Nothing changes.
    Stay,
    /// It just opened: remember the opener, and move focus in when the
    /// opener had focus (opened from the keyboard).
    Opened { move_in: bool },
    /// It just closed: give focus back to the opener.
    Closed,
}

/// What to do with focus, from whether the overlay was open last pass,
/// is open now, and whether a widget had focus as it opened.
pub(crate) fn focus_step(was_open: bool, open: bool, opener_focused: bool) -> FocusStep {
    match (was_open, open) {
        (false, true) => FocusStep::Opened {
            move_in: opener_focused,
        },
        (true, false) => FocusStep::Closed,
        _ => FocusStep::Stay,
    }
}

/// Shows a modal overlay while `open`, and while it animates out: an area
/// over the whole window that blocks the layers beneath, dims them, closes
/// on Escape or a click on the scrim, and moves focus in and back out.
pub(crate) fn show_modal<R>(
    ctx: &Context,
    id: Id,
    open: &mut bool,
    options: &ModalOptions,
    add: impl FnOnce(&mut Ui, &ModalPass) -> R,
) -> Option<ModalOutput<R>> {
    let motion = ctx.global_style().animation_time > 0.0;
    let time = match (motion, *open) {
        (false, _) => 0.0,
        (true, true) => options.enter_time,
        (true, false) => options.exit_time,
    };
    let visibility = id.with("visibility");
    let memory_id = id.with("opener");
    let mut memory: Opener = ctx
        .data(|data| data.get_temp(memory_id))
        .unwrap_or_default();
    let pass_nr = ctx.cumulative_pass_nr();
    if *open && time > 0.0 && !drawn_just_before(memory.drawn, pass_nr) {
        // Shown again after a pass or more away, as by an app that draws
        // it only while it holds what it shows: egui would hold the
        // visibility where it was left (or start it open), so start the
        // entrance over, and ask for the frame that moves it on.
        ctx.animate_bool_with_time(visibility, false, 0.0);
        ctx.request_repaint();
    }
    memory.drawn = Some(pass_nr);
    let eased = ctx.animate_bool_with_time_and_easing(visibility, *open, time, options.easing);
    let focused = ctx.memory(|memory| memory.focused());
    // The one place focus goes back to the opener, however the overlay
    // closed.
    match focus_step(memory.open, *open, focused.is_some()) {
        FocusStep::Opened { move_in } => {
            memory = Opener {
                open: true,
                opener: focused,
                move_in,
                drawn: memory.drawn,
            };
        }
        FocusStep::Closed => {
            give_back_focus(ctx, memory.opener);
            memory = Opener {
                drawn: memory.drawn,
                ..Opener::default()
            };
        }
        FocusStep::Stay => {}
    }
    if !*open {
        // Shown closed, it animates out here rather than on its own.
        ModalExits::forget(ctx, id);
    }
    if !*open && eased <= 0.0 {
        ctx.data_mut(|data| data.insert_temp(memory_id, memory));
        return None;
    }

    let closing = !*open;
    let layer = LayerId::new(Order::Foreground, id);
    let top = ctx.memory(|memory| memory.top_modal_layer());
    let is_top = top == Some(layer);
    if !closing {
        ctx.memory_mut(|memory| memory.set_modal_layer(layer));
    }
    let focus_in = !closing && is_top && memory.move_in;
    if focus_in {
        memory.move_in = false;
    }
    ctx.data_mut(|data| data.insert_temp(memory_id, memory));

    let screen = ctx.content_rect();
    // The newest open overlay dims the window; one closing with none open
    // above it keeps the dim as it fades.
    let draw_scrim = options.scrim && (top.is_none() || is_top);
    let theme = tokens(ctx);
    let pass = ModalPass {
        eased,
        active: !closing && is_top,
        focus_in,
        screen,
        slide: Cell::new(None),
    };
    let shown = Area::new(id)
        .kind(UiKind::Modal)
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .interactable(!closing)
        .show(ctx, |ui| {
            ui.expand_to_include_rect(screen);
            let backdrop = ui.interact(screen, id.with("backdrop"), Sense::click_and_drag());
            if draw_scrim {
                ui.painter()
                    .rect_filled(screen, 0.0, scrim_color(&theme, eased));
            }
            let start = ui.ctx().graphics(|graphics| {
                graphics
                    .get(ui.layer_id())
                    .map_or(0, |list| list.next_idx().0)
            });
            let inner = add(ui, &pass);
            (inner, backdrop.clicked(), start)
        });
    let (inner, backdrop_clicked, start) = shown.inner;
    if !closing {
        // Keep this frame, so the overlay can fade it out on its own if
        // the app stops showing it. Its shapes are kept only when there is
        // an exit to animate; focus goes back to the opener either way.
        let exit_time = if motion { options.exit_time } else { 0.0 };
        let shapes = if exit_time > 0.0 {
            ctx.graphics(|graphics| {
                graphics
                    .get(shown.response.layer_id)
                    .map(|list| list.all_entries().skip(start).cloned().collect())
                    .unwrap_or_default()
            })
        } else {
            Vec::new()
        };
        ModalExits::keep(
            ctx,
            id,
            Exit {
                viewport: ctx.viewport_id(),
                pass: pass_nr,
                fading: false,
                shapes,
                scrim: draw_scrim.then_some(theme.overlay),
                screen,
                eased,
                slide: pass.slide.get(),
                exit_time,
                easing: options.easing,
            },
        );
    }
    let mut closed = false;
    if !closing {
        if shown.response.should_close() {
            closed = true;
        }
        if options.backdrop_closes && backdrop_clicked {
            closed = true;
        }
        if options.keyboard
            && is_top
            && !closed
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|input| consume_plain_key(input, egui::Key::Escape))
        {
            closed = true;
        }
    }
    if closed {
        *open = false;
        // Focus goes back next pass, as for a close from outside: this
        // pass already made the overlay egui's modal layer, which would
        // take focus away from the opener beneath it again next pass.
        ctx.request_repaint();
    }
    Some(ModalOutput { inner, closed })
}

/// The frame a modal overlay last drew, kept so it can fade out on its
/// own once the app stops showing it.
#[derive(Clone)]
struct Exit {
    viewport: ViewportId,
    /// The pass it was drawn in.
    pass: u64,
    /// It is fading out on its own.
    fading: bool,
    /// What its content painted, without the scrim; empty when it leaves
    /// at once.
    shapes: Vec<ClippedShape>,
    /// The scrim's full colour, when it dimmed the window.
    scrim: Option<Color32>,
    screen: Rect,
    /// How far in it was.
    eased: f32,
    slide: Option<Slide>,
    exit_time: f32,
    easing: fn(f32) -> f32,
}

/// Fades out, at the end of each pass, the modal overlays the app stopped
/// showing, from the frame each last drew. It holds nothing, and does
/// nothing, while no overlay is open or leaving.
#[derive(Default)]
struct ModalExits {
    exits: IdMap<Exit>,
}

impl ModalExits {
    /// Keeps `exit`, the frame overlay `id` drew this pass.
    fn keep(ctx: &Context, id: Id, exit: Exit) {
        if ctx.plugin_opt::<Self>().is_none() {
            ctx.add_plugin(Self::default());
        }
        ctx.with_plugin(|exits: &mut Self| exits.exits.insert(id, exit));
    }

    /// Lets go of overlay `id`'s frame: the app shows it closed.
    fn forget(ctx: &Context, id: Id) {
        ctx.with_plugin(|exits: &mut Self| exits.exits.remove(&id));
    }
}

impl egui::Plugin for ModalExits {
    fn debug_name(&self) -> &'static str {
        "fastframe-ui modal exits"
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        if self.exits.is_empty() {
            return;
        }
        let ctx = ui.ctx().clone();
        let viewport = ctx.viewport_id();
        let pass = ctx.cumulative_pass_nr();
        self.exits.retain(|&id, exit| {
            exit.viewport != viewport || exit.pass == pass || fade_out(&ctx, id, exit, pass)
        });
    }
}

/// Fades overlay `id`'s last frame one pass further out; whether there is
/// more to fade.
fn fade_out(ctx: &Context, id: Id, exit: &mut Exit, pass: u64) -> bool {
    let memory_id = id.with("opener");
    let mut memory: Opener = ctx
        .data(|data| data.get_temp(memory_id))
        .unwrap_or_default();
    if !exit.fading {
        // The app stopped showing it: it closed, so focus goes back.
        exit.fading = true;
        give_back_focus(ctx, memory.opener);
        memory = Opener::default();
    }
    memory.drawn = Some(pass);
    ctx.data_mut(|data| data.insert_temp(memory_id, memory));
    let time = if ctx.global_style().animation_time > 0.0 {
        exit.exit_time
    } else {
        0.0
    };
    let eased =
        ctx.animate_bool_with_time_and_easing(id.with("visibility"), false, time, exit.easing);
    if eased <= 0.0 || exit.shapes.is_empty() || exit.eased <= 0.0 {
        return false;
    }
    let offset = exit.slide.map_or(Vec2::ZERO, |slide| {
        vec2(0.0, slide.top(eased) - slide.top(exit.eased))
    });
    // Painted straight onto the overlay's own layer, which keeps its place
    // among the layers: this runs inside egui's plugin lock, and showing an
    // `Area` here would create a widget, whose debug-build hover hook takes
    // that lock again and hangs the app while the pointer is over it.
    let mut painter = ctx
        .layer_painter(LayerId::new(Order::Foreground, id))
        .with_clip_rect(exit.screen);
    if let Some(scrim) = exit.scrim {
        painter.rect_filled(exit.screen, 0.0, with_opacity(scrim, eased));
    }
    // The shapes were drawn `exit.eased` of the way in.
    painter.set_opacity(eased / exit.eased);
    for clipped in &exit.shapes {
        let mut shape = clipped.shape.clone();
        shape.translate(offset);
        painter
            .with_clip_rect(clipped.clip_rect.translate(offset))
            .add(shape);
    }
    true
}

/// The scrim's colour while the overlay is `eased` of the way in.
pub(crate) fn scrim_color(theme: &Tokens, eased: f32) -> Color32 {
    with_opacity(theme.overlay, eased.clamp(0.0, 1.0))
}

/// Moves focus to the first control drawn after this call.
pub(crate) fn move_focus_in(ctx: &Context) {
    ctx.memory_mut(|memory| {
        if let Some(focused) = memory.focused() {
            memory.surrender_focus(focused);
        }
        memory.move_focus(egui::FocusDirection::Next);
    });
}

/// Gives focus back to the control that opened an overlay, while it is
/// still drawn.
fn give_back_focus(ctx: &Context, opener: Option<Id>) {
    let Some(opener) = opener else {
        return;
    };
    let drawn = ctx.viewport(|viewport| {
        viewport.this_pass.widgets.contains(opener) || viewport.prev_pass.widgets.contains(opener)
    });
    if drawn {
        ctx.memory_mut(|memory| memory.request_focus(opener));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;

    fn screen() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))
    }

    #[test]
    fn a_dialog_sits_a_tenth_down_and_centred_across() {
        let rect = place(screen(), 448.0, None, false, 0, 200.0);
        assert_eq!(rect.min, pos2(276.0, 80.0));
        assert_eq!(rect.width(), 448.0);
        assert_eq!(rect.height(), 800.0 - 32.0);
    }

    #[test]
    fn a_dialog_narrows_to_fit_a_small_window() {
        let small = Rect::from_min_size(Pos2::ZERO, vec2(300.0, 400.0));
        let rect = place(small, 448.0, None, false, 0, 100.0);
        assert_eq!(rect.width(), 300.0 - 32.0);
        assert_eq!(rect.min.x, 16.0);
    }

    #[test]
    fn a_centred_dialog_sits_in_the_middle() {
        let rect = place(screen(), 448.0, None, true, 0, 200.0);
        assert_eq!(rect.min.y, 300.0);
    }

    #[test]
    fn a_dialog_over_another_sits_lower() {
        let first = place(screen(), 448.0, None, false, 0, 200.0);
        let second = place(screen(), 448.0, None, false, 1, 200.0);
        assert_eq!(second.min.y - first.min.y, STACK_OFFSET);
        assert_eq!(first.height() - second.height(), STACK_OFFSET);
    }

    #[test]
    fn a_dialog_keeps_its_margin_from_the_edges() {
        let rect = place(screen(), 448.0, Some(0.0), false, 0, 200.0);
        assert_eq!(rect.min.y, MARGIN);
        let tall = place(screen(), 448.0, Some(700.0), false, 0, 300.0);
        assert_eq!(tall.min.y, 800.0 - MARGIN - 300.0);
    }

    #[test]
    fn slide_down_starts_at_the_top_margin_and_lands_in_place() {
        assert_eq!(
            surface_top(DialogEntrance::SlideDown, 80.0, 0.0, 16.0),
            16.0
        );
        assert_eq!(
            surface_top(DialogEntrance::SlideDown, 80.0, 1.0, 16.0),
            80.0
        );
        let halfway = surface_top(DialogEntrance::SlideDown, 80.0, 0.5, 16.0);
        assert_eq!(halfway, 40.0);
    }

    #[test]
    fn fade_slide_rises_four_points_but_not_past_the_margin() {
        assert_eq!(
            surface_top(DialogEntrance::FadeSlide, 80.0, 0.0, 16.0),
            76.0
        );
        assert_eq!(
            surface_top(DialogEntrance::FadeSlide, 80.0, 1.0, 16.0),
            80.0
        );
        assert_eq!(
            surface_top(DialogEntrance::FadeSlide, 18.0, 0.0, 16.0),
            16.0
        );
        assert_eq!(surface_top(DialogEntrance::Fade, 80.0, 0.0, 16.0), 80.0);
    }

    #[test]
    fn the_entrances_take_gpui_kits_times() {
        assert_eq!(DialogEntrance::SlideDown.duration(), 0.25);
        assert_eq!(DialogEntrance::Fade.duration(), 0.18);
        assert_eq!(DialogEntrance::None.duration(), 0.0);
        assert!((ease_slide_down(1.0) - 1.0).abs() < 1e-4);
        assert!(ease_enter(0.5) > 0.5, "the enter curve starts fast");
    }

    /// In the default (shadcn) theme the page dims to half under a
    /// dialog, and in the dark a dialog stands out on the raised popover
    /// colour rather than the page's.
    #[test]
    fn a_dialog_is_raised_over_a_dimmed_page() {
        for theme in [Tokens::light(), Tokens::dark()] {
            assert_eq!(frame(&theme, 16.0).fill, theme.popover);
            assert!(theme.overlay.a() >= 0x80, "{:?}", theme.overlay);
        }
        let dark = Tokens::dark();
        assert_ne!(dark.popover, dark.background);
    }

    #[test]
    fn the_scrim_fades_with_the_dialog() {
        let theme = Tokens::light();
        assert_eq!(scrim_color(&theme, 1.0), theme.overlay);
        assert_eq!(scrim_color(&theme, 0.0).a(), 0);
    }

    #[test]
    fn focus_moves_in_only_when_opened_from_the_keyboard() {
        assert_eq!(
            focus_step(false, true, true),
            FocusStep::Opened { move_in: true }
        );
        assert_eq!(
            focus_step(false, true, false),
            FocusStep::Opened { move_in: false }
        );
        assert_eq!(focus_step(true, false, false), FocusStep::Closed);
        assert_eq!(focus_step(true, true, true), FocusStep::Stay);
        assert_eq!(focus_step(false, false, true), FocusStep::Stay);
    }

    fn run(ctx: &egui::Context, input: egui::RawInput, add: impl FnMut(&mut Ui)) {
        let mut add = add;
        let mut output = ctx.run_ui(input, |ui| add(ui));
        output.textures_delta.clear();
    }

    fn key(key: egui::Key) -> egui::RawInput {
        key_with(key, egui::Modifiers::NONE)
    }

    fn key_with(key: egui::Key, modifiers: egui::Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        }
    }

    /// Closing gives focus back to the opener once: a control focused
    /// after that keeps it while the dialog animates out.
    #[test]
    fn closing_gives_focus_back_once() {
        /// One frame: two buttons, the first of which opens the dialog,
        /// focusing `focus` among them first. Returns their ids.
        fn frame(
            ctx: &egui::Context,
            input: egui::RawInput,
            open: &mut bool,
            focus: Option<usize>,
        ) -> [Id; 2] {
            let mut ids = [Id::NULL; 2];
            run(ctx, input, |ui| {
                let buttons = [ui.button("Open"), ui.button("Other")];
                if let Some(index) = focus {
                    buttons[index].request_focus();
                }
                ids = [buttons[0].id, buttons[1].id];
                Dialog::new("d").title("Hi").show(ui.ctx(), open, |ui| {
                    let _ = ui.button("Inside");
                });
            });
            ids
        }
        let ctx = egui::Context::default();
        let focused = || ctx.memory(|memory| memory.focused());
        let mut open = false;
        let [opener, other] = frame(&ctx, egui::RawInput::default(), &mut open, Some(0));
        frame(&ctx, egui::RawInput::default(), &mut open, None);
        assert_eq!(focused(), Some(opener));
        // Opened from the keyboard: focus moves in.
        open = true;
        for _ in 0..3 {
            frame(&ctx, egui::RawInput::default(), &mut open, None);
        }
        assert!(focused().is_some_and(|id| id != opener));
        frame(&ctx, key(egui::Key::Escape), &mut open, None);
        assert!(!open);
        // The dialog was egui's modal layer that pass, so the opener gets
        // focus back the pass after, and keeps it.
        for _ in 0..3 {
            frame(&ctx, egui::RawInput::default(), &mut open, None);
            assert_eq!(focused(), Some(opener));
        }
        // Focus moved on while the dialog fades out stays where it went.
        frame(&ctx, egui::RawInput::default(), &mut open, Some(1));
        for _ in 0..3 {
            frame(&ctx, egui::RawInput::default(), &mut open, None);
            assert_eq!(focused(), Some(other));
        }
    }

    #[test]
    fn shift_escape_and_shift_enter_leave_a_dialog_open() {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let mut open = true;
        let mut action = None;
        for input in [
            egui::RawInput::default(),
            egui::RawInput::default(),
            key_with(egui::Key::Escape, egui::Modifiers::SHIFT),
            key_with(egui::Key::Enter, egui::Modifiers::SHIFT),
            key_with(egui::Key::Escape, egui::Modifiers::ALT),
        ] {
            run(&ctx, input, |ui| {
                let answer = AlertDialog::new("a").confirm().show(ui.ctx(), &mut open);
                action = action.or(answer.action);
            });
        }
        assert!(open);
        assert_eq!(action, None);
    }

    #[test]
    fn escape_closes_a_dialog_and_reports_it() {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let mut open = true;
        let mut closed = false;
        for _ in 0..3 {
            run(&ctx, egui::RawInput::default(), |ui| {
                Dialog::new("d")
                    .title("Hi")
                    .show(ui.ctx(), &mut open, |_| {});
            });
        }
        assert!(open);
        run(&ctx, key(egui::Key::Escape), |ui| {
            closed = Dialog::new("d")
                .title("Hi")
                .show(ui.ctx(), &mut open, |_| {})
                .closed;
        });
        assert!(!open);
        assert!(closed);
    }

    #[test]
    fn escape_is_ignored_when_keyboard_closing_is_off() {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let mut open = true;
        for input in [
            egui::RawInput::default(),
            egui::RawInput::default(),
            key(egui::Key::Escape),
        ] {
            run(&ctx, input, |ui| {
                Dialog::new("d")
                    .keyboard(false)
                    .show(ui.ctx(), &mut open, |_| {});
            });
        }
        assert!(open);
    }

    #[test]
    fn an_alert_answers_ok_on_enter_and_cancel_on_escape() {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let mut open = true;
        let mut action = None;
        for input in [
            egui::RawInput::default(),
            egui::RawInput::default(),
            key(egui::Key::Enter),
        ] {
            run(&ctx, input, |ui| {
                let answer = AlertDialog::new("a").confirm().show(ui.ctx(), &mut open);
                action = action.or(answer.action);
            });
        }
        assert_eq!(action, Some(AlertDialogAction::Ok));
        assert!(!open);

        let mut open = true;
        let mut action = None;
        for input in [
            egui::RawInput::default(),
            egui::RawInput::default(),
            key(egui::Key::Escape),
        ] {
            run(&ctx, input, |ui| {
                let answer = AlertDialog::new("b").confirm().show(ui.ctx(), &mut open);
                action = action.or(answer.action);
            });
        }
        assert_eq!(action, Some(AlertDialogAction::Cancel));
        assert!(!open);
    }

    #[test]
    fn a_closed_dialog_draws_nothing() {
        let mut shown = None;
        crate::test_ui(|ui| {
            let mut open = false;
            shown = Some(
                Dialog::new("d")
                    .show(ui.ctx(), &mut open, |_| 1)
                    .inner
                    .is_some(),
            );
        });
        assert_eq!(shown, Some(false));
    }

    /// A frame `n` sixtieths of a second in, as a window draws them.
    fn frame_at(n: u32) -> egui::RawInput {
        egui::RawInput {
            time: Some(f64::from(n) / 60.0),
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        }
    }

    /// What one frame painted and whether it asked for another.
    struct Drawn {
        shapes: usize,
        repaint: bool,
        top: Option<f32>,
    }

    /// Runs frame `n`, showing the dialog only when `shown`, as an app
    /// that draws it only while it holds what it shows.
    fn held(ctx: &egui::Context, n: u32, shown: bool, opener: &mut Id) -> Drawn {
        let mut top = None;
        let mut output = ctx.run_ui(frame_at(n), |ui| {
            *opener = ui.button("Open").id;
            if shown {
                let mut open = true;
                let response = Dialog::new("held")
                    .title("Held")
                    .show(ui.ctx(), &mut open, |ui| ui.label("Body"));
                top = response.response.map(|response| response.rect.top());
            }
        });
        output.textures_delta.clear();
        let repaint = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport.repaint_delay.is_zero());
        Drawn {
            shapes: output.shapes.len(),
            repaint,
            top,
        }
    }

    /// An app that stops showing a dialog still sees it leave: it keeps
    /// painting for the exit's duration, then stops asking for frames.
    #[test]
    fn a_dialog_the_app_stops_showing_fades_out_on_its_own() {
        let ctx = egui::Context::default();
        let mut opener = Id::NULL;
        let alone = held(&ctx, 0, false, &mut opener).shapes;
        for n in 1..40 {
            held(&ctx, n, true, &mut opener);
        }
        let open = held(&ctx, 40, true, &mut opener);
        assert!(open.shapes > alone, "the dialog paints");
        assert!(!open.repaint, "an open dialog at rest asks for no frames");

        // The exit takes 250 ms, about 15 frames.
        for n in 41..55 {
            let drawn = held(&ctx, n, false, &mut opener);
            assert!(drawn.shapes > alone, "frame {n} still paints the dialog");
            assert!(drawn.repaint, "frame {n} asks for the next");
        }
        // The faded dialog is gone; egui settles the frame after.
        for n in 55..57 {
            assert_eq!(held(&ctx, n, false, &mut opener).shapes, alone);
        }
        for n in 57..62 {
            let drawn = held(&ctx, n, false, &mut opener);
            assert_eq!(drawn.shapes, alone, "frame {n} paints no dialog");
            assert!(!drawn.repaint, "frame {n} asks for no more frames");
        }
    }

    /// A dialog fading out under the pointer leaves without a hang: the
    /// fade runs inside egui's plugin lock, and debug builds tell plugins
    /// about every widget under the pointer, which takes that lock again.
    #[test]
    fn a_dialog_fades_out_under_the_pointer() {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let ctx = egui::Context::default();
            for n in 0..30 {
                let mut input = frame_at(n);
                if n == 0 {
                    // The middle of the window, over the dialog.
                    input
                        .events
                        .push(egui::Event::PointerMoved(pos2(400.0, 300.0)));
                }
                let mut output = ctx.run_ui(input, |ui| {
                    let _ = ui.button("Open");
                    // Shown for a third of a second, then let go.
                    if n < 20 {
                        let mut open = true;
                        Dialog::new("pointed")
                            .title("Pointed")
                            .show(ui.ctx(), &mut open, |ui| ui.label("Body"));
                    }
                });
                output.textures_delta.clear();
            }
            done.send(()).ok();
        });
        // A hang waits ten seconds for egui's debug lock to give up, and
        // a panic drops the sender: this fails within five.
        assert!(
            finished
                .recv_timeout(std::time::Duration::from_secs(5))
                .is_ok(),
            "the dialog hung or panicked fading out under the pointer"
        );
    }

    /// Shown again after the app let it go, it comes in as it did the
    /// first time, sliding down from the top.
    #[test]
    fn a_dialog_shown_again_animates_in() {
        let ctx = egui::Context::default();
        let mut opener = Id::NULL;
        held(&ctx, 0, false, &mut opener);
        let first = held(&ctx, 1, true, &mut opener);
        assert!(first.repaint, "the entrance asks for the next frame");
        for n in 2..40 {
            held(&ctx, n, true, &mut opener);
        }
        let rest = held(&ctx, 40, true, &mut opener).top.unwrap();
        assert!(first.top.unwrap() < rest, "it starts above where it rests");
        for n in 41..80 {
            held(&ctx, n, false, &mut opener);
        }
        let again = held(&ctx, 80, true, &mut opener);
        assert!(again.repaint);
        assert!(again.top.unwrap() < rest, "it slides in again");
    }

    /// With reduced motion the dialog leaves at once and asks for nothing.
    #[test]
    fn reduced_motion_lets_a_dialog_go_at_once() {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let mut opener = Id::NULL;
        let alone = held(&ctx, 0, false, &mut opener).shapes;
        for n in 1..5 {
            held(&ctx, n, true, &mut opener);
        }
        let gone = held(&ctx, 5, false, &mut opener);
        assert_eq!(gone.shapes, alone);
        assert!(!gone.repaint);
    }

    /// Focus goes back to the opener when the app stops showing a dialog
    /// opened from the keyboard.
    #[test]
    fn a_dialog_the_app_stops_showing_gives_focus_back() {
        let ctx = egui::Context::default();
        let mut opener = Id::NULL;
        held(&ctx, 0, false, &mut opener);
        ctx.memory_mut(|memory| memory.request_focus(opener));
        held(&ctx, 1, false, &mut opener);
        for n in 2..6 {
            held(&ctx, n, true, &mut opener);
        }
        let focused = || ctx.memory(|memory| memory.focused());
        assert_ne!(focused(), Some(opener), "focus moved into the dialog");
        for n in 6..9 {
            held(&ctx, n, false, &mut opener);
        }
        assert_eq!(focused(), Some(opener));
    }

    #[test]
    fn a_pass_drawn_just_before_carries_on() {
        assert!(drawn_just_before(Some(4), 5));
        assert!(drawn_just_before(Some(5), 5));
        assert!(!drawn_just_before(Some(3), 5));
        assert!(!drawn_just_before(None, 5));
    }

    #[test]
    fn an_open_dialog_is_as_wide_as_asked() {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let mut open = true;
        let mut width = 0.0;
        for _ in 0..2 {
            run(&ctx, egui::RawInput::default(), |ui| {
                let response =
                    Dialog::new("d")
                        .title("Title")
                        .width(400.0)
                        .show(ui.ctx(), &mut open, |ui| ui.label("Body"));
                width = response.response.map_or(0.0, |r| r.rect.width());
            });
        }
        assert_eq!(width, 400.0);
    }
}
