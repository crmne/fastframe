//! Alerts: a status message with an icon, an optional title and an
//! optional close button, drawn by an [`AlertStyle`].
//!
//! An [`Alert`] says what it is: its message and title, its [`Tint`] (what
//! kind of news it is) and its [`Size`]. A style decides how it looks: the
//! card gpui-kit draws by default, a full-width [`alert_styles::Banner`],
//! TonePush's [`alert_styles::Callout`], or one of your own, set for one
//! alert with [`Alert::style`] or for a part of the window with
//! [`UiExt::alert_style`](crate::UiExt::alert_style).

use egui::layers::ShapeIdx;
use egui::{
    Color32, FontId, Frame, Image, Layout, Margin, Painter, Rect, Response, Role, Sense, Shape, Ui,
    Vec2, WidgetInfo, WidgetText, vec2,
};

use crate::button::{GlyphFn, Tint};
use crate::color::with_opacity;
use crate::{Size, Tokens, environment, paint, tokens};

/// Draws an [`Alert`], like the styles SwiftUI's views take.
///
/// The alert lays out its title, message and actions, handles its close
/// button and tells screen readers what it says. Its style says where
/// things go and how the text reads, in [`AlertStyle::layout`], then paints
/// the box, the icon and the close button around them.
///
/// ```
/// use egui::{Color32, Stroke};
/// use fastframe_ui::{AlertConfiguration, AlertLayout, AlertStyle, Size, Tint};
///
/// /// A quiet strip with a coloured rule down its start.
/// struct Rule;
///
/// impl AlertStyle for Rule {
///     fn layout(&self, ui: &egui::Ui, tint: Option<Tint>, size: Size) -> AlertLayout {
///         let theme = fastframe_ui::tokens(ui.ctx());
///         AlertLayout {
///             padding: egui::vec2(14.0, 8.0),
///             ..AlertLayout::standard(ui, tint, size)
///         }
///         .colors(theme.foreground, theme.muted_foreground)
///     }
///
///     fn paint(&self, ui: &egui::Ui, alert: &AlertConfiguration<'_>) {
///         let theme = fastframe_ui::tokens(ui.ctx());
///         let color = alert.tint.map_or(theme.border, |tint| tint.fill(&theme).background);
///         let rule = egui::Rect::from_min_size(alert.rect.min, egui::vec2(3.0, alert.rect.height()));
///         alert.paint_behind(egui::Shape::rect_filled(rule, 0.0, color));
///         alert.paint_icon(ui, color);
///         alert.paint_close(&theme, theme.muted, theme.foreground);
///     }
/// }
/// ```
pub trait AlertStyle: Send + Sync + std::any::Any {
    /// Where an alert's parts go and how its text reads, for an alert with
    /// `tint` at `size`.
    fn layout(&self, ui: &Ui, tint: Option<Tint>, size: Size) -> AlertLayout;

    /// Paints the alert: its box (with [`AlertConfiguration::paint_behind`],
    /// so it sits under the text), its icon and its close button.
    fn paint(&self, ui: &Ui, alert: &AlertConfiguration<'_>);
}

/// Where an alert's parts go and how its text reads, from
/// [`AlertStyle::layout`].
#[derive(Clone, Debug, PartialEq)]
pub struct AlertLayout {
    /// The space between the alert's edge and its content, its border
    /// included.
    pub padding: Vec2,
    /// The space between the icon, the text and the close button.
    pub gap: f32,
    /// The icon's side.
    pub icon_size: f32,
    /// The space between the title, the message and the actions.
    pub line_gap: f32,
    /// The title's font. The icon and the close button sit on the
    /// capitals of the first line, the title's when it shows.
    pub title_font: FontId,
    /// The message's font.
    pub message_font: FontId,
    /// The title's colour.
    pub title_color: Color32,
    /// The message's colour.
    pub message_color: Color32,
    /// Whether the title shows.
    pub shows_title: bool,
    /// Centres the icon and the close button on the text, as a banner
    /// does, instead of on its first line.
    pub centred: bool,
}

impl AlertLayout {
    /// gpui-kit's card: 14-point text, a semibold title and the padding,
    /// gap and colours of `size` and `tint`.
    #[must_use]
    pub fn standard(ui: &Ui, tint: Option<Tint>, size: Size) -> Self {
        let theme = tokens(ui.ctx());
        let look = look(&theme, tint);
        let metrics = metrics(&theme, size);
        Self {
            // The padding inside the border, and the border.
            padding: metrics.padding + Vec2::splat(1.0),
            gap: metrics.gap,
            icon_size: 16.0,
            line_gap: 4.0,
            title_font: theme.shape.text_styles.headline.font_id(ui.ctx()),
            message_font: theme.shape.text_styles.body.font_id(ui.ctx()),
            title_color: look.foreground,
            message_color: look.foreground,
            shows_title: true,
            centred: false,
        }
    }

