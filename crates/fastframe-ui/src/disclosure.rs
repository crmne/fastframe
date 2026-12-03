//! One disclosure, drawn by a style, as SwiftUI's `DisclosureGroup`: a
//! header that stays visible and content that slides open below it.
//!
//! A [`Disclosure`] says what it is: its title and icon, whether it is
//! open, and its [`Size`]. A [`DisclosureStyle`] decides how its header
//! looks and how its content is inset. The built-in styles in
//! [`disclosure_styles`] draw gpui-kit's collapsible trigger and accordion
//! item; an app can write its own and set it for one disclosure with
//! [`Disclosure::style`] or for every disclosure in a part of the window
//! with [`UiExt::disclosure_style`](crate::UiExt::disclosure_style). A
//! [`DisclosureGroup`] stacks disclosures into an accordion, where opening
//! one may close the others.

use std::sync::Arc;

use egui::collapsing_header::CollapsingState;
use egui::{
    Color32, Context, CornerRadius, FontId, Frame, Galley, Id, Image, InnerResponse, Margin,
    Painter, Pos2, Rect, Response, RichText, Role, Sense, Stroke, TextWrapMode, Ui, Vec2,
    WidgetInfo, WidgetText, pos2, vec2,
};

use crate::environment;
use crate::{Size, Tokens, paint, theme};

/// Draws a [`Disclosure`]'s header, like SwiftUI's `DisclosureGroupStyle`.
///
/// The disclosure does everything else: it lays out the title in the room
/// [`DisclosureStyle::header`] leaves, takes the space, opens and closes
/// when clicked or when Space or Enter is pressed while it has focus,
/// slides its content, and tells screen readers whether it is expanded.
///
/// ```
/// use std::f32::consts::FRAC_PI_2;
/// use fastframe_ui::{DisclosureConfiguration, DisclosureHeader, DisclosureStyle, Size};
///
/// /// The title, with a chevron after it that turns as it opens.
/// struct Trailing;
///
/// impl DisclosureStyle for Trailing {
///     fn paint(&self, ui: &egui::Ui, disclosure: &DisclosureConfiguration<'_>) {
///         let theme = fastframe_ui::theme(ui.ctx());
///         disclosure.paint_title(ui, theme.foreground);
///         let rect = disclosure.rect;
///         let chevron = egui::Rect::from_center_size(
///             egui::pos2(rect.right() - 8.0, rect.center().y),
///             egui::Vec2::splat(12.0),
///         );
///         let angle = (disclosure.openness - 1.0) * FRAC_PI_2;
///         disclosure.paint_chevron(chevron, theme.muted_foreground, angle);
///     }
///
///     fn header(&self, ctx: &egui::Context, size: Size) -> DisclosureHeader {
///         DisclosureHeader {
///             trailing: 20.0,
///             ..DisclosureHeader::new(egui::FontId::proportional(
///                 fastframe_ui::theme(ctx).shape.controls.text_size(size),
///             ))
///         }
///     }
/// }
/// ```
pub trait DisclosureStyle: Send + Sync + std::any::Any {
    /// Paints the header: its background, its title (usually with
    /// [`DisclosureConfiguration::paint_title`]), a chevron and its focus
    /// ring.
    fn paint(&self, ui: &Ui, disclosure: &DisclosureConfiguration<'_>);

    /// How the header is laid out: its font, padding and the room it keeps
    /// beside the title. A plain title in the body size by default.
    fn header(&self, ctx: &Context, size: Size) -> DisclosureHeader {
        let _ = size;
        DisclosureHeader::new(crate::theme(ctx).shape.text_styles.body.font_id(ctx))
    }

    /// How the content is inset under the header. Not at all by default.
    fn body(&self, size: Size) -> DisclosureBody {
        let _ = size;
        DisclosureBody::default()
    }
}

/// How a [`DisclosureStyle`] lays out a header.
#[derive(Clone, Debug, PartialEq)]
pub struct DisclosureHeader {
    /// The title's font.
    pub font: FontId,
    /// The space around the content, left and right, top and bottom.
    pub padding: Vec2,
    /// The least height of the header.
    pub min_height: f32,
    /// Whether a long title wraps or is cut short.
    pub wrap: TextWrapMode,
    /// Room kept before the icon and title, such as for a chevron.
    pub leading: f32,
    /// Room kept after the title.
    pub trailing: f32,
    /// The gap between the icon and the title.
    pub icon_gap: f32,
}

impl DisclosureHeader {
    /// A header with a title in `font`, no padding and no room kept.
    #[must_use]
    pub fn new(font: FontId) -> Self {
        Self {
            font,
            padding: Vec2::ZERO,
            min_height: 0.0,
            wrap: TextWrapMode::Wrap,
            leading: 0.0,
            trailing: 0.0,
            icon_gap: 8.0,
        }
    }
}

/// How a [`DisclosureStyle`] insets the content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DisclosureBody {
    /// The space around the content.
    pub margin: Margin,
    /// The text size inside the content, if the style sets one.
    pub text_size: Option<f32>,
}

