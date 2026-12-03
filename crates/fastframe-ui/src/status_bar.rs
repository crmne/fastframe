//! A status bar along the bottom of a window, as gpui-kit's `StatusBar`:
//! left, centre and right slots in the muted foreground at 12 points.
//!
//! The slot layout is shared with the toolbar and the title bar: the slots
//! are laid out from the widths they took on the last frame, and a frame
//! whose widths changed is drawn again before it shows.

use std::borrow::Cow;

use egui::emath::GuiRounding as _;
use egui::{
    Align, Color32, FontId, Id, Layout, Rect, Role, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo,
    pos2,
};

use crate::tokens;

/// One of a bar's three slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Left,
    Center,
    Right,
}

impl Slot {
    fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Center => 1,
            Self::Right => 2,
        }
    }
}

/// What a bar's slots took on the last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Measured {
    /// Each slot's width, `None` for a slot nothing was added to.
    pub(crate) widths: [Option<f32>; 3],
    /// The tallest slot's height.
    pub(crate) height: f32,
}

impl Measured {
    fn close_to(&self, other: &Self) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
        near(self.height, other.height)
            && self
                .widths
                .iter()
                .zip(other.widths)
                .all(|(a, b)| match (a, b) {
                    (Some(a), Some(b)) => near(*a, b),
                    (None, None) => true,
                    _ => false,
                })
    }
}

/// Where each slot starts, from left, for a bar whose content spans
/// `left..right`, `gap` apart, as gpui-kit's status bar places them: the
/// left slot at the start, the right slot at the end, and the centre slot
/// centred between them when both are there, against the left slot's end
/// when only it is, and at the start otherwise.
pub(crate) fn slot_starts(measured: &Measured, left: f32, right: f32, gap: f32) -> [f32; 3] {
    let [l, c, r] = measured.widths;
    let space_left = l.map_or(left, |l| left + l + gap);
    let space_right = r.map_or(right, |r| right - r - gap);
    let center = c.unwrap_or(0.0);
    let center_start = match (l.is_some(), r.is_some()) {
        (true, true) => (space_left + space_right) / 2.0 - center / 2.0,
        (true, false) => space_right - center,
        _ => space_left,
    };
    [left, center_start.max(space_left), right - r.unwrap_or(0.0)]
}

/// Where each slot ends, for the starts [`slot_starts`] gave: a slot
/// stops `gap` short of the next slot that was used, so an item that
/// takes the room it is offered (a search field) leaves the slots after
/// it theirs, and the last one runs to the bar's end.
pub(crate) fn slot_ends(measured: &Measured, starts: [f32; 3], right: f32, gap: f32) -> [f32; 3] {
    let end = |from: usize| {
        (from..3)
            .find(|index| measured.widths[*index].is_some())
            .map_or(right, |index| starts[index] - gap)
    };
    [end(1), end(2), right]
}

/// Where slot `index` may draw: the bar's `clip`, cut halfway through
/// the gap before the next slot used and after the one before it. A slot
/// with more than its room (a crowded toolbar in a narrow pane) is cut
/// off there instead of drawing over its neighbour's items.
fn slot_clip(
    clip: Rect,
    starts: [f32; 3],
    ends: [f32; 3],
    widths: &[Option<f32>; 3],
    index: usize,
    gap: f32,
) -> Rect {
    let after = (index + 1..3).any(|next| widths[next].is_some());
    let before = (0..index).any(|previous| widths[previous].is_some());
    let mut clip = clip;
    if after {
        clip.max.x = clip.max.x.min(ends[index] + gap / 2.0);
    }
    if before {
        clip.min.x = clip.min.x.max(starts[index] - gap / 2.0);
    }
    clip
}

/// A bar with left, centre and right slots, each a left-to-right row.
pub(crate) struct SlotBar {
    id: Id,
    content: Rect,
    clip: Rect,
    gap: f32,
    last: Measured,
    used: [bool; 3],
    uis: [Option<Ui>; 3],
    font: Option<FontId>,
    text_color: Option<Color32>,
}