    /// The same layout with these text colours.
    #[must_use]
    pub fn colors(self, title: Color32, message: Color32) -> Self {
        Self {
            title_color: title,
            message_color: message,
            ..self
        }
    }
}

/// An alert's close button, for its style to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlertClose {
    /// Where it is.
    pub rect: Rect,
    /// The pointer is over it.
    pub hovered: bool,
    /// It is being pressed.
    pub pressed: bool,
    /// It has focus, from the keyboard, a click that asked for it or the
    /// app.
    pub focused: bool,
    /// It has focus and the person is using the keyboard, so it shows a
    /// focus ring ([`keyboard_focused`](crate::keyboard_focused)). A click
    /// never shows one.
    pub keyboard_focused: bool,
    /// It can be pressed.
    pub enabled: bool,
}

/// Everything an [`AlertStyle`] needs to draw one alert.
pub struct AlertConfiguration<'a> {
    /// The whole alert, its border included.
    pub rect: Rect,
    /// What kind of news it is: none for a neutral alert.
    pub tint: Option<Tint>,
    /// Its size.
    pub size: Size,
    /// Where its icon goes.
    pub icon_rect: Rect,
    /// Its close button, when it has one.
    pub close: Option<AlertClose>,
    painter: &'a Painter,
    behind: ShapeIdx,
    icon: Option<Image<'a>>,
}

impl<'a> std::fmt::Debug for AlertConfiguration<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AlertConfiguration").finish_non_exhaustive()
    }
}

impl AlertConfiguration<'_> {
    /// A painter for anything drawn over the text.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// Paints `shape` under the alert's text and actions. Calling it again
    /// replaces what it painted; pass a [`Shape::Vec`] for several shapes.
    pub fn paint_behind(&self, shape: impl Into<Shape>) {
        self.painter.set(self.behind, shape);
    }

    /// Paints the alert's icon in `color`: the one it was given, or its
    /// tint's (an "i", a tick, a warning triangle or a cross).
    pub fn paint_icon(&self, ui: &Ui, color: Color32) {
        match &self.icon {
            Some(icon) => {
                icon.clone().tint(color).paint_at(ui, self.icon_rect);
            }
            None => icon_for(self.tint)(self.painter, self.icon_rect, color),
        }
    }

    /// Paints the close button, if there is one: a cross in `color` on a
    /// square of `fill` that shows while hovered or pressed, and the focus
    /// ring.
    pub fn paint_close(&self, theme: &Tokens, fill: Color32, color: Color32) {
        let Some(close) = self.close else {
            return;
        };
        let background = if !close.enabled {
            Color32::TRANSPARENT
        } else if close.pressed {
            with_opacity(fill, 0.9)
        } else if close.hovered {
            with_opacity(fill, 0.8)
        } else {
            Color32::TRANSPARENT
        };
        let painter = self.painter;
        painter.rect_filled(close.rect, theme.shape.radius, background);
        if close.keyboard_focused {
            paint::focus_ring(painter, close.rect, theme.shape.radius, theme);
        }
        let color = if close.enabled {
            color
        } else {
            with_opacity(color, 0.5)
        };
        icons::x(painter, close.rect.shrink(2.0), color);
    }
}

/// The styles an alert can draw in.
pub mod alert_styles {
    use egui::{Shape, Stroke, StrokeKind, Ui};

    use super::{AlertConfiguration, AlertLayout, AlertStyle, look, metrics};
    use crate::button::Tint;
    use crate::color::with_opacity;
    use crate::{Size, tokens};

    /// gpui-kit's card, and the default: a faint wash of the tint, a
    /// border in it, and its colour for the text and icon.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Standard;

    /// A full-width strip with square corners and its content centred
    /// vertically, for the top of a window or panel. It shows no title.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Banner;