/// What a disclosure's header is doing, for its style to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisclosureState {
    /// The pointer is over it.
    pub hovered: bool,
    /// It is being pressed.
    pub pressed: bool,
    /// It can open and close.
    pub enabled: bool,
    /// It has focus, from the keyboard, a click that asked for it or the
    /// app.
    pub focused: bool,
    /// It has focus and the person is using the keyboard, so it shows a
    /// focus ring ([`keyboard_focused`](crate::keyboard_focused)). A click
    /// never shows one.
    pub keyboard_focused: bool,
}

/// Everything a [`DisclosureStyle`] needs to draw one header.
pub struct DisclosureConfiguration<'a> {
    /// Where the header is.
    pub rect: Rect,
    /// Its widget id, the one its [`Response`](egui::Response) carries:
    /// for registering the control with something of the app's own, such
    /// as a focus outline it draws itself.
    pub id: egui::Id,
    /// Whether it is open.
    pub is_open: bool,
    /// How far it has opened, from 0 to 1, over egui's animation time.
    pub openness: f32,
    /// Its size.
    pub size: Size,
    /// What it is doing.
    pub state: DisclosureState,
    painter: Painter,
    title: (Pos2, Arc<Galley>),
    icon: Option<(Rect, Image<'a>)>,
}

impl DisclosureConfiguration<'_> {
    /// A painter for the header.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        &self.painter
    }

    /// The title, laid out where it goes.
    #[must_use]
    pub fn title(&self) -> &Arc<Galley> {
        &self.title.1
    }

    /// Paints the icon and title in `color`.
    pub fn paint_title(&self, ui: &Ui, color: Color32) {
        if let Some((rect, icon)) = &self.icon {
            icon.clone().tint(color).paint_at(ui, *rect);
        }
        let (pos, galley) = &self.title;
        self.painter
            .galley_with_override_text_color(*pos, galley.clone(), color);
    }

    /// A chevron filling `rect`, pointing down turned `angle` radians
    /// clockwise: 0 points down, minus a quarter turn points right.
    pub fn paint_chevron(&self, rect: Rect, color: Color32, angle: f32) {
        crate::alert::icons::chevron_rotated(&self.painter, rect, color, angle);
    }

    /// The theme's focus ring around `rect`, while the header has focus from the keyboard.
    pub fn paint_focus_ring(&self, theme: &Tokens, rect: Rect, radius: f32) {
        if self.state.keyboard_focused {
            paint::focus_ring(&self.painter, rect, radius, theme);
        }
    }
}

/// The styles that draw gpui-kit's disclosures.
pub mod disclosure_styles {
    use std::f32::consts::PI;

    use egui::{Context, CornerRadius, Margin, Rect, TextWrapMode, Vec2, pos2, vec2};

    use super::{DisclosureBody, DisclosureConfiguration, DisclosureHeader, DisclosureStyle};
    use crate::alert::{icons, weighted_font};
    use crate::{Size, theme};

    /// gpui-kit's collapsible trigger, and the default: a 28 point row with
    /// a chevron pointing right when closed and down when open, then the
    /// title, washed with the accent colour under the pointer. The content
    /// is not inset.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Row;

    /// gpui-kit's accordion item, and the default inside a
    /// [`DisclosureGroup`](super::DisclosureGroup): a medium-weight title
    /// with a chevron at the end that turns as it opens, padded by the
    /// size, and content inset to line up with the title. A disabled item
    /// hides its chevron.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Accordion;

    /// A row's padding and the chevron's side and gap.
    const ROW_PADDING: f32 = 8.0;
    const CHEVRON: f32 = 12.0;
    const ROW_GAP: f32 = 8.0;

