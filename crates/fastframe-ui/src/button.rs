//! Buttons in gpui-kit's variants and sizes.

use egui::{
    Color32, CornerRadius, Image, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, WidgetText,
};

use crate::color::with_opacity;
use crate::{Size, Theme, paint, theme};

/// A button's colour scheme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonVariant {
    /// Outlined, on the background. The default.
    #[default]
    Default,
    /// The theme's primary colour, for the main action.
    Primary,
    /// A quiet filled button.
    Secondary,
    /// A destructive action, tinted red.
    Danger,
    /// Tinted with the warning colour.
    Warning,
    /// Tinted with the success colour.
    Success,
    /// Tinted with the info colour.
    Info,
    /// No fill until hovered.
    Ghost,
    /// Drawn as an underlined link.
    Link,
    /// Plain text that dims when pressed.
    Text,
}

/// How round a button's corners are, from the theme's radius.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Rounded {
    /// Square corners.
    None,
    /// Half the theme's radius.
    Small,
    /// The theme's radius. The default.
    #[default]
    Medium,
    /// Twice the theme's radius.
    Large,
    /// Fully round: a pill, or a circle for an icon-only button.
    Full,
    /// This many points.
    Points(f32),
}

/// A clickable button with a label, an icon, or both.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Button, ButtonVariant, Size};
///
/// if ui.add(Button::primary("Save")).clicked() {}
/// ui.add(Button::new("Delete").variant(ButtonVariant::Danger).size(Size::Small));
/// ui.add(Button::new("Archive").outline());
/// ui.add(Button::new("Syncing").loading(true));
/// # }
/// ```
#[must_use = "add it with `ui.add(button)`"]
pub struct Button<'a> {
    label: Option<WidgetText>,
    icon: Option<Image<'a>>,
    variant: ButtonVariant,
    outline: bool,
    size: Size,
    rounded: Rounded,
    selected: bool,
    disabled: bool,
    loading: bool,
    compact: bool,
    min_width: f32,
    corners: Corners,
    edges: Edges,
    glyph: Option<Glyph>,
}

/// Which corners of a button are rounded, for a button inside a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Corners {
    pub(crate) top_left: bool,
    pub(crate) top_right: bool,
    pub(crate) bottom_left: bool,
    pub(crate) bottom_right: bool,
}

impl Corners {
    pub(crate) const ALL: Self = Self {
        top_left: true,
        top_right: true,
        bottom_left: true,
        bottom_right: true,
    };

    fn radius(self, radius: f32) -> CornerRadius {
        let r = |on: bool| if on { radius } else { 0.0 };
        CornerRadius {
            nw: r(self.top_left).round() as u8,
            ne: r(self.top_right).round() as u8,
            sw: r(self.bottom_left).round() as u8,
            se: r(self.bottom_right).round() as u8,
        }
    }
}

/// Which edges of a bordered button draw their border, so buttons in a
/// group share one line between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Edges {
    pub(crate) left: bool,
    pub(crate) top: bool,
    pub(crate) right: bool,
    pub(crate) bottom: bool,
}

impl Edges {
    pub(crate) const ALL: Self = Self {
        left: true,
        top: true,
        right: true,
        bottom: true,
    };
}

/// An icon drawn with the painter into a square, in the given colour.
pub(crate) type GlyphFn = fn(&egui::Painter, Rect, Color32);

/// A painted icon in place of an image, before or after the label.
#[derive(Clone, Copy)]
struct Glyph {
    paint: GlyphFn,
    trailing: bool,
}

impl<'a> Button<'a> {
    /// A default (outlined) button with a label.
    pub fn new(label: impl Into<WidgetText>) -> Self {
        Self {
            label: Some(label.into()),
            ..Self::empty()
        }
    }

    /// A primary button with a label.
    pub fn primary(label: impl Into<WidgetText>) -> Self {
        Self::new(label).variant(ButtonVariant::Primary)
    }

    /// A ghost button with a label.
    pub fn ghost(label: impl Into<WidgetText>) -> Self {
        Self::new(label).variant(ButtonVariant::Ghost)
    }

    /// A square button showing only an icon. Give it a
    /// [`Response::on_hover_text`] so it has a name.
    pub fn icon_only(icon: impl Into<Image<'a>>) -> Self {
        Self {
            icon: Some(icon.into()),
            ..Self::empty()
        }
    }

