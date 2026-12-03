//! Sheets: a modal panel that slides in from an edge of the window, as
//! gpui-kit's `Sheet`.

use egui::{
    Align, Context, CornerRadius, Id, Layout, Rect, Response, Role, Sense, Stroke, Ui, UiBuilder,
    Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::alert::icons;
use crate::dialog::{ModalOptions, ModalPass, move_focus_in, show_modal, surface_shadow};
use crate::{Button, Tokens, tokens};

/// How far a sheet travels as it slides in, in points (gpui-kit's 100).
const SLIDE: f32 = 100.0;

/// The edge a sheet slides in from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SheetPlacement {
    /// From the left, full height.
    Left,
    /// From the right, full height. The default.
    #[default]
    Right,
    /// From the top, full width.
    Top,
    /// From the bottom, full width.
    Bottom,
}

impl SheetPlacement {
    /// Whether the sheet runs along a side (its size is a width).
    fn is_horizontal(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// A modal panel along one edge of the window, as gpui-kit's `Sheet`: a
/// title row with a close button, a scrolling body and an optional
/// footer, over the theme's overlay scrim.
///
/// It behaves as a [`Dialog`](crate::Dialog) does: it shows while `open`,
/// sets it to `false` when it closes itself (Escape, a click outside, its
/// close button, or [`Ui::close`] from a widget inside), keeps Tab inside
/// while open, moves focus in when opened from the keyboard and gives it
/// back to the opener on closing.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, open: &mut bool) {
/// use fastframe_ui::{Button, Sheet, SheetPlacement};
///
/// if ui.add(Button::new("Filters")).clicked() {
///     *open = true;
/// }
/// Sheet::new("filters")
///     .title("Filters")
///     .placement(SheetPlacement::Right)
///     .footer(|ui| {
///         if ui.add(Button::primary("Apply")).clicked() {
///             ui.close();
///         }
///     })
///     .show(ui.ctx(), open, |ui| {
///         ui.label("Only unread");
///     });
/// # }
/// ```
#[must_use = "show it with `sheet.show(ctx, &mut open, |ui| ...)`"]
pub struct Sheet<'a> {
    id: Id,
    placement: SheetPlacement,
    size: f32,
    title: Option<WidgetText>,
    footer: Option<SheetFooter<'a>>,
    overlay: bool,
    overlay_closable: bool,
    keyboard: bool,
    margin_top: f32,
}

impl<'a> std::fmt::Debug for Sheet<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sheet").finish_non_exhaustive()
    }
}

/// A sheet's footer, drawn once.
type SheetFooter<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// What [`Sheet::show`] returns.
#[derive(Debug)]
pub struct SheetResponse<R> {
    /// What the body returned, while the sheet is shown.
    pub inner: Option<R>,
    /// The sheet's surface, while it is shown.
    pub response: Option<Response>,
    /// Whether the sheet closed itself this frame.
    pub closed: bool,
}