    /// TonePush's call-out card: a soft wash of the tint (the primary
    /// colour when it has none), round corners, 12-point text in the
    /// theme's ink, for something that waits on the person, such as a
    /// target to send to.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Callout;

    fn paint_card(ui: &Ui, alert: &AlertConfiguration<'_>, radius: f32) {
        let theme = tokens(ui.ctx());
        let look = look(&theme, alert.tint);
        alert.paint_behind(egui::epaint::RectShape::new(
            alert.rect,
            radius,
            look.background,
            Stroke::new(1.0, look.border),
            StrokeKind::Inside,
        ));
        alert.paint_icon(ui, look.foreground);
        alert.paint_close(&theme, look.background, look.foreground);
    }

    impl AlertStyle for Standard {
        fn layout(&self, ui: &Ui, tint: Option<Tint>, size: Size) -> AlertLayout {
            AlertLayout::standard(ui, tint, size)
        }

        fn paint(&self, ui: &Ui, alert: &AlertConfiguration<'_>) {
            let radius = metrics(&tokens(ui.ctx()), alert.size).radius;
            paint_card(ui, alert, radius);
        }
    }

    impl AlertStyle for Banner {
        fn layout(&self, ui: &Ui, tint: Option<Tint>, size: Size) -> AlertLayout {
            AlertLayout {
                shows_title: false,
                centred: true,
                ..AlertLayout::standard(ui, tint, size)
            }
        }

        fn paint(&self, ui: &Ui, alert: &AlertConfiguration<'_>) {
            paint_card(ui, alert, 0.0);
        }
    }

    /// The colour a call-out is washed in.
    fn callout_color(theme: &crate::Tokens, tint: Option<Tint>) -> egui::Color32 {
        tint.filter(|tint| *tint != Tint::Secondary)
            .unwrap_or(Tint::Primary)
            .fill(theme)
            .background
    }

    impl AlertStyle for Callout {
        fn layout(&self, ui: &Ui, _: Option<Tint>, _: Size) -> AlertLayout {
            let theme = tokens(ui.ctx());
            let soft = theme.foreground.lerp_to_gamma(theme.muted_foreground, 0.3);
            AlertLayout {
                padding: egui::vec2(11.0, 10.0),
                gap: 8.0,
                icon_size: 14.0,
                line_gap: 2.0,
                title_font: crate::TextStyle {
                    weight: crate::Weight::SemiBold,
                    ..theme.shape.text_styles.caption
                }
                .font_id(ui.ctx()),
                message_font: theme.shape.text_styles.caption.font_id(ui.ctx()),
                title_color: theme.foreground,
                message_color: soft,
                shows_title: true,
                centred: false,
            }
        }

        fn paint(&self, ui: &Ui, alert: &AlertConfiguration<'_>) {
            let theme = tokens(ui.ctx());
            let color = callout_color(&theme, alert.tint);
            let fill = with_opacity(color, 0.12);
            alert.paint_behind(Shape::Rect(egui::epaint::RectShape::new(
                alert.rect,
                10.0,
                fill,
                Stroke::new(1.0, with_opacity(color, 0.45)),
                StrokeKind::Inside,
            )));
            alert.paint_icon(ui, theme.foreground);
            alert.paint_close(&theme, fill, theme.foreground);
        }
    }
}

crate::environment::style_key!(
    /// The key of the [`AlertStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    AlertStyleKey,
    AlertStyle,
    "fastframe-ui-env-alert-style"
);

/// A message that tells people about a change in status without
/// interrupting them.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Alert, Tint, UiExt, alert_styles};
///
/// ui.add(Alert::info("Maintenance starts Friday at 22:00 UTC.").title("Scheduled maintenance"));
/// let banner = Alert::warning("Your API key expires in 6 days.")
///     .style(&alert_styles::Banner)
///     .closable();
/// if banner.show(ui).closed {
///     // hide it
/// }
/// ui.add(Alert::new("Deploys pause at 18:00.").tint(Tint::Primary));
///
/// // Every alert in here, unless it picks its own style.
/// ui.alert_style(alert_styles::Callout, |ui| {
///     ui.add(Alert::new("Choose a slot for Glass Lead.").title("Waiting for a target"));
/// });
/// # }
/// ```
#[must_use = "add it with `ui.add(alert)` or `alert.show(ui)`"]
pub struct Alert<'a> {
    message: WidgetText,
    title: Option<WidgetText>,
    tint: Option<Tint>,
    style: Option<&'a (dyn AlertStyle + 'static)>,
    icon: Option<Image<'a>>,
    size: Option<Size>,
    closable: bool,
}