    impl DisclosureStyle for Row {
        fn paint(&self, ui: &egui::Ui, disclosure: &DisclosureConfiguration<'_>) {
            let theme = theme(ui.ctx());
            let rect = disclosure.rect;
            let painter = disclosure.painter();
            let enabled = disclosure.state.enabled;
            if enabled && disclosure.state.hovered {
                painter.rect_filled(rect, CornerRadius::from(theme.shape.radius), theme.accent);
            }
            disclosure.paint_focus_ring(&theme, rect, theme.shape.radius);
            let chevron_rect = Rect::from_center_size(
                pos2(rect.left() + ROW_PADDING + CHEVRON / 2.0, rect.center().y),
                Vec2::splat(CHEVRON),
            );
            let muted = theme.muted_foreground;
            if disclosure.is_open {
                icons::chevron_down(painter, chevron_rect, muted);
            } else {
                icons::chevron_right(painter, chevron_rect, muted);
            }
            disclosure.paint_title(ui, if enabled { theme.foreground } else { muted });
        }

        fn header(&self, ctx: &Context, _: Size) -> DisclosureHeader {
            DisclosureHeader {
                padding: vec2(ROW_PADDING, 0.0),
                min_height: 28.0,
                wrap: TextWrapMode::Truncate,
                leading: CHEVRON + ROW_GAP,
                ..DisclosureHeader::new(crate::theme(ctx).shape.text_styles.body.font_id(ctx))
            }
        }
    }

    /// An accordion item's padding, gap between icon and title, and text
    /// size: gpui-kit's 4 by 6 points of padding when extra small, 6 by 8
    /// when small, 8 by 12 at medium and 12 by 16 when large.
    pub(crate) fn accordion_metrics(size: Size) -> (Vec2, f32, f32) {
        let (padding_y, padding_x) = match size {
            Size::XSmall => (4.0, 6.0),
            Size::Small => (6.0, 8.0),
            Size::Medium => (8.0, 12.0),
            Size::Large => (12.0, 16.0),
        };
        let icon_gap = if matches!(size, Size::XSmall | Size::Small) {
            4.0
        } else {
            8.0
        };
        let text_size = match size {
            Size::XSmall => 12.0,
            Size::Large => 16.0,
            Size::Small | Size::Medium => 14.0,
        };
        (vec2(padding_x, padding_y), icon_gap, text_size)
    }

    impl DisclosureStyle for Accordion {
        fn paint(&self, ui: &egui::Ui, disclosure: &DisclosureConfiguration<'_>) {
            let theme = theme(ui.ctx());
            let rect = disclosure.rect;
            let enabled = disclosure.state.enabled;
            disclosure.paint_focus_ring(&theme, rect.shrink(3.0), theme.shape.radius);
            let color = if enabled {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            disclosure.paint_title(ui, color);
            // A disabled item has no chevron, as in gpui-kit.
            if enabled {
                let (padding, _, _) = accordion_metrics(disclosure.size);
                let center = pos2(rect.right() - padding.x - CHEVRON / 2.0, rect.center().y);
                let chevron_rect = Rect::from_center_size(center, Vec2::splat(CHEVRON));
                icons::chevron_rotated(
                    disclosure.painter(),
                    chevron_rect,
                    theme.muted_foreground,
                    disclosure.openness * PI,
                );
            }
        }

        fn header(&self, ctx: &Context, size: Size) -> DisclosureHeader {
            let (padding, icon_gap, text_size) = accordion_metrics(size);
            DisclosureHeader {
                padding,
                icon_gap,
                // The chevron and twelve points before it.
                trailing: CHEVRON + 12.0,
                ..DisclosureHeader::new(weighted_font(ctx, text_size, "inter-medium"))
            }
        }

        fn body(&self, size: Size) -> DisclosureBody {
            let (padding, _, text_size) = accordion_metrics(size);
            DisclosureBody {
                margin: Margin {
                    left: padding.x as i8,
                    right: padding.x as i8,
                    top: 0,
                    bottom: padding.y as i8,
                },
                text_size: Some(text_size),
            }
        }
    }
}

crate::environment::style_key!(
    /// The key of the [`DisclosureStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    DisclosureStyleKey,
    DisclosureStyle,
    "fastframe-ui-env-disclosure-style"
);

/// Draws every disclosure `add_contents` draws with `style`, for
/// [`UiExt::disclosure_style`](crate::UiExt::disclosure_style).
pub(crate) fn with_style<R>(
    ui: &mut Ui,
    style: Arc<dyn DisclosureStyle>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    environment::with::<DisclosureStyleKey, R>(ui, style, add_contents)
}

/// The style a disclosure draws with: its own, or the one around it.
type ResolvedStyle<'a> = crate::environment::Styled<'a, dyn DisclosureStyle>;

/// `own`, else the style set around this point, else the look's, else
/// `default`.
fn resolve_style<'a>(
    ctx: &Context,
    own: Option<&'a (dyn DisclosureStyle + 'static)>,
    default: &'static (dyn DisclosureStyle + 'static),
) -> ResolvedStyle<'a> {
    environment::style::<DisclosureStyleKey>(ctx, own, default)
}

