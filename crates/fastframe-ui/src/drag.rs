//! Drag and drop, drawn by a style: the ghost that rides the pointer while
//! something is dragged, and the highlight on the places it can be
//! dropped, as SwiftUI's `.draggable(_:)` and `.dropDestination(for:)`.
//!
//! The modifiers that start a drag and take a drop are on
//! [`ResponseExt`](crate::ResponseExt); a [`DragStyle`] decides how the
//! ghost and the highlight look. The built-in styles in [`drag_styles`]
//! draw the looks of Spotifast, TonePush, ZapFast and Solco; set one for a
//! part of the window with [`UiExt::drag_style`](crate::UiExt::drag_style).

use std::sync::Arc;

use egui::{Color32, Frame, Id, Painter, Rect, Response, Shadow, Stroke, Ui, Vec2, vec2};

use crate::{Tokens, environment, tokens};

/// Draws the ghost of a drag and the highlight on its drop targets.
///
/// The ghost is the dragged thing's preview, drawn in the style's
/// [`ghost_frame`](DragStyle::ghost_frame) beside the pointer. The
/// highlight is drawn over a drop target while something it takes is
/// being dragged, brighter while the pointer is over it.
///
/// ```
/// use egui::{Frame, Stroke, StrokeKind};
/// use fastframe_ui::{DragStyle, DropConfiguration, Tokens};
///
/// /// A plain card for the ghost, and a ring on the target under the pointer.
/// struct Ring;
///
/// impl DragStyle for Ring {
///     fn ghost_frame(&self, theme: &Tokens) -> Frame {
///         Frame::new()
///             .fill(theme.popover)
///             .corner_radius(theme.shape.radius)
///             .inner_margin(8)
///     }
///
///     fn paint_drop(&self, ui: &egui::Ui, target: &DropConfiguration) {
///         if target.state.hovered && !target.state.refused {
///             let theme = fastframe_ui::tokens(ui.ctx());
///             target.painter().rect_stroke(
///                 target.rect,
///                 theme.shape.radius,
///                 Stroke::new(2.0, theme.ring),
///                 StrokeKind::Inside,
///             );
///         }
///     }
/// }
/// ```
pub trait DragStyle: Send + Sync + std::any::Any {
    /// The frame the ghost's preview is drawn in: its fill, border,
    /// corners, padding and shadow.
    fn ghost_frame(&self, theme: &Tokens) -> Frame;

    /// How opaque the ghost is, from 0 to 1.
    fn ghost_opacity(&self) -> f32 {
        0.9
    }

    /// Where the ghost's top left corner sits from the pointer.
    fn ghost_offset(&self) -> Vec2 {
        vec2(16.0, 6.0)
    }

    /// Paints a drop target's highlight while something it could take is
    /// being dragged.
    fn paint_drop(&self, ui: &Ui, target: &DropConfiguration);
}

/// What a drop target is doing, for its style to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DropState {
    /// The pointer is over it.
    pub hovered: bool,
    /// It does not take what is being dragged, such as a locked slot.
    pub refused: bool,
}

/// Everything a [`DragStyle`] needs to draw one drop target's highlight.
pub struct DropConfiguration {
    /// Where the target is.
    pub rect: Rect,
    /// What it is doing.
    pub state: DropState,
    painter: Painter,
}

impl std::fmt::Debug for DropConfiguration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DropConfiguration").finish_non_exhaustive()
    }
}

impl DropConfiguration {
    /// A target at `rect` doing `state`, drawn with `painter`: for drawing
    /// a style's highlight outside a drag, as a preview.
    #[must_use]
    pub fn new(rect: Rect, state: DropState, painter: Painter) -> Self {
        Self {
            rect,
            state,
            painter,
        }
    }

    /// A painter clipped to where the target shows.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        &self.painter
    }

    /// A dashed border inside the target's edge, `radius` round.
    pub fn paint_dashed(&self, radius: f32, stroke: Stroke, dash: f32, gap: f32) {
        let points = crate::empty::rounded_outline(self.rect.shrink(stroke.width / 2.0), radius);
        self.painter
            .extend(egui::Shape::dashed_line(&points, stroke, dash, gap));
    }
}

/// The built-in drag styles.
pub mod drag_styles {
    use egui::{CornerRadius, Frame, Margin, Stroke, StrokeKind, Ui};