impl<'a> std::fmt::Debug for Alert<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Alert").finish_non_exhaustive()
    }
}

/// The actions row an alert shows under its message.
type Actions<'f> = Box<dyn FnOnce(&mut Ui) + 'f>;

/// What [`Alert::show`] returns.
#[derive(Debug)]
pub struct AlertResponse {
    /// The whole alert.
    pub response: Response,
    /// Whether the close button was clicked this frame.
    pub closed: bool,
}

impl<'a> Alert<'a> {
    /// A neutral alert with this message.
    pub fn new(message: impl Into<WidgetText>) -> Self {
        Self {
            message: message.into(),
            title: None,
            tint: None,
            style: None,
            icon: None,
            size: None,
            closable: false,
        }
    }

    /// An info alert, with the info icon.
    pub fn info(message: impl Into<WidgetText>) -> Self {
        Self::new(message).tint(Tint::Info)
    }

    /// A success alert, with a ticked circle.
    pub fn success(message: impl Into<WidgetText>) -> Self {
        Self::new(message).tint(Tint::Success)
    }

    /// A warning alert, with a warning triangle.
    pub fn warning(message: impl Into<WidgetText>) -> Self {
        Self::new(message).tint(Tint::Warning)
    }

    /// An error alert, with a crossed circle: [`Tint::Danger`].
    pub fn error(message: impl Into<WidgetText>) -> Self {
        Self::new(message).tint(Tint::Danger)
    }