/// A header that is always shown and content below it that slides open
/// while it is open, like SwiftUI's `DisclosureGroup`.
///
/// Clicking the header, or pressing Space or Enter while it has focus,
/// opens and closes it. The open state lives in egui's memory under an id
/// made from the title (or [`Disclosure::id_salt`]), or in a caller's
/// `bool` given with [`Disclosure::open`]. With
/// [`Disclosure::show_with_header`] the header is any widgets of your own
/// instead, given the open state to change.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Disclosure;
///
/// Disclosure::new("API Keys").show(ui, |ui| ui.label("sk-live-..."));
///
/// let mut open = false;
/// Disclosure::new("Order #4189").open(&mut open).show_with_header(
///     ui,
///     |ui, open| {
///         if ui.button("Show details").clicked() {
///             *open = !*open;
///         }
///     },
///     |ui| ui.label("2x Studio Headphones"),
/// );
/// # }
/// ```
#[must_use = "show it with `disclosure.show(ui, |ui| ...)`"]
pub struct Disclosure<'a> {
    title: WidgetText,
    icon: Option<Image<'a>>,
    id_salt: Option<egui::IdSalt>,
    open: Option<&'a mut bool>,
    default_open: bool,
    gap: f32,
    style: Option<&'a (dyn DisclosureStyle + 'static)>,
    size: Option<Size>,
    disabled: bool,
}

/// What [`Disclosure::show`] and [`Disclosure::show_with_header`] return.
pub struct DisclosureResponse<H, B> {
    /// The header's response, or what a header of your own returned.
    pub header: H,
    /// What the content returned, when it showed.
    pub body: Option<B>,
    /// Whether it is open after this frame.
    pub open: bool,
    /// The whole disclosure, header and content.
    pub response: Response,
}

impl<'a> Disclosure<'a> {
    /// A disclosure headed by `title`.
    pub fn new(title: impl Into<WidgetText>) -> Self {
        Self {
            title: title.into(),
            icon: None,
            id_salt: None,
            open: None,
            default_open: false,
            gap: 0.0,
            style: None,
            size: None,
            disabled: false,
        }
    }

