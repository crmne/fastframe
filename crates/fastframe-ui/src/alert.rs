//! Alerts: a status message with an icon, an optional title and an
//! optional close button, as gpui-kit's `Alert`.

use egui::{
    Color32, CornerRadius, Frame, Image, Layout, Margin, Rect, Response, Role, Sense, Stroke, Ui,
    Vec2, WidgetInfo, WidgetText, vec2,
};

use crate::color::with_opacity;
use crate::{Size, Theme, paint, theme};

/// An alert's colour scheme, with the icon it shows by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AlertVariant {
    /// Neutral, on the background. The default.
    #[default]
    Default,
    /// Tinted with the info colour.
    Info,
    /// Tinted with the success colour.
    Success,
    /// Tinted with the warning colour.
    Warning,
    /// Tinted with the danger colour.
    Error,
}

/// A message that tells people about a change in status without
/// interrupting them.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Alert;
///
/// ui.add(Alert::info("Maintenance starts Friday at 22:00 UTC.").title("Scheduled maintenance"));
/// if Alert::warning("Your API key expires in 6 days.").banner().closable().show(ui).closed {
///     // hide it
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(alert)` or `alert.show(ui)`"]
pub struct Alert<'a> {
    message: WidgetText,
    title: Option<WidgetText>,
    variant: AlertVariant,
    icon: Option<Image<'a>>,
    size: Size,
    banner: bool,
    closable: bool,
}

/// The actions row an alert shows under its message.
type Actions<'f> = Box<dyn FnOnce(&mut Ui) + 'f>;

/// What [`Alert::show`] returns.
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
            variant: AlertVariant::Default,
            icon: None,
            size: Size::Medium,
            banner: false,
            closable: false,
        }
    }

    /// An info alert, with the info icon.
    pub fn info(message: impl Into<WidgetText>) -> Self {
        Self::new(message).variant(AlertVariant::Info)
    }

    /// A success alert, with a ticked circle.
    pub fn success(message: impl Into<WidgetText>) -> Self {
        Self::new(message).variant(AlertVariant::Success)
    }

    /// A warning alert, with a warning triangle.
    pub fn warning(message: impl Into<WidgetText>) -> Self {
        Self::new(message).variant(AlertVariant::Warning)
    }

    /// An error alert, with a crossed circle.
    pub fn error(message: impl Into<WidgetText>) -> Self {
        Self::new(message).variant(AlertVariant::Error)
    }

    /// The colour scheme, and with it the default icon.
    pub fn variant(mut self, variant: AlertVariant) -> Self {
        self.variant = variant;
        self
    }

    /// A bold title above the message. Banners do not show it.
    pub fn title(mut self, title: impl Into<WidgetText>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// An icon in place of the variant's own, tinted with its colour.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The size: padding, gap and corner radius.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// A full-width strip with square corners and its content centred
    /// vertically, for the top of a window or panel. Hides the title.
    pub fn banner(mut self) -> Self {
        self.banner = true;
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
        let theme = theme(ui.ctx());
        let look = look(&theme, self.variant);
        let metrics = metrics(&theme, self.size);
        let radius = if self.banner { 0.0 } else { metrics.radius };
        let id = ui.next_auto_id();
        let text_size = 14.0;
        let font = egui::FontId::proportional(text_size);
        let title_font = weighted_font(ui.ctx(), text_size, "inter-semibold");
        let line_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let icon_side = 16.0;
        let close_side = 20.0;
        let title = if self.banner { None } else { self.title };
        let label = match &title {
            Some(title) => format!("{}: {}", title.text(), self.message.text()),
            None => self.message.text().to_owned(),
        };

        let mut closed = false;
        let frame = Frame::new()
            .fill(look.background)
            .stroke(Stroke::new(1.0, look.border))
            .corner_radius(CornerRadius::from(radius))
            .inner_margin(Margin::symmetric(
                metrics.padding.x as i8,
                metrics.padding.y as i8,
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.with_layout(Layout::left_to_right(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing = vec2(metrics.gap, 0.0);
                    let (icon_slot, _) =
                        ui.allocate_exact_size(vec2(icon_side, line_height), Sense::hover());
                    let close_room = if self.closable {
                        close_side + metrics.gap
                    } else {
                        0.0
                    };
                    let text_width = (ui.available_width() - close_room).max(0.0);
                    let text = ui.allocate_ui_with_layout(
                        vec2(text_width, 0.0),
                        Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(text_width);
                            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                            if let Some(title) = title {
                                ui.scope(|ui| {
                                    ui.style_mut().override_font_id = Some(title_font);
                                    ui.add(
                                        egui::Label::new(title.color(look.foreground)).truncate(),
                                    );
                                });
                            }
                            ui.style_mut().override_font_id = Some(font);
                            ui.add(egui::Label::new(self.message.color(look.foreground)).wrap());
                            if let Some(add_actions) = add_actions {
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                                    add_actions(ui);
                                });
                            }
                        },
                    );
                    // The icon and close button sit on the first line of
                    // text, or in the middle of a banner.
                    let middle = if self.banner {
                        text.response.rect.center().y
                    } else {
                        icon_slot.center().y
                    };
                    let icon_rect = Rect::from_center_size(
                        egui::pos2(icon_slot.center().x, middle),
                        Vec2::splat(icon_side),
                    );
                    match self.icon {
                        Some(icon) => {
                            icon.tint(look.foreground).paint_at(ui, icon_rect);
                        }
                        None => icon_for(self.variant)(ui.painter(), icon_rect, look.foreground),
                    }
                    if self.closable {
                        let (slot, _) =
                            ui.allocate_exact_size(vec2(close_side, line_height), Sense::hover());
                        let rect = Rect::from_center_size(
                            egui::pos2(slot.center().x, middle),
                            Vec2::splat(close_side),
                        );
                        closed = close_button(ui, rect, &theme, look).clicked();
                    }
                });
            });
        let response = ui.interact(frame.response.rect, id, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Alert, ui.is_enabled(), &label));
        AlertResponse { response, closed }
    }
}

impl egui::Widget for Alert<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response
    }
}

/// The close button: a 16-point cross in a 20-point square that takes the
/// alert's own tint on hover.
fn close_button(ui: &mut Ui, rect: Rect, theme: &Theme, look: AlertLook) -> Response {
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.next_auto_id(), sense);
    ui.skip_ahead_auto_ids(1);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, "Close"));
    let painter = ui.painter();
    let background = if !enabled {
        Color32::TRANSPARENT
    } else if response.is_pointer_button_down_on() {
        with_opacity(look.background, 0.9)
    } else if response.hovered() {
        with_opacity(look.background, 0.8)
    } else {
        Color32::TRANSPARENT
    };
    painter.rect_filled(rect, CornerRadius::from(theme.radius), background);
    if response.has_focus() {
        paint::focus_ring(painter, rect, theme.radius, theme);
    }
    let color = if enabled {
        look.foreground
    } else {
        with_opacity(look.foreground, 0.5)
    };
    icons::x(painter, rect.shrink(2.0), color);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// The colours an alert draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AlertLook {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) foreground: Color32,
}

/// The colours of `variant`, following gpui-kit: a 4 percent tint of the
/// status colour behind it, a 30 percent tint as its border, and the full
/// colour for its text and icon.
pub(crate) fn look(theme: &Theme, variant: AlertVariant) -> AlertLook {
    let status = match variant {
        AlertVariant::Default => {
            return AlertLook {
                background: theme.background,
                border: theme.border,
                foreground: theme.foreground,
            };
        }
        AlertVariant::Info => theme.info.background,
        AlertVariant::Success => theme.success.background,
        AlertVariant::Warning => theme.warning.background,
        AlertVariant::Error => theme.danger.background,
    };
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

pub(crate) fn metrics(theme: &Theme, size: Size) -> Metrics {
    let (radius, padding_x, padding_y, gap) = match size {
        Size::XSmall => (theme.radius, 12.0, 6.0, 6.0),
        Size::Small => (theme.radius, 12.0, 8.0, 6.0),
        Size::Medium => (theme.radius, 16.0, 10.0, 12.0),
        Size::Large => (theme.radius_lg, 20.0, 14.0, 12.0),
    };
    Metrics {
        radius,
        padding: vec2(padding_x, padding_y),
        gap,
    }
}

fn icon_for(variant: AlertVariant) -> crate::button::GlyphFn {
    match variant {
        AlertVariant::Default | AlertVariant::Info => icons::info,
        AlertVariant::Success => icons::circle_check,
        AlertVariant::Warning => icons::triangle_alert,
        AlertVariant::Error => icons::circle_x,
    }
}

/// A proportional font in a heavier weight, when the app registered that
/// family (fastframe-fonts names them `inter-medium`, `inter-semibold`),
/// and the regular one otherwise.
pub(crate) fn weighted_font(ctx: &egui::Context, size: f32, family: &str) -> egui::FontId {
    let named = egui::FontFamily::Name(family.into());
    let known = ctx.fonts(|fonts| fonts.definitions().families.contains_key(&named));
    egui::FontId::new(
        size,
        if known {
            named
        } else {
            egui::FontFamily::Proportional
        },
    )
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
        let theme = Theme::light();
        let info = look(&theme, AlertVariant::Info);
        assert_eq!(info.foreground, theme.info.background);
        assert_eq!(info.background, with_opacity(theme.info.background, 0.04));
        assert_eq!(info.border, with_opacity(theme.info.background, 0.3));
        assert_eq!(
            look(&theme, AlertVariant::Error).foreground,
            theme.danger.background
        );
        assert_eq!(
            look(&theme, AlertVariant::Warning).foreground,
            theme.warning.background
        );
        assert_eq!(
            look(&theme, AlertVariant::Success).foreground,
            theme.success.background
        );
    }

    #[test]
    fn the_default_alert_sits_on_the_background() {
        let theme = Theme::dark();
        let default = look(&theme, AlertVariant::Default);
        assert_eq!(default.background, theme.background);
        assert_eq!(default.border, theme.border);
        assert_eq!(default.foreground, theme.foreground);
    }

    #[test]
    fn large_alerts_use_the_large_radius() {
        let theme = Theme::light();
        assert_eq!(metrics(&theme, Size::Large).radius, theme.radius_lg);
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
            let plain = ui.add(Alert::new("Read only.").banner());
            let titled = ui.add(Alert::new("Read only.").banner().title("Ignored"));
            heights.push((plain.rect.height(), titled.rect.height()));
        });
        assert_eq!(heights[0].0, heights[0].1);
    }
}