    /// What kind of news it is, which sets its colour and its default
    /// icon. Without one the alert is neutral.
    pub fn tint(mut self, tint: Tint) -> Self {
        self.tint = Some(tint);
        self
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn AlertStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// A bold title above the message, where the style shows one.
    pub fn title(mut self, title: impl Into<WidgetText>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// An icon in place of the tint's own.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The size: padding, gap and corner radius, instead of the one set
    /// around it with [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Shows a close button; [`AlertResponse::closed`] says when it was
    /// clicked.
    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    /// Shows the alert.
    pub fn show(self, ui: &mut Ui) -> AlertResponse {
        self.show_inner(ui, None)
    }

    /// Shows the alert with a row of actions, such as buttons, under its
    /// message.
    pub fn show_with_actions(
        self,
        ui: &mut Ui,
        add_actions: impl FnOnce(&mut Ui),
    ) -> AlertResponse {
        self.show_inner(ui, Some(Box::new(add_actions)))
    }

    fn show_inner<'f>(self, ui: &mut Ui, add_actions: Option<Actions<'f>>) -> AlertResponse {
        let resolved =
            environment::style::<AlertStyleKey>(ui.ctx(), self.style, &alert_styles::Standard);
        let style: &dyn AlertStyle = &*resolved;
        let size = self
            .size
            .or_else(|| environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let layout = style.layout(ui, self.tint, size);
        let id = ui.next_auto_id();
        let title = if layout.shows_title { self.title } else { None };
        // The first line's height: the icon and the close button sit on
        // its middle, where its capitals are.
        let first_font = if title.is_some() {
            &layout.title_font
        } else {
            &layout.message_font
        };
        let line_height = ui.fonts_mut(|fonts| fonts.row_height(first_font));
        let icon_side = layout.icon_size;
        let close_side = 20.0;
        let label = match &title {
            Some(title) => format!("{}: {}", title.text(), self.message.text()),
            None => self.message.text().to_owned(),
        };

        let behind = ui.painter().add(Shape::Noop);
        let mut icon_rect = Rect::NOTHING;
        let mut close = None;
        let mut closed = false;
        let frame = Frame::new()
            .inner_margin(Margin::symmetric(
                layout.padding.x.round() as i8,
                layout.padding.y.round() as i8,
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.with_layout(Layout::left_to_right(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing = vec2(layout.gap, 0.0);
                    let (icon_slot, _) =
                        ui.allocate_exact_size(vec2(icon_side, line_height), Sense::hover());
                    let close_room = if self.closable {
                        close_side + layout.gap
                    } else {
                        0.0
                    };
                    let text_width = (ui.available_width() - close_room).max(0.0);
                    let text = ui.allocate_ui_with_layout(
                        vec2(text_width, 0.0),
                        Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(text_width);
                            let space = crate::theme::spacing(ui.ctx());
                            ui.spacing_mut().item_spacing = vec2(space.small, layout.line_gap);
                            let start = crate::paint::shape_count(ui);
                            if let Some(title) = title {
                                ui.scope(|ui| {
                                    ui.style_mut().override_font_id =
                                        Some(layout.title_font.clone());
                                    ui.add(
                                        egui::Label::new(crate::bidi::label_text(
                                            ui,
                                            title.color(layout.title_color),
                                            egui::TextWrapMode::Truncate,
                                        ))
                                        .truncate(),
                                    );
                                });
                            }
                            ui.style_mut().override_font_id = Some(layout.message_font.clone());
                            ui.add(
                                egui::Label::new(crate::bidi::label_text(
                                    ui,
                                    self.message.color(layout.message_color),
                                    egui::TextWrapMode::Wrap,
                                ))
                                .wrap(),
                            );
                            // The text centred on its capitals, as the
                            // icon beside it is centred.
                            let end = crate::paint::shape_count(ui);
                            crate::paint::settle_on_capitals(ui, start..end);
                            if let Some(add_actions) = add_actions {
                                let space = crate::theme::spacing(ui.ctx());
                                ui.add_space(space.xsmall);
                                ui.horizontal_wrapped(|ui| {
                                    let space = crate::theme::spacing(ui.ctx());
                                    ui.spacing_mut().item_spacing = vec2(space.small, space.small);
                                    add_actions(ui);
                                });
                            }
                        },
                    );
                    // The icon and close button sit on the first line of
                    // text, or in the middle of it when centred.
                    let middle = if layout.centred {
                        text.response.rect.center().y
                    } else {
                        icon_slot.center().y
                    };
                    icon_rect = Rect::from_center_size(
                        egui::pos2(icon_slot.center().x, middle),
                        Vec2::splat(icon_side),
                    );
                    if self.closable {
                        let (slot, _) =
                            ui.allocate_exact_size(vec2(close_side, line_height), Sense::hover());
                        let rect = Rect::from_center_size(
                            egui::pos2(slot.center().x, middle),
                            Vec2::splat(close_side),
                        );
                        let response = close_button(ui, rect);
                        closed = response.clicked();
                        close = Some(AlertClose {
                            rect,
                            hovered: response.hovered(),
                            pressed: response.is_pointer_button_down_on(),
                            focused: response.has_focus(),
                            keyboard_focused: crate::keyboard_focused(&response),
                            enabled: ui.is_enabled(),
                        });
                    }
                });
            });
        let rect = frame.response.rect;
        if ui.is_rect_visible(rect) {
            style.paint(
                ui,
                &AlertConfiguration {
                    rect,
                    tint: self.tint,
                    size,
                    icon_rect,
                    close,
                    painter: ui.painter(),
                    behind,
                    icon: self.icon,
                },
            );
        }
        let response = ui.interact(rect, id, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Alert, ui.is_enabled(), &label));
        AlertResponse { response, closed }
    }
}

impl egui::Widget for Alert<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response
    }
}

/// The close button's interaction: a 20-point square, named "Close".
fn close_button(ui: &mut Ui, rect: Rect) -> Response {
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.next_auto_id(), sense);
    ui.skip_ahead_auto_ids(1);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, "Close"));
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// The colours the standard alert draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AlertLook {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) foreground: Color32,
}

/// The colours of an alert tinted `tint`, following gpui-kit: a 4 percent
/// wash of the tint's colour behind it, a 30 percent one as its border,
/// and the full colour for its text and icon. Untinted, or
/// [`Tint::Secondary`], it sits on the background.
pub(crate) fn look(theme: &crate::Colors, tint: Option<Tint>) -> AlertLook {
    let Some(tint) = tint.filter(|tint| *tint != Tint::Secondary) else {
        return AlertLook {
            background: theme.background,
            border: theme.border,
            foreground: theme.foreground,
        };
    };
    let status = tint.fill(theme).background;
    AlertLook {
        background: with_opacity(status, 0.04),
        border: with_opacity(status, 0.3),
        foreground: status,
    }
}

/// An alert's corner radius, padding and gap at each size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Metrics {
    pub(crate) radius: f32,
    pub(crate) padding: Vec2,
    pub(crate) gap: f32,
}