    /// A square button showing only a painted icon.
    pub(crate) fn glyph_only(paint: GlyphFn) -> Self {
        Self {
            glyph: Some(Glyph {
                paint,
                trailing: false,
            }),
            ..Self::empty()
        }
    }

    fn empty() -> Self {
        Self {
            label: None,
            icon: None,
            variant: ButtonVariant::Default,
            outline: false,
            size: Size::Medium,
            rounded: Rounded::Medium,
            selected: false,
            disabled: false,
            loading: false,
            compact: false,
            min_width: 0.0,
            corners: Corners::ALL,
            edges: Edges::ALL,
            glyph: None,
        }
    }

    /// The colour scheme.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Draws the variant as an outline with a faint tint instead of a fill.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }

    /// The size.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// Shorthand for [`Size::XSmall`].
    pub fn xsmall(self) -> Self {
        self.size(Size::XSmall)
    }

    /// Shorthand for [`Size::Large`].
    pub fn large(self) -> Self {
        self.size(Size::Large)
    }

    /// How round the corners are.
    pub fn rounded(mut self, rounded: Rounded) -> Self {
        self.rounded = rounded;
        self
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Draws the button pressed in, for a toggle or the current choice.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Greys the button out and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows a spinner, dims the button and ignores clicks while `true`.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Tighter padding, for toolbars.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// At least this wide, in points.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// Rounds only these corners, for a button inside a group.
    pub(crate) fn corners(mut self, corners: Corners) -> Self {
        self.corners = corners;
        self
    }

    /// Borders only these edges, for a button inside a group.
    pub(crate) fn edges(mut self, edges: Edges) -> Self {
        self.edges = edges;
        self
    }

    /// A painted icon instead of an image: before the label, or after it
    /// when `trailing`.
    pub(crate) fn glyph(mut self, paint: GlyphFn, trailing: bool) -> Self {
        self.glyph = Some(Glyph { paint, trailing });
        self
    }

    /// Whether the button has the default variant, not outlined, so a
    /// toolbar may give it its own quiet treatment.
    pub(crate) fn has_default_variant(&self) -> bool {
        self.variant == ButtonVariant::Default && !self.outline
    }

    /// The colour scheme, size and outline, for a control built from this
    /// button that matches it.
    pub(crate) fn style_parts(&self) -> (ButtonVariant, Size, bool) {
        (self.variant, self.size, self.outline)
    }

    /// The width and height the button takes, before any `min_width` a
    /// group adds.
    pub(crate) fn desired_size(&self, ui: &Ui) -> Vec2 {
        let font = egui::FontId::proportional(self.size.text_size());
        let width = self.label.as_ref().map(|label| {
            label
                .clone()
                .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, font)
                .size()
                .x
        });
        Vec2::new(self.layout(width).width, self.size.height())
    }

    fn layout(&self, text_width: Option<f32>) -> ButtonLayout {
        let size = self.size;
        let has_label = text_width.is_some();
        let has_icon = self.icon.is_some() || self.glyph.is_some() || self.loading;
        let padding = if !has_label {
            0.0
        } else if self.compact {
            size.padding() * 0.75
        } else {
            size.padding()
        };
        let gap = if size == Size::XSmall { 4.0 } else { 6.0 };
        let no_padding = matches!(self.variant, ButtonVariant::Link | ButtonVariant::Text);
        let padding = if no_padding { 0.0 } else { padding };
        let icon_size = size.icon_size();
        let content_width = text_width.unwrap_or(0.0)
            + if has_icon { icon_size } else { 0.0 }
            + if has_icon && has_label { gap } else { 0.0 };
        let width = if has_label {
            (content_width + 2.0 * padding).max(self.min_width)
        } else {
            size.height().max(self.min_width)
        };
        ButtonLayout {
            width,
            content_width,
            gap,
            has_icon,
        }
    }
}

/// Where a button's content goes.
struct ButtonLayout {
    width: f32,
    content_width: f32,
    gap: f32,
    has_icon: bool,
}

/// The colours a button draws with in one state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) foreground: Color32,
    pub(crate) underline: bool,
}

/// A button's state, as gpui-kit styles it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Normal,
    Hovered,
    Active,
    Selected,
    Disabled,
}