impl SlotBar {
    /// The slots of a bar whose content (inside its padding) fills
    /// `content`.
    pub(crate) fn new(ui: &Ui, id: Id, content: Rect, gap: f32) -> Self {
        let last = ui
            .ctx()
            .data(|data| data.get_temp::<Measured>(id))
            .unwrap_or_default();
        Self {
            id,
            content,
            clip: content,
            gap,
            last,
            used: [false; 3],
            uis: [None, None, None],
            font: None,
            text_color: None,
        }
    }

    /// Clips the slots to `bar` rather than to their content, so what an
    /// item draws round itself (a raised button's shadow, a lit edge, a
    /// focus ring) shows in the bar's padding instead of being cut off
    /// along its top and bottom.
    pub(crate) fn clip_to(mut self, bar: Rect) -> Self {
        self.clip = bar;
        self
    }

    /// The height the slots took on the last frame, or `fallback` before
    /// they were measured.
    pub(crate) fn remembered_height(ui: &Ui, id: Id, fallback: f32) -> f32 {
        ui.ctx()
            .data(|data| data.get_temp::<Measured>(id))
            .map_or(fallback, |measured| measured.height.max(fallback))
    }

    /// Text in the slots draws in this font and colour unless it sets its
    /// own.
    pub(crate) fn text_style(mut self, font: FontId, color: Color32) -> Self {
        self.font = Some(font);
        self.text_color = Some(color);
        self
    }

    /// The row of `slot`, made on first use.
    pub(crate) fn slot(&mut self, parent: &mut Ui, slot: Slot) -> &mut Ui {
        let index = slot.index();
        self.used[index] = true;
        let starts = slot_starts(
            &self.last,
            self.content.left(),
            self.content.right(),
            self.gap,
        );
        let (font, color, gap, content, clip, id) = (
            self.font.clone(),
            self.text_color,
            self.gap,
            self.content,
            self.clip,
            self.id,
        );
        let ends = slot_ends(&self.last, starts, self.content.right(), self.gap);
        let last_widths = self.last.widths;
        let ppp = parent.pixels_per_point();
        self.uis[index].get_or_insert_with(|| {
            // On whole pixels, and never past the bar's end: the right slot
            // starts on the pixel at or before its measured start, so its
            // last item's ink stays inside the content.
            let start = (starts[index] * ppp).floor() / ppp;
            let end = ends[index].max(start);
            let rect = Rect::from_min_max(pos2(start, content.top()), pos2(end, content.bottom()));
            let mut child = parent.new_child(
                UiBuilder::new()
                    .id_salt(id.with(index))
                    .max_rect(rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            child.set_clip_rect(
                slot_clip(clip, starts, ends, &last_widths, index, gap)
                    .intersect(parent.clip_rect()),
            );
            // One style for the bar's slots alike, not a copy each.
            let key = ("fastframe_ui::status_slot", gap.to_bits(), &font, color);
            crate::derived_style::set_derived_style(&mut child, key, |style| {
                style.spacing.item_spacing.x = gap;
                if let Some(font) = font.clone() {
                    style.override_font_id = Some(font);
                }
                if let Some(color) = color {
                    style.visuals.override_text_color = Some(color);
                }
            });
            child
        })
    }

    /// Remembers what the slots took, and draws the frame again when that
    /// changed. Returns the tallest slot's height.
    pub(crate) fn finish(self, ui: &Ui) -> f32 {
        let mut measured = Measured::default();
        for (index, child) in self.uis.iter().enumerate() {
            if let Some(child) = child
                && self.used[index]
            {
                let rect = child.min_rect();
                measured.widths[index] = Some(rect.width().max(0.0));
                measured.height = measured.height.max(rect.height());
            }
        }
        if !measured.close_to(&self.last) {
            ui.ctx()
                .data_mut(|data| data.insert_temp(self.id, measured));
            ui.ctx().request_discard("fastframe-ui bar slots moved");
            ui.ctx().request_repaint();
        }
        measured.height
    }
}

/// A one-line bar of status along the bottom of a window: the branch and
/// problems on the left, the cursor position and encoding on the right,
/// progress in the centre.
///
/// The centre slot sits centred between the others when both are set,
/// against the left slot when only it is, and at the start otherwise.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Button, StatusBar};
///
/// StatusBar::new().show(ui, |bar| {
///     bar.left(|ui| {
///         ui.add(Button::ghost("main").xsmall());
///     });
///     bar.center(|ui| {
///         ui.label("Syncing");
///     });
///     bar.right(|ui| {
///         ui.label("Ln 12, Col 34");
///     });
/// });
/// # }
/// ```
#[must_use = "show it with `status_bar.show(ui, |bar| ...)`"]
#[derive(Debug)]
pub struct StatusBar<'a> {
    id_salt: Option<egui::IdSalt>,
    label: Option<Cow<'a, str>>,
}

impl Default for StatusBar<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// The slots of a [`StatusBar`] being shown.
pub struct StatusBarUi<'u> {
    ui: &'u mut Ui,
    slots: SlotBar,
}