pub(crate) fn metrics(theme: &Tokens, size: Size) -> Metrics {
    let (radius, padding_x, padding_y, gap) = match size {
        Size::XSmall => (theme.shape.radius, 12.0, 6.0, 6.0),
        Size::Small => (theme.shape.radius, 12.0, 8.0, 6.0),
        Size::Medium => (theme.shape.radius, 16.0, 10.0, 12.0),
        Size::Large => (theme.shape.radius_lg, 20.0, 14.0, 12.0),
    };
    Metrics {
        radius,
        padding: vec2(padding_x, padding_y),
        gap,
    }
}

fn icon_for(tint: Option<Tint>) -> GlyphFn {
    match tint {
        None | Some(Tint::Info | Tint::Primary | Tint::Secondary) => icons::info,
        Some(Tint::Success) => icons::circle_check,
        Some(Tint::Warning) => icons::triangle_alert,
        Some(Tint::Danger) => icons::circle_x,
    }
}

/// A proportional font in a heavier weight, when the app registered that
/// family (fastframe-fonts names them `inter-medium`, `inter-semibold`),
/// and the regular one otherwise.
pub(crate) fn weighted_font(ctx: &egui::Context, size: f32, family: &str) -> egui::FontId {
    // The registered family's own name, shared rather than allocated: text
    // in a weight is drawn every frame.
    let registered = ctx.fonts(|fonts| {
        fonts
            .definitions()
            .families
            .keys()
            .find(|registered| {
                matches!(registered, egui::FontFamily::Name(name) if &**name == family)
            })
            .cloned()
    });
    egui::FontId::new(size, registered.unwrap_or(egui::FontFamily::Proportional))
}