/// The colours of `variant` in `state`, following gpui-kit's
/// `ButtonVariant` styles.
pub(crate) fn look(theme: &Theme, variant: ButtonVariant, outline: bool, state: State) -> Look {
    use ButtonVariant as V;
    let transparent = Color32::TRANSPARENT;
    let fills = &theme.button;
    let fill = match variant {
        V::Default => Some(fills.default),
        V::Primary => Some(fills.primary),
        V::Secondary => Some(fills.secondary),
        V::Danger => Some(fills.danger),
        V::Warning => Some(fills.warning),
        V::Success => Some(fills.success),
        V::Info => Some(fills.info),
        V::Ghost | V::Link | V::Text => None,
    };
    // The status colour an outlined button tints itself with.
    let status = match variant {
        V::Primary => Some(theme.primary),
        V::Secondary => Some(theme.secondary),
        V::Danger => Some(theme.danger),
        V::Warning => Some(theme.warning),
        V::Success => Some(theme.success),
        V::Info => Some(theme.info),
        V::Default | V::Ghost | V::Link | V::Text => None,
    };
    let outline_background = |state: State| match (variant, status) {
        (V::Default, _) => match state {
            State::Hovered => fills.default.hover,
            State::Active | State::Selected => fills.default.active,
            _ => transparent,
        },
        (_, Some(status)) => match state {
            State::Hovered => with_opacity(status.hover, 0.2),
            State::Active | State::Selected => with_opacity(status.active, 0.4),
            _ => with_opacity(status.background, 0.1),
        },
        _ => transparent,
    };
    let text = match variant {
        V::Default => fills.default.foreground,
        V::Primary if outline => theme.primary.background,
        V::Secondary if outline => theme.secondary.foreground,
        V::Danger if outline => theme.danger.background,
        V::Warning if outline => theme.warning.background,
        V::Success if outline => theme.success.background,
        V::Info if outline => theme.info.background,
        V::Primary | V::Secondary | V::Danger | V::Warning | V::Success | V::Info => {
            fill.map_or(theme.foreground, |fill| fill.foreground)
        }
        V::Ghost => theme.secondary.foreground,
        V::Link => theme.link,
        V::Text => with_opacity(theme.foreground, 0.9),
    };
    let border = match variant {
        V::Default => theme.input,
        V::Secondary => theme.border,
        V::Primary => theme.primary.background,
        V::Danger | V::Warning | V::Success | V::Info => {
            let status = status.map_or(transparent, |status| status.background);
            if outline {
                with_opacity(status, 0.4)
            } else {
                fill.map_or(transparent, |fill| fill.background)
            }
        }
        V::Ghost | V::Link | V::Text => transparent,
    };
    let underline = variant == V::Link;

    match state {
        State::Normal => Look {
            background: if outline {
                outline_background(State::Normal)
            } else {
                fill.map_or(transparent, |fill| fill.background)
            },
            border,
            foreground: text,
            underline,
        },
        State::Hovered => Look {
            background: if outline && fill.is_some() {
                outline_background(State::Hovered)
            } else {
                match variant {
                    V::Ghost => {
                        if theme.dark {
                            with_opacity(theme.accent, 0.5)
                        } else {
                            theme.accent
                        }
                    }
                    V::Link | V::Text => transparent,
                    _ => fill.map_or(transparent, |fill| fill.hover),
                }
            },
            border,
            foreground: match variant {
                V::Link => theme.link_hover,
                V::Text => theme.foreground,
                V::Ghost => theme.accent_foreground,
                _ => text,
            },
            underline,
        },
        State::Active => Look {
            background: if outline && fill.is_some() {
                outline_background(State::Active)
            } else {
                match variant {
                    V::Ghost => fills.default.active,
                    V::Link | V::Text => transparent,
                    _ => fill.map_or(transparent, |fill| fill.active),
                }
            },
            border,
            foreground: match variant {
                V::Link => theme.link_active,
                V::Text => with_opacity(theme.foreground, 0.7),
                _ => text,
            },
            underline,
        },
        State::Selected => {
            if outline {
                let active = look(theme, variant, true, State::Active);
                Look {
                    foreground: text,
                    ..active
                }
            } else {
                Look {
                    background: match variant {
                        V::Ghost => theme.secondary.active,
                        V::Link | V::Text => transparent,
                        _ => fill.map_or(transparent, |fill| fill.active),
                    },
                    border,
                    foreground: match variant {
                        V::Link => theme.link_active,
                        V::Text => with_opacity(theme.foreground, 0.7),
                        _ => look(theme, variant, false, State::Normal).foreground,
                    },
                    underline,
                }
            }
        }
        State::Disabled => {
            let foreground = with_opacity(theme.muted_foreground, 0.5);
            let (background, border) = if outline {
                (
                    with_opacity(outline_background(State::Normal), 0.5),
                    with_opacity(border, 0.5),
                )
            } else {
                match variant {
                    V::Default => (
                        with_opacity(fills.default.background, 0.5),
                        with_opacity(theme.input, 0.5),
                    ),
                    V::Secondary => (fills.secondary.background, fills.secondary.background),
                    V::Ghost | V::Link | V::Text => (transparent, transparent),
                    _ => {
                        let base = fill.map_or(transparent, |fill| fill.background);
                        (with_opacity(base, 0.15), with_opacity(base, 0.15))
                    }
                }
            };
            Look {
                background,
                border,
                foreground,
                underline,
            }
        }
    }
}