    /// An icon before the title.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Keeps the open state in egui's memory under `id_salt` instead of
    /// the title, for two disclosures with one title.
    pub fn id_salt(mut self, id_salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(id_salt));
        self
    }

    /// Keeps the open state in `open` instead of egui's memory.
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether it starts open, when it keeps its state in egui's memory.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Space between the header and the content, in points; it slides
    /// with the content. None by default.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn DisclosureStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// The size, instead of the one set around it with
    /// [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Stops it from opening or closing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn resolved_size(&self, ctx: &Context) -> Size {
        self.size
            .or_else(|| environment::control_size(ctx))
            .unwrap_or_default()
    }

    /// The id its open state lives under.
    fn id(&self, ui: &Ui) -> Id {
        match self.id_salt {
            Some(salt) => ui.make_persistent_id(salt),
            None => ui.make_persistent_id(self.title.text()),
        }
    }

    /// Shows the header its style draws, then `add_body` while open.
    pub fn show<B>(
        self,
        ui: &mut Ui,
        add_body: impl FnOnce(&mut Ui) -> B,
    ) -> DisclosureResponse<Response, B> {
        let style = resolve_style(ui.ctx(), self.style, &disclosure_styles::Row);
        let size = self.resolved_size(ui.ctx());
        let id = self.id(ui);
        let body = style.body(size);
        let Self {
            title,
            icon,
            open,
            default_open,
            gap,
            disabled,
            ..
        } = self;
        show_inner(
            ui,
            id,
            (open, default_open, gap),
            |ui, open| {
                let enabled = ui.is_enabled() && !disabled;
                let mut header = Header::place(ui, &*style, size, title, icon, enabled);
                if header.response.clicked() {
                    *open = !*open;
                    header.response.mark_changed();
                }
                let openness = openness(ui.ctx(), id, *open);
                header.paint(ui, &*style, size, *open, openness)
            },
            |ui, item_spacing| show_body(ui, body, item_spacing, add_body),
        )
    }

    /// Shows `add_header` instead of a header drawn by the style, then
    /// `add_body` while open. The header gets the open state to change,
    /// and its widgets name it for screen readers.
    pub fn show_with_header<H, B>(
        self,
        ui: &mut Ui,
        add_header: impl FnOnce(&mut Ui, &mut bool) -> H,
        add_body: impl FnOnce(&mut Ui) -> B,
    ) -> DisclosureResponse<H, B> {
        let id = self.id(ui);
        show_inner(
            ui,
            id,
            (self.open, self.default_open, self.gap),
            add_header,
            |ui, item_spacing| {
                ui.spacing_mut().item_spacing = item_spacing;
                add_body(ui)
            },
        )
    }
}

/// Shows a header, then the content under it while open, sliding, as
/// gpui-kit's `Collapsible`, given the caller's open state (if any),
/// whether it starts open, and the gap above the content.
fn show_inner<H, B>(
    ui: &mut Ui,
    id: Id,
    (target, default_open, gap): (Option<&mut bool>, bool, f32),
    add_header: impl FnOnce(&mut Ui, &mut bool) -> H,
    add_body: impl FnOnce(&mut Ui, Vec2) -> B,
) -> DisclosureResponse<H, B> {
    let initial = target.as_deref().copied().unwrap_or(default_open);
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, initial);
    let mut open = match &target {
        Some(open) => **open,
        None => state.is_open(),
    };
    let shown = ui.vertical(|ui| {
        let item_spacing = ui.spacing().item_spacing;
        ui.spacing_mut().item_spacing.y = gap;
        let header = ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing = item_spacing;
                add_header(ui, &mut open)
            })
            .inner;
        state.set_open(open);
        let body = state
            .show_body_unindented(ui, |ui| add_body(ui, item_spacing))
            .map(|body| body.inner);
        (header, body)
    });
    if let Some(target) = target {
        *target = open;
    }
    let (header, body) = shown.inner;
    DisclosureResponse {
        header,
        body,
        open,
        response: shown.response,
    }
}

impl From<&str> for Disclosure<'_> {
    fn from(title: &str) -> Self {
        Self::new(title)
    }
}

impl From<String> for Disclosure<'_> {
    fn from(title: String) -> Self {
        Self::new(title)
    }
}

impl From<RichText> for Disclosure<'_> {
    fn from(title: RichText) -> Self {
        Self::new(title)
    }
}

impl From<WidgetText> for Disclosure<'_> {
    fn from(title: WidgetText) -> Self {
        Self::new(title)
    }
}

/// How far the content under `id` has opened, as egui's
/// `CollapsingState::openness` reckons it.
fn openness(ctx: &Context, id: Id, open: bool) -> f32 {
    if ctx.memory(|memory| memory.everything_is_visible()) {
        1.0
    } else {
        ctx.animate_bool_responsive(id, open)
    }
}

/// Shows content inset as `body` asks, with the spacing around the
/// disclosure.
fn show_body<B>(
    ui: &mut Ui,
    body: DisclosureBody,
    item_spacing: Vec2,
    add_body: impl FnOnce(&mut Ui) -> B,
) -> B {
    if body == DisclosureBody::default() {
        ui.spacing_mut().item_spacing = item_spacing;
        return add_body(ui);
    }
    Frame::new()
        .inner_margin(body.margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = item_spacing;
            if let Some(text_size) = body.text_size {
                ui.style_mut().override_font_id = Some(FontId::proportional(text_size));
            }
            add_body(ui)
        })
        .inner
}

/// A header laid out and allocated, before its style paints it.
struct Header<'a> {
    response: Response,
    title: (Pos2, Arc<Galley>),
    icon: Option<(Rect, Image<'a>)>,
    enabled: bool,
}