    use super::{DragStyle, DropConfiguration, shadow};
    use crate::Tokens;
    use crate::color::with_opacity;

    /// The default: Spotifast's ghost, a popover card with a soft shadow,
    /// and TonePush's drop target, a faint dashed edge that brightens over
    /// a wash of the primary colour while the pointer is over it.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Standard;

    /// ZapFast's look: the ghost and the target under the pointer both
    /// edged with two points of the primary colour.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Outline;

    /// Solco's look, for rows in a list or tree: a small plain ghost, and
    /// the row under the pointer filled with the list's active colour.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Row;

    impl DragStyle for Standard {
        fn ghost_frame(&self, theme: &Tokens) -> Frame {
            Frame::new()
                .fill(theme.popover)
                .stroke(Stroke::new(1.0, theme.border))
                .corner_radius(CornerRadius::from(theme.shape.radius_lg))
                .inner_margin(Margin::symmetric(10, 6))
                .shadow(shadow(theme, 4, 16, 60))
        }

        fn paint_drop(&self, ui: &Ui, target: &DropConfiguration) {
            let theme = crate::tokens(ui.ctx());
            let accent = theme.primary.background;
            if target.state.refused {
                return;
            }
            let radius = theme.shape.radius_lg;
            let alpha = if target.state.hovered {
                target
                    .painter()
                    .rect_filled(target.rect, radius, with_opacity(accent, 0.08));
                1.0
            } else {
                0.5
            };
            target.paint_dashed(
                radius,
                Stroke::new(1.5, with_opacity(accent, alpha)),
                5.0,
                4.0,
            );
        }
    }

    impl DragStyle for Outline {
        fn ghost_frame(&self, theme: &Tokens) -> Frame {
            Frame::new()
                .fill(theme.popover)
                .stroke(Stroke::new(2.0, theme.primary.background))
                .corner_radius(CornerRadius::from(theme.shape.radius_lg + 4.0))
                .inner_margin(Margin::symmetric(14, 8))
        }

        fn ghost_opacity(&self) -> f32 {
            1.0
        }

        fn paint_drop(&self, ui: &Ui, target: &DropConfiguration) {
            let theme = crate::tokens(ui.ctx());
            if target.state.refused {
                return;
            }
            let (width, color) = if target.state.hovered {
                (2.0, theme.primary.background)
            } else {
                (1.0, with_opacity(theme.primary.background, 0.4))
            };
            target.painter().rect_stroke(
                target.rect,
                CornerRadius::from(theme.shape.radius_lg + 4.0),
                Stroke::new(width, color),
                StrokeKind::Inside,
            );
        }
    }

    impl DragStyle for Row {
        fn ghost_frame(&self, theme: &Tokens) -> Frame {
            Frame::new()
                .fill(theme.popover)
                .stroke(Stroke::new(1.0, theme.border))
                .corner_radius(CornerRadius::from(theme.shape.radius / 2.0))
                .inner_margin(Margin::symmetric(8, 4))
                .shadow(shadow(theme, 2, 8, 40))
        }

        fn ghost_offset(&self) -> egui::Vec2 {
            egui::vec2(12.0, 8.0)
        }

        fn paint_drop(&self, ui: &Ui, target: &DropConfiguration) {
            let theme = crate::tokens(ui.ctx());
            if target.state.hovered && !target.state.refused {
                let radius = CornerRadius::from(theme.shape.radius / 2.0);
                target
                    .painter()
                    .rect_filled(target.rect, radius, theme.list.active);
                target.painter().rect_stroke(
                    target.rect,
                    radius,
                    Stroke::new(1.0, theme.list.active_border),
                    StrokeKind::Inside,
                );
            }
        }
    }
}

/// A floating surface's shadow, when the look draws shadows.
fn shadow(theme: &Tokens, offset: i8, blur: u8, alpha: u8) -> Shadow {
    if theme.shape.elevation.casts_shadows() {
        Shadow {
            offset: [0, offset],
            blur,
            spread: 0,
            color: Color32::from_black_alpha(if theme.dark { alpha + 30 } else { alpha / 2 }),
        }
    } else {
        Shadow::NONE
    }
}