impl<'u> std::fmt::Debug for StatusBarUi<'u> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StatusBarUi").finish_non_exhaustive()
    }
}

impl StatusBarUi<'_> {
    /// Adds to the left slot, after what is already there.
    pub fn left<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        add(self.slots.slot(self.ui, Slot::Left))
    }

    /// Adds to the centre slot.
    pub fn center<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        add(self.slots.slot(self.ui, Slot::Center))
    }

    /// Adds to the right slot, after what is already there, so the last
    /// item ends at the bar's right edge.
    pub fn right<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        add(self.slots.slot(self.ui, Slot::Right))
    }
}

/// The height of a line of its 12-point text, before its items are
/// measured.
const LINE: f32 = 16.0;

impl<'a> StatusBar<'a> {
    /// An empty status bar.
    pub fn new() -> Self {
        Self {
            id_salt: None,
            label: None,
        }
    }

    /// Tells this bar apart from others in the same `Ui`.
    pub fn id_salt(mut self, id_salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(id_salt));
        self
    }

    /// The bar's name for screen readers, such as "Editor status".
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Shows the bar across the available width, with `add` filling its
    /// slots, and returns the bar's response and `add`'s result.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut StatusBarUi<'_>) -> R,
    ) -> egui::InnerResponse<R> {
        let theme = tokens(ui.ctx());
        let id = self
            .id_salt
            .map_or_else(|| ui.next_auto_id(), |salt| ui.make_persistent_id(salt))
            .with("fastframe-status-bar");
        // The look's bar: its least height, its items centred in it, and
        // its ends the look's bar inset in, as the toolbars' are.
        let bar = theme.shape.metrics.status_bar;
        let content_height = SlotBar::remembered_height(ui, id, LINE);
        let height = (content_height + 2.0 * bar.padding).max(bar.height);
        let padding_y = (height - content_height) / 2.0;
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let rect = rect.round_to_pixels(ui.pixels_per_point());
        let label = self.label.unwrap_or_default();
        response.widget_info(|| WidgetInfo::labeled(Role::Status, ui.is_enabled(), &label));
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, theme.bars.status);
        painter.hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0, theme.bars.status_border),
        );
        let content = rect.shrink2(Vec2::new(theme.shape.metrics.bar_inset, padding_y));
        let slots = SlotBar::new(ui, id, content, bar.gap)
            .clip_to(rect)
            .text_style(
                theme.shape.type_scale.caption.font_id(ui.ctx()),
                theme.muted_foreground,
            );
        // What is in the bar cuts itself out of the bar's colour.
        let inner = crate::environment::with::<crate::environment::BackdropKey, _>(
            ui,
            theme.bars.status,
            |ui| {
                let mut bar = StatusBarUi { ui, slots };
                let inner = add(&mut bar);
                let StatusBarUi { ui, slots } = bar;
                slots.finish(ui);
                inner
            },
        );
        egui::InnerResponse::new(inner, response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(left: Option<f32>, center: Option<f32>, right: Option<f32>) -> Measured {
        Measured {
            widths: [left, center, right],
            height: 16.0,
        }
    }

    #[test]
    fn the_centre_follows_gpui_kits_alignment() {
        // Centre only: at the start.
        let starts = slot_starts(&measured(None, Some(40.0), None), 0.0, 400.0, 8.0);
        assert_eq!(starts[1], 0.0);
        // Left and centre: against the end.
        let starts = slot_starts(&measured(Some(50.0), Some(40.0), None), 0.0, 400.0, 8.0);
        assert_eq!(starts[1], 360.0);
        // Centre and right: at the start.
        let starts = slot_starts(&measured(None, Some(40.0), Some(60.0)), 0.0, 400.0, 8.0);
        assert_eq!(starts[1], 0.0);
        // Both sides: centred between them.
        let starts = slot_starts(
            &measured(Some(50.0), Some(40.0), Some(50.0)),
            0.0,
            400.0,
            8.0,
        );
        assert_eq!(starts[1], 180.0);
    }

    #[test]
    fn the_right_slot_ends_at_the_edge() {
        let starts = slot_starts(&measured(Some(50.0), None, Some(60.0)), 8.0, 392.0, 8.0);
        assert_eq!(starts[0], 8.0);
        assert_eq!(starts[2], 332.0);
    }

    #[test]
    fn a_crowded_centre_never_runs_into_the_left_slot() {
        let starts = slot_starts(
            &measured(Some(150.0), Some(300.0), Some(150.0)),
            0.0,
            400.0,
            8.0,
        );
        assert_eq!(starts[1], 158.0);
    }

    #[test]
    fn each_slot_stops_short_of_the_next_one_used() {
        let both = measured(Some(50.0), None, Some(60.0));
        let starts = slot_starts(&both, 8.0, 392.0, 8.0);
        assert_eq!(slot_ends(&both, starts, 392.0, 8.0), [324.0, 324.0, 392.0]);
        let all = measured(Some(50.0), Some(40.0), Some(60.0));
        let starts = slot_starts(&all, 8.0, 392.0, 8.0);
        let ends = slot_ends(&all, starts, 392.0, 8.0);
        assert_eq!(ends[0], starts[1] - 8.0);
        assert_eq!(ends[1], starts[2] - 8.0);
        // Alone, the left slot has the whole bar.
        let alone = measured(Some(50.0), None, None);
        let starts = slot_starts(&alone, 8.0, 392.0, 8.0);
        assert_eq!(slot_ends(&alone, starts, 392.0, 8.0)[0], 392.0);
    }

    #[test]
    fn a_field_filling_the_left_slot_leaves_the_right_slot_its_room() {
        let ctx = egui::Context::default();
        let (mut field, mut button) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        for _ in 0..4 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(400.0);
                crate::Toolbar::new().show(ui, |bar| {
                    let mut text = String::new();
                    field = bar.add(crate::Input::search(&mut text).small()).rect;
                    bar.right(|bar| {
                        button = bar.button(crate::Button::new("Unread")).rect;
                    });
                });
            });
            output.textures_delta.clear();
        }
        assert!(
            field.right() <= button.left() - 4.0 + 0.01,
            "the field ends at {}, the button starts at {}",
            field.right(),
            button.left()
        );
    }

    #[test]
    fn a_crowded_left_slot_is_cut_off_before_the_right_slot() {
        let ctx = egui::Context::default();
        let (mut clip, mut button) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        for _ in 0..4 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(300.0);
                crate::Toolbar::new().show(ui, |bar| {
                    for label in ["Archive", "Move", "Label", "Snooze", "Report"] {
                        bar.button(crate::Button::new(label));
                    }
                    clip = bar.ui().clip_rect();
                    bar.right(|bar| {
                        button = bar.button(crate::Button::primary("Send")).rect;
                    });
                });
            });
            output.textures_delta.clear();
        }
        // The left slot's buttons run past the right slot's start, but
        // draw no further than halfway through the gap before it.
        assert!(
            clip.right() <= button.left() - 0.01,
            "the left slot draws to {}, over the right slot from {}",
            clip.right(),
            button.left()
        );
        assert!(
            button.right() <= 300.0,
            "the right slot ends at {}",
            button.right()
        );
    }

    #[test]
    fn a_text_status_bar_is_24_points_tall() {
        let mut height = 0.0;
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                height = StatusBar::new()
                    .show(ui, |bar| {
                        bar.left(|ui| ui.label("Left"));
                        bar.right(|ui| ui.label("Right"));
                    })
                    .response
                    .rect
                    .height();
            });
            output.textures_delta.clear();
        }
        assert!((23.0..=26.0).contains(&height), "{height}");
    }
}