impl<'a> Header<'a> {
    /// Lays out a header across the available width and takes its space.
    fn place(
        ui: &mut Ui,
        style: &dyn DisclosureStyle,
        size: Size,
        title: WidgetText,
        icon: Option<Image<'a>>,
        enabled: bool,
    ) -> Self {
        let layout = style.header(ui.ctx(), size);
        let width = ui.available_width();
        let icon_size = crate::theme(ui.ctx()).shape.controls.icon_size(size);
        let icon_room = if icon.is_some() {
            icon_size + layout.icon_gap
        } else {
            0.0
        };
        let wrap_width =
            (width - 2.0 * layout.padding.x - layout.leading - layout.trailing - icon_room)
                .max(1.0);
        let galley =
            crate::bidi::reorder(title.into_galley(ui, Some(layout.wrap), wrap_width, layout.font));
        let height = (galley.size().y + 2.0 * layout.padding.y)
            .round()
            .max(layout.min_height);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        let mut x = rect.left() + layout.padding.x + layout.leading;
        let icon = icon.map(|icon| {
            let icon_rect = Rect::from_center_size(
                pos2(x + icon_size / 2.0, rect.center().y),
                Vec2::splat(icon_size),
            );
            x += icon_room;
            (icon_rect, icon)
        });
        let y = paint::text_top(ui.ctx(), rect.center().y, &galley);
        Self {
            response,
            title: (pos2(x, y), galley),
            icon,
            enabled,
        }
    }

    /// Reports the header to screen readers and has `style` paint it.
    fn paint(
        self,
        ui: &Ui,
        style: &dyn DisclosureStyle,
        size: Size,
        open: bool,
        openness: f32,
    ) -> Response {
        let response = self.response;
        let enabled = self.enabled;
        let (_, galley) = &self.title;
        let text = galley.text();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_expanded(open));
        if ui.is_rect_visible(response.rect) {
            let configuration = DisclosureConfiguration {
                rect: response.rect,
                id: response.id,
                is_open: open,
                openness,
                size,
                state: DisclosureState {
                    hovered: response.hovered(),
                    pressed: response.is_pointer_button_down_on(),
                    enabled,
                    focused: response.has_focus(),
                    keyboard_focused: crate::keyboard_focused(&response),
                },
                painter: ui.painter().clone(),
                title: self.title,
                icon: self.icon,
            };
            style.paint(ui, &configuration);
        }
        if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// Disclosures stacked into one accordion: each a header that opens its
/// content below it, one open at a time unless
/// [`DisclosureGroup::multiple`] is set.
///
/// The open items live in egui's memory under the group's id, or in a
/// caller's list given with [`DisclosureGroup::open`]. Its disclosures
/// are drawn with [`disclosure_styles::Accordion`] unless the group or the
/// area around it chooses another style.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::DisclosureGroup;
///
/// DisclosureGroup::new("faq").default_open([0]).show(ui, |group| {
///     group.add("Is it accessible?", |ui| {
///         ui.label("Yes. Each header is a button that reports whether it is expanded.");
///     });
///     group.add("Is it animated?", |ui| {
///         ui.label("Yes. The content slides open and the chevron turns.");
///     });
/// });
/// # }
/// ```
#[must_use = "show it with `group.show(ui, |group| ...)`"]
pub struct DisclosureGroup<'a> {
    id_salt: egui::IdSalt,
    multiple: bool,
    bordered: bool,
    style: Option<&'a (dyn DisclosureStyle + 'static)>,
    size: Option<Size>,
    disabled: bool,
    open: Option<&'a mut Vec<usize>>,
    default_open: Vec<usize>,
}