/// Lucide's icons, drawn with the painter on their 24-unit grid with a
/// 2-unit stroke, scaled to the square they are given.
pub(crate) mod icons {
    use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};

    fn at(rect: Rect, x: f32, y: f32) -> Pos2 {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    }

    fn stroke(rect: Rect, color: Color32) -> Stroke {
        Stroke::new((rect.width() / 12.0).max(1.0), color)
    }

    fn line(painter: &Painter, rect: Rect, color: Color32, points: &[(f32, f32)]) {
        let points = points.iter().map(|&(x, y)| at(rect, x, y)).collect();
        painter.add(Shape::line(points, stroke(rect, color)));
    }

    fn circle(painter: &Painter, rect: Rect, color: Color32) {
        painter.circle_stroke(
            at(rect, 12.0, 12.0),
            rect.width() * 10.0 / 24.0,
            stroke(rect, color),
        );
    }

    fn dot(painter: &Painter, rect: Rect, color: Color32, x: f32, y: f32) {
        painter.circle_filled(at(rect, x, y), stroke(rect, color).width * 0.6, color);
    }

    /// A chevron pointing down.
    pub(crate) fn chevron_down(painter: &Painter, rect: Rect, color: Color32) {
        line(
            painter,
            rect,
            color,
            &[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)],
        );
    }

    /// A chevron pointing right.
    pub(crate) fn chevron_right(painter: &Painter, rect: Rect, color: Color32) {
        line(
            painter,
            rect,
            color,
            &[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)],
        );
    }

    /// A chevron pointing left.
    pub(crate) fn chevron_left(painter: &Painter, rect: Rect, color: Color32) {
        line(
            painter,
            rect,
            color,
            &[(15.0, 6.0), (9.0, 12.0), (15.0, 18.0)],
        );
    }

    /// A chevron at `angle` radians clockwise from pointing down.
    pub(crate) fn chevron_rotated(painter: &Painter, rect: Rect, color: Color32, angle: f32) {
        let center = rect.center();
        let rotation = egui::emath::Rot2::from_angle(angle);
        let points = [(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]
            .iter()
            .map(|&(x, y)| center + rotation * (at(rect, x, y) - center))
            .collect();
        painter.add(Shape::line(points, stroke(rect, color)));
    }

    /// A cross.
    pub(crate) fn x(painter: &Painter, rect: Rect, color: Color32) {
        line(painter, rect, color, &[(18.0, 6.0), (6.0, 18.0)]);
        line(painter, rect, color, &[(6.0, 6.0), (18.0, 18.0)]);
    }

    /// A tick.
    pub(crate) fn check(painter: &Painter, rect: Rect, color: Color32) {
        line(
            painter,
            rect,
            color,
            &[(20.0, 6.0), (9.0, 17.0), (4.0, 12.0)],
        );
    }

    /// Three dots in a row.
    pub(crate) fn ellipsis(painter: &Painter, rect: Rect, color: Color32) {
        for x in [5.0, 12.0, 19.0] {
            dot(painter, rect, color, x, 12.0);
        }
    }

    /// An "i" in a circle.
    pub(crate) fn info(painter: &Painter, rect: Rect, color: Color32) {
        circle(painter, rect, color);
        line(painter, rect, color, &[(12.0, 16.0), (12.0, 12.0)]);
        dot(painter, rect, color, 12.0, 8.0);
    }

    /// A tick in a circle.
    pub(crate) fn circle_check(painter: &Painter, rect: Rect, color: Color32) {
        circle(painter, rect, color);
        line(
            painter,
            rect,
            color,
            &[(9.0, 12.0), (11.0, 14.0), (15.0, 10.0)],
        );
    }

    /// A cross in a circle.
    pub(crate) fn circle_x(painter: &Painter, rect: Rect, color: Color32) {
        circle(painter, rect, color);
        line(painter, rect, color, &[(15.0, 9.0), (9.0, 15.0)]);
        line(painter, rect, color, &[(9.0, 9.0), (15.0, 15.0)]);
    }

    /// An exclamation mark in a triangle.
    pub(crate) fn triangle_alert(painter: &Painter, rect: Rect, color: Color32) {
        let points = [
            (10.3, 3.9),
            (13.7, 3.9),
            (21.7, 17.9),
            (20.0, 21.0),
            (4.0, 21.0),
            (2.3, 17.9),
        ]
        .iter()
        .map(|&(x, y)| at(rect, x, y))
        .collect();
        painter.add(Shape::closed_line(points, stroke(rect, color)));
        line(painter, rect, color, &[(12.0, 9.0), (12.0, 13.0)]);
        dot(painter, rect, color, 12.0, 17.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_alert_tints_with_its_colour() {
        let theme = Tokens::light();
        let info = look(&theme, Some(Tint::Info));
        assert_eq!(info.foreground, theme.info.background);
        assert_eq!(info.background, with_opacity(theme.info.background, 0.04));
        assert_eq!(info.border, with_opacity(theme.info.background, 0.3));
        assert_eq!(
            look(&theme, Some(Tint::Danger)).foreground,
            theme.danger.background
        );
        assert_eq!(
            look(&theme, Some(Tint::Warning)).foreground,
            theme.warning.background
        );
        assert_eq!(
            look(&theme, Some(Tint::Success)).foreground,
            theme.success.background
        );
    }

    #[test]
    fn the_default_alert_sits_on_the_background() {
        let theme = Tokens::dark();
        let default = look(&theme, None);
        assert_eq!(default.background, theme.background);
        assert_eq!(default.border, theme.border);
        assert_eq!(default.foreground, theme.foreground);
    }

    #[test]
    fn large_alerts_use_the_large_radius() {
        let theme = Tokens::light();
        assert_eq!(metrics(&theme, Size::Large).radius, theme.shape.radius_lg);
        assert_eq!(metrics(&theme, Size::Medium).padding, vec2(16.0, 10.0));
        assert_eq!(metrics(&theme, Size::XSmall).gap, 6.0);
    }

    #[test]
    fn an_alert_fills_the_width_and_grows_with_a_title() {
        let mut heights = Vec::new();
        let mut widths = Vec::new();
        crate::test_ui(|ui| {
            ui.set_width(400.0);
            let plain = ui.add(Alert::info("Saved."));
            let titled = ui.add(Alert::info("Saved.").title("Done"));
            heights.push((plain.rect.height(), titled.rect.height()));
            widths.push(plain.rect.width());
        });
        let (plain, titled) = heights[0];
        assert!(titled > plain, "{titled} > {plain}");
        assert_eq!(widths[0], 400.0);
    }

    #[test]
    fn a_banner_ignores_its_title() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            let banner = &alert_styles::Banner;
            let plain = ui.add(Alert::new("Read only.").style(banner));
            let titled = ui.add(Alert::new("Read only.").style(banner).title("Ignored"));
            heights.push((plain.rect.height(), titled.rect.height()));
        });
        assert_eq!(heights[0].0, heights[0].1);
    }
}