impl<'a> Sheet<'a> {
    /// A sheet with an id unique among the window's overlays.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id: Id::unique(id_salt),
            placement: SheetPlacement::Right,
            size: 350.0,
            title: None,
            footer: None,
            overlay: true,
            overlay_closable: true,
            keyboard: true,
            margin_top: 0.0,
        }
    }

    /// The edge it slides in from, the right by default.
    pub fn placement(mut self, placement: SheetPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Its width (from the left or right) or height (from the top or
    /// bottom), in points, 350 by default.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// The title, in semibold text beside the close button.
    pub fn title(mut self, title: impl Into<WidgetText>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The footer, laid out left to right below the body.
    pub fn footer(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.footer = Some(Box::new(add));
        self
    }

    /// Whether to dim the window behind (dimmed by default). Without the
    /// scrim a click outside does not close it.
    pub fn overlay(mut self, overlay: bool) -> Self {
        self.overlay = overlay;
        self
    }

    /// Whether a click on the scrim closes it (it does by default).
    pub fn overlay_closable(mut self, overlay_closable: bool) -> Self {
        self.overlay_closable = overlay_closable;
        self
    }

    /// Whether Escape closes it (it does by default).
    pub fn keyboard(mut self, keyboard: bool) -> Self {
        self.keyboard = keyboard;
        self
    }

    /// Room left above a side or top sheet, in points, for an app's own
    /// title bar (none by default; gpui-kit leaves its title bar's 34).
    pub fn margin_top(mut self, margin_top: f32) -> Self {
        self.margin_top = margin_top;
        self
    }

    /// Shows the sheet while `open`, with `add_body` drawing its body,
    /// which scrolls. Show it every frame with a flag the app keeps, or
    /// only while the app holds what it shows: it slides in either way,
    /// and leaves at once, as gpui-kit's does.
    pub fn show<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> SheetResponse<R> {
        let theme = tokens(ctx);
        let options = ModalOptions {
            keyboard: self.keyboard,
            backdrop_closes: self.overlay && self.overlay_closable,
            scrim: self.overlay,
            // Quick, gpui-kit's 150 ms.
            enter_time: theme.shape.motion.seconds(crate::Speed::Quick),
            // gpui-kit closes a sheet at once.
            exit_time: 0.0,
            easing: egui::emath::easing::linear,
        };
        let id = self.id;
        let output = show_modal(ctx, id, open, &options, |ui, pass| {
            self.surface(ui, pass, &theme, add_body)
        });
        match output {
            Some(output) => SheetResponse {
                inner: Some(output.inner.0),
                response: Some(output.inner.1),
                closed: output.closed,
            },
            None => SheetResponse {
                inner: None,
                response: None,
                closed: false,
            },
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
        let rect = sheet_rect(
            pass.screen,
            self.placement,
            self.size,
            self.margin_top,
            pass.eased,
        );
        let painter = ui.painter().clone();
        let metrics = theme.shape.metrics.sheet;
        let pad = metrics.padding;
        // Round only the corners away from the edge the sheet comes from.
        let radius = metrics.radius.resolve(theme, 0.0).clamp(0.0, 255.0) as u8;
        let corners = match self.placement {
            SheetPlacement::Left => CornerRadius {
                ne: radius,
                se: radius,
                ..CornerRadius::ZERO
            },
            SheetPlacement::Right => CornerRadius {
                nw: radius,
                sw: radius,
                ..CornerRadius::ZERO
            },
            SheetPlacement::Top => CornerRadius {
                sw: radius,
                se: radius,
                ..CornerRadius::ZERO
            },
            SheetPlacement::Bottom => CornerRadius {
                nw: radius,
                ne: radius,
                ..CornerRadius::ZERO
            },
        };
        painter.add(surface_shadow(theme).as_shape(rect, corners));
        painter.rect_filled(rect, corners, theme.background);
        let stroke = Stroke::new(1.0, theme.border);
        match self.placement {
            SheetPlacement::Left => painter.vline(rect.right() - 0.5, rect.y_range(), stroke),
            SheetPlacement::Right => painter.vline(rect.left() + 0.5, rect.y_range(), stroke),
            SheetPlacement::Top => painter.hline(rect.x_range(), rect.bottom() - 0.5, stroke),
            SheetPlacement::Bottom => painter.hline(rect.x_range(), rect.top() + 0.5, stroke),
        };
        if pass.focus_in {
            move_focus_in(&ctx);
        }
        let id = self.id;
        let title = self.title;
        let footer = self.footer;
        let label = title.as_ref().map(|title| title.text().to_owned());
        let footer_height_id = id.with("footer-height");
        let scope = ui.scope_builder(
            UiBuilder::new()
                .id_salt(id.with("surface"))
                .max_rect(rect)
                .sense(Sense::click())
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                // The title row: 16 points in, 12 from the close button, 8
                // above and below.
                let row = Rect::from_min_size(rect.min, vec2(rect.width(), 40.0));
                ui.allocate_rect(row, Sense::hover());
                if let Some(title) = title {
                    let font = crate::tokens(&ctx).shape.text_styles.title3.font_id(&ctx);
                    let galley = crate::bidi::reorder(title.into_galley(
                        ui,
                        Some(egui::TextWrapMode::Truncate),
                        (row.width() - pad.x - 12.0 - 24.0 - 8.0).max(0.0),
                        font,
                    ));
                    let position = pos2(
                        row.left() + pad.x,
                        crate::paint::text_top(ui.ctx(), row.center().y, &galley).round(),
                    );
                    ui.painter().galley_with_override_text_color(
                        position,
                        galley,
                        theme.foreground,
                    );
                }
                let footer_height = if footer.is_some() {
                    ctx.data(|data| data.get_temp::<f32>(footer_height_id))
                        .unwrap_or(56.0)
                } else {
                    0.0
                };
                let body_height = (rect.height() - 40.0 - footer_height).max(0.0);
                let body_rect = Rect::from_min_size(
                    pos2(rect.left(), row.bottom()),
                    vec2(rect.width(), body_height),
                );
                let inner = ui
                    .scope_builder(
                        UiBuilder::new()
                            .max_rect(body_rect)
                            .layout(Layout::top_down(Align::Min)),
                        |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt(id.with("body"))
                                .max_height(body_height)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    egui::Frame::new()
                                        .inner_margin(egui::Margin::symmetric(
                                            pad.x.round() as i8,
                                            0,
                                        ))
                                        .show(ui, |ui| {
                                            ui.set_width((rect.width() - 2.0 * pad.x).max(0.0));
                                            let space = crate::theme::spacing(ui.ctx());
                                            ui.spacing_mut().item_spacing =
                                                vec2(space.small, space.medium);
                                            add_body(ui)
                                        })
                                        .inner
                                })
                                .inner
                        },
                    )
                    .inner;
                if let Some(footer) = footer {
                    let footer_rect = Rect::from_min_max(
                        pos2(rect.left(), rect.bottom() - footer_height),
                        rect.max,
                    );
                    let shown = ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(footer_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| {
                            egui::Frame::new()
                                .inner_margin(metrics.margin())
                                .show(ui, |ui| {
                                    ui.set_width((rect.width() - 2.0 * pad.x).max(0.0));
                                    ui.horizontal(|ui| {
                                        let space = crate::theme::spacing(ui.ctx());
                                        ui.spacing_mut().item_spacing =
                                            vec2(space.small, space.small);
                                        footer(ui);
                                    });
                                })
                                .response
                                .rect
                                .height()
                        },
                    );
                    ctx.data_mut(|data| data.insert_temp(footer_height_id, shown.inner));
                }
                // The close button comes last, so focus moving in lands on
                // the body first.
                let close_rect = Rect::from_min_size(
                    pos2(row.right() - 12.0 - 24.0, row.top() + 8.0),
                    Vec2::splat(24.0),
                );
                let close = ui.place(
                    close_rect,
                    Button::glyph_only(icons::x)
                        .style(&crate::button_styles::Ghost)
                        .small(),
                );
                close.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Close"));
                if close.clicked() {
                    ui.close();
                }
                inner
            },
        );
        let response = scope.response;
        response.widget_info(|| {
            let mut info = WidgetInfo::new(Role::Dialog);
            info.label.clone_from(&label);
            info
        });
        ctx.accesskit_node_builder(response.id, |node| node.set_modal());
        (scope.inner, response)
    }
}