impl<'a> DisclosureGroup<'a> {
    /// A group whose open items egui remembers under `id_salt`.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
            multiple: false,
            bordered: true,
            style: None,
            size: None,
            disabled: false,
            open: None,
            default_open: Vec::new(),
        }
    }

    /// Lets several items stay open at once. Off by default: opening one
    /// closes the others.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Draws the group as one rounded, outlined card. On by default.
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Draws every item with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn DisclosureStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// The size of every item, instead of the one set around it with
    /// [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Stops every item from opening or closing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keeps the indices of the open items in `open` instead of egui's
    /// memory.
    pub fn open(mut self, open: &'a mut Vec<usize>) -> Self {
        self.open = Some(open);
        self
    }

    /// The items open the first time the group shows, when it keeps its
    /// state in egui's memory.
    pub fn default_open(mut self, items: impl IntoIterator<Item = usize>) -> Self {
        self.default_open = items.into_iter().collect();
        self
    }

    /// Shows the group; add its items in `add_items`. The response is
    /// marked changed when an item opened or closed.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        add_items: impl FnOnce(&mut DisclosureGroupUi<'_, 'a>) -> R,
    ) -> InnerResponse<R> {
        let theme = theme(ui.ctx());
        let id = ui.make_persistent_id(self.id_salt);
        let open = match &self.open {
            Some(open) => (*open).clone(),
            None => ui
                .data(|data| data.get_temp::<Vec<usize>>(id))
                .unwrap_or(self.default_open),
        };
        let style = resolve_style(ui.ctx(), self.style, &disclosure_styles::Accordion);
        let size = self
            .size
            .or_else(|| environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let frame = Frame::new()
            .fill(theme.accordion)
            .stroke(if self.bordered {
                Stroke::new(1.0, theme.border)
            } else {
                Stroke::NONE
            })
            .corner_radius(CornerRadius::from(if self.bordered {
                theme.shape.radius_lg
            } else {
                0.0
            }));
        let enabled = ui.is_enabled() && !self.disabled;
        let shown = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let item_spacing = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let mut group = DisclosureGroupUi {
                ui,
                theme,
                style,
                id,
                index: 0,
                open,
                multiple: self.multiple,
                size,
                enabled,
                item_spacing,
                changed: false,
            };
            let inner = add_items(&mut group);
            (inner, group.open, group.changed)
        });
        let (inner, open, changed) = shown.inner;
        match self.open {
            Some(target) => *target = open,
            None => {
                ui.data_mut(|data| data.insert_temp(id, open));
            }
        }
        let mut response = shown.response;
        if changed {
            response.mark_changed();
        }
        InnerResponse::new(inner, response)
    }
}

/// Adds items to a [`DisclosureGroup`].
pub struct DisclosureGroupUi<'u, 'a> {
    ui: &'u mut Ui,
    theme: Arc<Tokens>,
    style: ResolvedStyle<'a>,
    id: Id,
    index: usize,
    open: Vec<usize>,
    multiple: bool,
    size: Size,
    enabled: bool,
    item_spacing: Vec2,
    changed: bool,
}

impl DisclosureGroupUi<'_, '_> {
    /// Adds an item: its header, then `add_body` while it is open. The
    /// group decides whether it is open and how it looks, so the
    /// disclosure's own open state, style and size are not used. Returns
    /// the header's response, clicked when it opened or closed.
    pub fn add<'i, R>(
        &mut self,
        disclosure: impl Into<Disclosure<'i>>,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> Response {
        let disclosure = disclosure.into();
        let index = self.index;
        self.index += 1;
        let enabled = self.enabled && !disclosure.disabled;
        let style = &*self.style;
        let ui = &mut *self.ui;

        if index > 0 {
            let width = ui.available_width();
            let (line, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
            let y = ui.painter().round_to_pixel_center(line.center().y);
            ui.painter()
                .hline(line.x_range(), y, Stroke::new(1.0, self.theme.border));
        }

        let header = Header::place(
            ui,
            style,
            self.size,
            disclosure.title,
            disclosure.icon,
            enabled,
        );
        if header.response.clicked() {
            toggle(&mut self.open, index, self.multiple);
            self.changed = true;
        }
        let open = self.open.contains(&index);
        let mut state =
            CollapsingState::load_with_default_open(ui.ctx(), self.id.with(index), open);
        state.set_open(open);
        let openness = state.openness(ui.ctx());
        let response = header.paint(ui, style, self.size, open, openness);

        let body = style.body(self.size);
        let item_spacing = self.item_spacing;
        state.show_body_unindented(ui, |ui| show_body(ui, body, item_spacing, add_body));
        response
    }
}