fn corner_radius(theme: &Theme, rounded: Rounded, height: f32) -> f32 {
    match rounded {
        Rounded::None => 0.0,
        Rounded::Small => theme.radius * 0.5,
        Rounded::Medium => theme.radius,
        Rounded::Large => theme.radius * 2.0,
        Rounded::Full => height / 2.0,
        Rounded::Points(points) => points,
    }
}

impl egui::Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let size = self.size;
        let height = size.height();
        let font = egui::FontId::proportional(size.text_size());
        let icon_size = Vec2::splat(size.icon_size());
        let has_label = self.label.is_some();

        let galley = self.label.as_ref().map(|label| {
            label.clone().into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                font.clone(),
            )
        });
        let ButtonLayout {
            width,
            content_width,
            gap,
            has_icon,
        } = self.layout(galley.as_ref().map(|galley| galley.size().x));
        let enabled = ui.is_enabled() && !self.disabled;
        let interactive = enabled && !self.loading;
        let sense = if interactive {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);

        let label_text = self.label.as_ref().map(|label| label.text().to_owned());
        response.widget_info(|| {
            let mut info =
                WidgetInfo::labeled(Role::Button, enabled, label_text.as_deref().unwrap_or(""));
            info.selected = self.selected.then_some(true);
            info
        });

        if !ui.is_rect_visible(rect) {
            return response;
        }

        let state = if !enabled {
            State::Disabled
        } else if self.selected {
            State::Selected
        } else if self.loading {
            State::Normal
        } else if response.is_pointer_button_down_on() {
            State::Active
        } else if response.hovered() {
            State::Hovered
        } else {
            State::Normal
        };
        let mut look = look(&theme, self.variant, self.outline, state);
        if self.loading {
            look = Look {
                background: with_opacity(look.background, 0.6),
                border: with_opacity(look.border, 0.6),
                foreground: with_opacity(look.foreground, 0.6),
                ..look
            };
        }
        let radius = corner_radius(&theme, self.rounded, height);
        let painter = ui.painter_at(rect.expand(4.0));
        let bordered = self.variant == ButtonVariant::Default || self.outline;
        let corner_radius = self.corners.radius(radius);
        if self.edges == Edges::ALL {
            painter.rect(
                rect,
                corner_radius,
                look.background,
                if bordered {
                    Stroke::new(1.0, look.border)
                } else {
                    Stroke::NONE
                },
                StrokeKind::Inside,
            );
        } else {
            painter.rect_filled(rect, corner_radius, look.background);
            if bordered {
                // Push the missing edges out of the clip, so the drawn ones
                // keep their rounded corners.
                let edges = self.edges;
                let outset = |on: bool| if on { 0.0 } else { 2.0 };
                let stroke_rect = Rect::from_min_max(
                    rect.min - Vec2::new(outset(edges.left), outset(edges.top)),
                    rect.max + Vec2::new(outset(edges.right), outset(edges.bottom)),
                );
                painter
                    .with_clip_rect(rect.intersect(painter.clip_rect()))
                    .rect_stroke(
                        stroke_rect,
                        corner_radius,
                        Stroke::new(1.0, look.border),
                        StrokeKind::Inside,
                    );
            }
        }
        if response.has_focus() {
            paint::focus_ring(&painter, rect, radius, &theme);
        }

        let mut x = rect.center().x - content_width / 2.0;
        if has_icon {
            let icon_rect = Rect::from_min_size(
                egui::pos2(x, rect.center().y - icon_size.y / 2.0),
                icon_size,
            );
            let trailing =
                has_label && !self.loading && self.glyph.is_some_and(|glyph| glyph.trailing);
            if trailing {
                let text_width = galley.as_ref().map_or(0.0, |galley| galley.size().x);
                let icon_rect = icon_rect.translate(Vec2::new(text_width + gap, 0.0));
                if let Some(glyph) = self.glyph {
                    (glyph.paint)(&painter, icon_rect, look.foreground);
                }
            } else {
                if self.loading {
                    paint::spinner(ui, &painter, icon_rect, look.foreground);
                } else if let Some(icon) = self.icon {
                    icon.tint(look.foreground).paint_at(ui, icon_rect);
                } else if let Some(glyph) = self.glyph {
                    (glyph.paint)(&painter, icon_rect, look.foreground);
                }
                x += icon_size.x + if has_label { gap } else { 0.0 };
            }
        }
        if let Some(galley) = galley {
            let position = egui::pos2(
                x,
                crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
            );
            let text_rect = Rect::from_min_size(position, galley.size());
            painter.galley_with_override_text_color(position, galley, look.foreground);
            if look.underline {
                let y = text_rect.bottom() - 1.0;
                painter.hline(text_rect.x_range(), y, Stroke::new(1.0, look.foreground));
            }
        }

        if interactive && matches!(self.variant, ButtonVariant::Link | ButtonVariant::Text) {
            response
                .clone()
                .on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_primary_button_uses_the_primary_fill() {
        let theme = Theme::light();
        let normal = look(&theme, ButtonVariant::Primary, false, State::Normal);
        assert_eq!(normal.background, theme.button.primary.background);
        assert_eq!(normal.foreground, theme.button.primary.foreground);
        let hovered = look(&theme, ButtonVariant::Primary, false, State::Hovered);
        assert_eq!(hovered.background, theme.button.primary.hover);
        let active = look(&theme, ButtonVariant::Primary, false, State::Active);
        assert_eq!(active.background, theme.button.primary.active);
    }

    #[test]
    fn an_outlined_status_button_tints_faintly() {
        let theme = Theme::light();
        let normal = look(&theme, ButtonVariant::Danger, true, State::Normal);
        assert_eq!(
            normal.background,
            with_opacity(theme.danger.background, 0.1)
        );
        assert_eq!(normal.border, with_opacity(theme.danger.background, 0.4));
        assert_eq!(normal.foreground, theme.danger.background);
    }

    #[test]
    fn a_ghost_button_fills_only_when_hovered() {
        let light = Theme::light();
        assert_eq!(
            look(&light, ButtonVariant::Ghost, false, State::Normal).background,
            Color32::TRANSPARENT
        );
        assert_eq!(
            look(&light, ButtonVariant::Ghost, false, State::Hovered).background,
            light.accent
        );
        let dark = Theme::dark();
        assert_eq!(
            look(&dark, ButtonVariant::Ghost, false, State::Hovered).background,
            with_opacity(dark.accent, 0.5)
        );
    }

    #[test]
    fn a_disabled_button_greys_its_text() {
        let theme = Theme::dark();
        for variant in [
            ButtonVariant::Default,
            ButtonVariant::Primary,
            ButtonVariant::Ghost,
        ] {
            let disabled = look(&theme, variant, false, State::Disabled);
            assert_eq!(
                disabled.foreground,
                with_opacity(theme.muted_foreground, 0.5)
            );
        }
    }

    #[test]
    fn only_links_underline() {
        let theme = Theme::light();
        assert!(look(&theme, ButtonVariant::Link, false, State::Normal).underline);
        assert!(!look(&theme, ButtonVariant::Text, false, State::Normal).underline);
    }

    #[test]
    fn corner_radius_follows_the_theme() {
        let theme = Theme::light();
        assert_eq!(corner_radius(&theme, Rounded::Medium, 32.0), theme.radius);
        assert_eq!(corner_radius(&theme, Rounded::Full, 32.0), 16.0);
        assert_eq!(corner_radius(&theme, Rounded::None, 32.0), 0.0);
    }

    #[test]
    fn a_button_is_as_tall_as_its_size() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            for size in [Size::XSmall, Size::Small, Size::Medium] {
                heights.push(ui.add(Button::new("Save").size(size)).rect.height());
            }
        });
        assert_eq!(heights, vec![20.0, 24.0, 32.0]);
    }
}