crate::environment::style_key!(
    /// The key of the [`DragStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    DragStyleKey,
    DragStyle,
    "fastframe-ui-env-drag-style"
);

/// Sets `style` for every drag and drop target `add_contents` draws.
pub(crate) fn with_style<R>(
    ui: &mut Ui,
    style: Arc<dyn DragStyle>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    environment::with::<DragStyleKey, R>(ui, style, add_contents)
}

/// Runs `f` with the drag style set around this point, or the default.
fn with_resolved<R>(ctx: &egui::Context, f: impl FnOnce(&dyn DragStyle) -> R) -> R {
    f(&*environment::style::<DragStyleKey>(
        ctx,
        None,
        &drag_styles::Standard,
    ))
}

/// The ghost of a drag drawn in place, as it would ride the pointer: for
/// a preview, or to show what a drag will look like.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::DragGhost;
///
/// DragGhost::new().show(ui, |ui| {
///     ui.label("Glass Lead + 2 more");
/// });
/// # }
/// ```
#[must_use = "show it with `ghost.show(ui, |ui| ...)`"]
#[derive(Default)]
pub struct DragGhost<'a> {
    style: Option<&'a (dyn DragStyle + 'static)>,
}

impl<'a> std::fmt::Debug for DragGhost<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DragGhost").finish_non_exhaustive()
    }
}

impl<'a> DragGhost<'a> {
    /// A ghost in the style set around it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Draws it in `style` instead of the one set around it.
    pub fn style(mut self, style: &'a (dyn DragStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// Draws the ghost around what `add` draws, and no frame at all when
    /// `add` paints nothing.
    pub fn show(self, ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> Response {
        let style =
            environment::style::<DragStyleKey>(ui.ctx(), self.style, &drag_styles::Standard);
        ghost(ui, &*style, add)
    }
}

/// Draws `add` in the ghost's frame; with no frame when it painted
/// nothing, as an app that draws its own ghost elsewhere leaves it.
fn ghost(ui: &mut Ui, style: &dyn DragStyle, add: impl FnOnce(&mut Ui)) -> Response {
    let theme = tokens(ui.ctx());
    ui.scope(|ui| {
        ui.set_opacity(style.ghost_opacity());
        ui.visuals_mut().override_text_color = Some(theme.popover_foreground);
        let mut prepared = style.ghost_frame(&theme).begin(ui);
        let layer = prepared.content_ui.layer_id();
        let shapes = |ui: &Ui| {
            ui.ctx()
                .graphics(|graphics| graphics.get(layer).map_or(0, |list| list.next_idx().0))
        };
        let before = shapes(ui);
        add(&mut prepared.content_ui);
        if shapes(ui) == before {
            prepared.allocate_space(ui)
        } else {
            prepared.end(ui)
        }
    })
    .inner
}

/// Draws the ghost beside the pointer, on the tooltip layer, around what
/// `add` draws.
pub(crate) fn ghost_at_pointer(ctx: &egui::Context, width: Option<f32>, add: impl FnOnce(&mut Ui)) {
    let Some(pointer) = ctx.pointer_latest_pos() else {
        return;
    };
    with_resolved(ctx, |style| {
        egui::Area::new(Id::unique("fastframe-drag-ghost"))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .fixed_pos(pointer + style.ghost_offset())
            .show(ctx, |ui| {
                ghost(ui, style, |ui| {
                    if let Some(width) = width {
                        ui.set_width(width);
                    }
                    add(ui);
                });
            });
    });
}

/// Draws the drop highlight of a target at `rect`.
pub(crate) fn paint_drop(ui: &Ui, rect: Rect, state: DropState) {
    let target = DropConfiguration::new(rect, state, ui.painter().clone());
    with_resolved(ui.ctx(), |style| style.paint_drop(ui, &target));
}

/// The gap between rows a dragged row would land in.
pub(crate) const PARTING: f32 = 4.0;

/// How long rows take to part, in seconds.
pub(crate) const PARTING_SECONDS: f32 = 0.12;

/// The line marking where a dragged row would land.
pub(crate) fn paint_drop_line(painter: &Painter, theme: &Tokens, rect: Rect, y: f32) {
    painter.hline(
        rect.x_range().shrink(8.0),
        y,
        Stroke::new(2.0, theme.primary.background),
    );
}