/// Opens item `index` if it is closed and closes it if it is open. Without
/// `multiple`, opening an item closes every other.
pub(crate) fn toggle(open: &mut Vec<usize>, index: usize, multiple: bool) {
    if let Some(position) = open.iter().position(|&item| item == index) {
        open.remove(position);
    } else {
        if !multiple {
            open.clear();
        }
        open.push(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UiExt;

    #[test]
    fn a_single_group_keeps_one_item_open() {
        let mut open = vec![0];
        toggle(&mut open, 2, false);
        assert_eq!(open, vec![2]);
        toggle(&mut open, 2, false);
        assert!(open.is_empty());
    }

    #[test]
    fn a_multiple_group_keeps_every_item_open() {
        let mut open = vec![0];
        toggle(&mut open, 2, true);
        assert_eq!(open, vec![0, 2]);
        toggle(&mut open, 0, true);
        assert_eq!(open, vec![2]);
    }

    #[test]
    fn accordion_padding_follows_the_size() {
        use disclosure_styles::accordion_metrics;
        assert_eq!(accordion_metrics(Size::Medium).0, vec2(12.0, 8.0));
        assert_eq!(accordion_metrics(Size::Large).2, 16.0);
        assert_eq!(accordion_metrics(Size::XSmall).1, 4.0);
    }

    fn group_height(open: Vec<usize>) -> (f32, bool) {
        let mut open = open;
        let mut result = (0.0, false);
        crate::test_ui(|ui| {
            let mut body_shown = false;
            let response = DisclosureGroup::new("test")
                .open(&mut open)
                .show(ui, |group| {
                    group.add("First", |ui| {
                        body_shown = true;
                        ui.add_space(60.0);
                    });
                    group.add("Second", |_| {});
                });
            result = (response.response.rect.height(), body_shown);
        });
        result
    }

    #[test]
    fn an_open_item_shows_its_content_between_the_headers() {
        let (closed, closed_shown) = group_height(vec![]);
        let (open, open_shown) = group_height(vec![0]);
        assert!(!closed_shown);
        assert!(open_shown);
        assert!(open >= closed + 60.0, "{open} >= {closed} + 60");
    }

    fn show(open: bool) -> (bool, f32) {
        let mut open = open;
        let mut result = (false, 0.0);
        crate::test_ui(|ui| {
            let shown = Disclosure::new("test").open(&mut open).show_with_header(
                ui,
                |ui, _| ui.add_space(10.0),
                |ui| ui.add_space(30.0),
            );
            result = (shown.body.is_some(), shown.response.rect.height());
        });
        result
    }

    #[test]
    fn closed_content_is_not_shown() {
        let (shown, height) = show(false);
        assert!(!shown);
        assert_eq!(height, 10.0);
    }

    #[test]
    fn open_content_follows_the_header() {
        let (shown, height) = show(true);
        assert!(shown);
        assert_eq!(height, 40.0);
    }

    #[test]
    fn a_row_header_spans_the_width() {
        let mut rect = Rect::NOTHING;
        crate::test_ui(|ui| {
            ui.set_width(200.0);
            rect = Disclosure::new("Details").show(ui, |_| {}).header.rect;
        });
        assert_eq!(rect.size(), vec2(200.0, 28.0));
    }

    /// Records the sizes it is asked to paint.
    struct Recorder(std::sync::Mutex<Vec<Size>>);

    impl DisclosureStyle for &'static Recorder {
        fn paint(&self, _: &Ui, disclosure: &DisclosureConfiguration<'_>) {
            self.0.lock().unwrap().push(disclosure.size);
        }
    }

    #[test]
    fn the_style_and_size_around_a_disclosure_reach_it_and_its_own_win() {
        static AROUND: Recorder = Recorder(std::sync::Mutex::new(Vec::new()));
        static OWN: Recorder = Recorder(std::sync::Mutex::new(Vec::new()));
        let own: &'static Recorder = &OWN;
        crate::test_ui(|ui| {
            ui.control_size(Size::Small, |ui| {
                ui.disclosure_style(&AROUND, |ui| {
                    Disclosure::new("Around").show(ui, |_| {});
                    Disclosure::new("Mine")
                        .style(&own)
                        .size(Size::Large)
                        .show(ui, |_| {});
                    DisclosureGroup::new("group").show(ui, |group| {
                        group.add("Grouped", |_| {});
                    });
                });
            });
        });
        assert_eq!(*AROUND.0.lock().unwrap(), vec![Size::Small, Size::Small]);
        assert_eq!(*OWN.0.lock().unwrap(), vec![Size::Large]);
    }
}