/// Where a sheet is drawn while it is `eased` of the way in, in a window
/// of `screen`: along its edge, `size` deep, sliding the last hundred
/// points in.
pub(crate) fn sheet_rect(
    screen: Rect,
    placement: SheetPlacement,
    size: f32,
    margin_top: f32,
    eased: f32,
) -> Rect {
    let out = (SLIDE * (1.0 - eased.clamp(0.0, 1.0))).round();
    let top = (screen.top() + margin_top).min(screen.bottom());
    let size = if placement.is_horizontal() {
        size.clamp(0.0, screen.width())
    } else {
        size.clamp(0.0, screen.bottom() - top)
    };
    match placement {
        SheetPlacement::Left => Rect::from_min_max(
            pos2(screen.left() - out, top),
            pos2(screen.left() - out + size, screen.bottom()),
        ),
        SheetPlacement::Right => Rect::from_min_max(
            pos2(screen.right() + out - size, top),
            pos2(screen.right() + out, screen.bottom()),
        ),
        SheetPlacement::Top => Rect::from_min_max(
            pos2(screen.left(), top - out),
            pos2(screen.right(), top - out + size),
        ),
        SheetPlacement::Bottom => Rect::from_min_max(
            pos2(screen.left(), screen.bottom() + out - size),
            pos2(screen.right(), screen.bottom() + out),
        ),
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
    fn a_right_sheet_runs_down_the_right_edge() {
        let rect = sheet_rect(screen(), SheetPlacement::Right, 350.0, 0.0, 1.0);
        assert_eq!(
            rect,
            Rect::from_min_max(pos2(650.0, 0.0), pos2(1000.0, 800.0))
        );
    }

    #[test]
    fn a_sheet_slides_the_last_hundred_points_in() {
        let start = sheet_rect(screen(), SheetPlacement::Left, 300.0, 0.0, 0.0);
        assert_eq!(start.left(), -100.0);
        let end = sheet_rect(screen(), SheetPlacement::Left, 300.0, 0.0, 1.0);
        assert_eq!(end.left(), 0.0);
        let bottom = sheet_rect(screen(), SheetPlacement::Bottom, 200.0, 0.0, 0.0);
        assert_eq!(bottom.bottom(), 900.0);
        let top = sheet_rect(screen(), SheetPlacement::Top, 200.0, 0.0, 0.5);
        assert_eq!(top.top(), -50.0);
    }

    #[test]
    fn side_sheets_leave_room_for_a_title_bar() {
        let rect = sheet_rect(screen(), SheetPlacement::Right, 350.0, 34.0, 1.0);
        assert_eq!(rect.top(), 34.0);
        let top = sheet_rect(screen(), SheetPlacement::Top, 200.0, 34.0, 1.0);
        assert_eq!(top.top(), 34.0);
        let bottom = sheet_rect(screen(), SheetPlacement::Bottom, 200.0, 34.0, 1.0);
        assert_eq!(bottom.bottom(), 800.0);
    }

    #[test]
    fn a_sheet_never_outgrows_the_window() {
        let rect = sheet_rect(screen(), SheetPlacement::Right, 5000.0, 0.0, 1.0);
        assert_eq!(rect.width(), 1000.0);
        let top = sheet_rect(screen(), SheetPlacement::Top, 5000.0, 0.0, 1.0);
        assert_eq!(top.height(), 800.0);
    }

    #[test]
    fn escape_closes_a_sheet() {
        let ctx = egui::Context::default();
        let mut open = true;
        let mut closed = false;
        for (index, events) in [vec![], vec![], vec![escape()]].into_iter().enumerate() {
            let input = egui::RawInput {
                events,
                time: Some(index as f64),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                closed |= Sheet::new("s")
                    .title("Filters")
                    .show(ui.ctx(), &mut open, |_| {})
                    .closed;
            });
            output.textures_delta.clear();
        }
        assert!(closed);
        assert!(!open);
    }

    fn escape() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }
}
