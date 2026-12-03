//! Panels split by draggable handles, as gpui-kit's `h_resizable` and
//! `v_resizable`: each panel with a size, a least and a greatest size, and
//! a hairline between them that answers the pointer with a pill growing
//! as it is hovered, pressed and dragged.
//!
//! A panel keeps the size the person chose. When the window is too narrow
//! for it, it gives up room down to its least size, and the chosen size
//! comes back once the window widens (Spotifast's yielding side panel).

use std::borrow::Cow;
use std::ops::RangeInclusive;

use egui::emath::GuiRounding as _;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, Id, Key, Rect, Response, Role, Sense, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};

use crate::color::with_opacity;
use crate::keys::consume_plain_key;
use crate::{paint, tokens};

/// The direction a group lays its panels out in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ResizableAxis {
    /// Side by side, split by vertical handles. The default.
    #[default]
    Horizontal,
    /// Stacked, split by horizontal handles.
    Vertical,
}

/// One panel of a [`ResizablePanelGroup`].
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct ResizablePanel {
    size: Option<f32>,
    range: RangeInclusive<f32>,
    visible: bool,
    fixed: bool,
    collapsible: bool,
}

impl Default for ResizablePanel {
    fn default() -> Self {
        Self::new()
    }
}

impl ResizablePanel {
    /// A panel that shares the room the sized panels leave.
    pub fn new() -> Self {
        Self {
            size: None,
            range: 0.0..=f32::INFINITY,
            visible: true,
            fixed: false,
            collapsible: false,
        }
    }

    /// The size it starts at, in points along the group's axis.
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// The least and greatest size a drag or a narrow window may give it.
    pub fn size_range(mut self, range: RangeInclusive<f32>) -> Self {
        self.range = range;
        self
    }

    /// Hides the panel and its handle, keeping its size for when it shows.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Keeps its size while others share the rest, giving room only to the
    /// handle beside it, as gpui-kit's `fixed`.
    pub fn fixed(mut self) -> Self {
        self.fixed = true;
        self
    }

    /// Lets the panel fold away: dragged below half its least size, or
    /// with a double click or Enter on its handle, and back the same way.
    pub fn collapsible(mut self) -> Self {
        self.collapsible = true;
        self
    }

    fn min(&self) -> f32 {
        *self.range.start()
    }

    fn max(&self) -> f32 {
        self.range.end().max(self.min())
    }
}

/// What a group remembers between frames.
#[derive(Clone, Debug, Default, PartialEq)]
struct Memory {
    /// The size the person chose for each panel; `None` shares the rest.
    chosen: Vec<Option<f32>>,
    collapsed: Vec<bool>,
    /// The sizes when a drag began.
    drag_start: Option<(Vec<f32>, Vec<bool>)>,
}

/// The width of the line between panels, in points.
const LINE: f32 = 1.0;
/// How far the handle's hit band reaches either side of the line.
const BAND: f32 = 4.0;
/// How far an arrow key moves a focused handle.
const KEY_STEP: f32 = 10.0;

/// The sizes panels take in `room`: chosen sizes within their ranges,
/// shared room for the rest, and when that does not fit, room given back
/// by the shared panels first and then by the sized ones from the last,
/// each down to its least size. Hidden and collapsed panels take none.
pub(crate) fn fit(
    panels: &[ResizablePanel],
    chosen: &[Option<f32>],
    collapsed: &[bool],
    room: f32,
) -> Vec<f32> {
    let shown = |ix: usize| panels[ix].visible && !collapsed.get(ix).copied().unwrap_or(false);
    let mut sizes: Vec<f32> = (0..panels.len())
        .map(|ix| match chosen.get(ix).copied().flatten() {
            Some(size) if shown(ix) => size.clamp(panels[ix].min(), panels[ix].max()),
            _ => 0.0,
        })
        .collect();
    let flexible: Vec<usize> = (0..panels.len())
        .filter(|&ix| shown(ix) && chosen.get(ix).copied().flatten().is_none())
        .collect();
    let sized: f32 = sizes.iter().sum();
    if !flexible.is_empty() {
        let share = ((room - sized) / flexible.len() as f32).max(0.0);
        for &ix in &flexible {
            sizes[ix] = share.clamp(panels[ix].min(), panels[ix].max());
        }
    }
    let total: f32 = sizes.iter().sum();
    if total > room {
        // Give room back: shared panels, then sized ones from the last,
        // then fixed ones.
        let mut overflow = total - room;
        let mut donors: Vec<usize> = flexible.clone();
        donors.extend(
            (0..panels.len())
                .rev()
                .filter(|ix| shown(*ix) && !flexible.contains(ix) && !panels[*ix].fixed),
        );
        donors.extend(
            (0..panels.len())
                .rev()
                .filter(|ix| shown(*ix) && !flexible.contains(ix) && panels[*ix].fixed),
        );
        for ix in donors {
            if overflow <= 0.0 {
                break;
            }
            let give = (sizes[ix] - panels[ix].min()).max(0.0).min(overflow);
            sizes[ix] -= give;
            overflow -= give;
        }
    } else if total < room && flexible.is_empty() {
        // Nothing shares the rest: the last panels that may grow take it.
        let mut spare = room - total;
        for ix in (0..panels.len())
            .rev()
            .filter(|&ix| shown(ix) && !panels[ix].fixed)
        {
            let take = (panels[ix].max() - sizes[ix]).max(0.0).min(spare);
            sizes[ix] += take;
            spare -= take;
        }
    }
    sizes
}

/// The sizes after the handle after panel `ix` moved `delta` points from
/// `start`, as gpui-kit resizes: the panel the handle moves toward gives up
/// room, then the ones beyond it, each down to its least size, and a fixed
/// panel only when it is beside the handle.
pub(crate) fn drag_sizes(
    panels: &[ResizablePanel],
    start: &[f32],
    ix: usize,
    next: usize,
    delta: f32,
) -> Vec<f32> {
    let mut sizes = start.to_vec();
    let shown = |p: usize| panels[p].visible;
    let transfer = |sizes: &mut Vec<f32>, receiver: usize, donors: Vec<usize>, amount: f32| {
        let capacity = (panels[receiver].max() - sizes[receiver]).max(0.0);
        let mut remaining = amount.min(capacity);
        for (n, donor) in donors.into_iter().enumerate() {
            if remaining <= 0.0 {
                break;
            }
            if !shown(donor) || (panels[donor].fixed && n != 0) || sizes[donor] <= 0.0 {
                continue;
            }
            let give = remaining.min((sizes[donor] - panels[donor].min()).max(0.0));
            sizes[donor] -= give;
            sizes[receiver] += give;
            remaining -= give;
        }
    };
    if delta > 0.0 {
        transfer(&mut sizes, ix, (next..panels.len()).collect(), delta);
    } else if delta < 0.0 {
        transfer(&mut sizes, next, (0..=ix).rev().collect(), -delta);
    }
    sizes
}

/// Which panels are collapsed after the handle between `ix` and `next`
/// moved `delta` from where a drag began: a collapsible panel dragged
/// below half its least size folds away, and a folded one dragged out
/// past half its least size comes back.
pub(crate) fn drag_collapse(
    panels: &[ResizablePanel],
    start: &[f32],
    collapsed: &[bool],
    ix: usize,
    next: usize,
    delta: f32,
) -> Vec<bool> {
    let mut collapsed = collapsed.to_vec();
    for (panel, change) in [(ix, delta), (next, -delta)] {
        if !panels[panel].collapsible {
            continue;
        }
        let half = panels[panel].min() / 2.0;
        if collapsed[panel] {
            if change >= half.max(1.0) {
                collapsed[panel] = false;
            }
        } else if start[panel] + change < half {
            collapsed[panel] = true;
        }
    }
    collapsed
}

/// A resize handle on its own, for an edge no group owns, such as an
/// app's sidebar: the hairline and pill of a group's handle, with the
/// drag left to the caller.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, width: &mut f32) {
/// use fastframe_ui::{ResizableAxis, ResizeHandle};
///
/// let line = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(1.0, 200.0));
/// let handle = ResizeHandle::new("sidebar-edge", ResizableAxis::Horizontal).show(ui, line);
/// *width = (*width + handle.drag_delta().x).clamp(160.0, 400.0);
/// # }
/// ```
#[must_use = "show it with `handle.show(ui, line)`"]
#[derive(Debug)]
pub struct ResizeHandle<'a> {
    id: egui::IdSalt,
    axis: ResizableAxis,
    label: Option<Cow<'a, str>>,
    value: Option<f32>,
}

impl<'a> ResizeHandle<'a> {
    /// A handle splitting panels along `axis`.
    pub fn new(id_salt: impl egui::AsIdSalt, axis: ResizableAxis) -> Self {
        Self {
            id: egui::IdSalt::new(id_salt),
            axis,
            label: None,
            value: None,
        }
    }

    /// Its name for screen readers, such as "Resize sidebar".
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The size of the panel before it, for screen readers.
    pub fn value(mut self, value: f32) -> Self {
        self.value = Some(value);
        self
    }

    /// Draws the handle on `line`, the one-point line between two panels,
    /// with a hit band four points either side, and returns its response.
    /// Read the pointer's move from [`Response::drag_delta`], and the
    /// arrow keys' from [`ResizeHandle::key_delta`].
    pub fn show(self, ui: &mut Ui, line: Rect) -> Response {
        let theme = tokens(ui.ctx());
        let band = match self.axis {
            ResizableAxis::Horizontal => line.expand2(vec2(BAND, 0.0)),
            ResizableAxis::Vertical => line.expand2(vec2(0.0, BAND)),
        };
        let enabled = ui.is_enabled();
        let id = ui.make_persistent_id(self.id);
        let response = ui
            .interact(band, id, Sense::click_and_drag())
            .on_hover_cursor(match self.axis {
                ResizableAxis::Horizontal => CursorIcon::ResizeHorizontal,
                ResizableAxis::Vertical => CursorIcon::ResizeVertical,
            });
        let label = self.label.unwrap_or_default();
        let value = self.value;
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::Splitter, enabled, &label);
            info.value = value.map(f64::from);
            info
        });
        let state = if response.dragged() {
            HandleState::Dragging
        } else if response.is_pointer_button_down_on() {
            HandleState::Pressed
        } else if response.hovered() || response.has_focus() {
            HandleState::Hovered
        } else {
            HandleState::Idle
        };
        paint_handle(
            ui,
            id,
            line,
            self.axis,
            state,
            theme.border,
            theme.muted_foreground,
        );
        if crate::keyboard_focused(&response) {
            paint::focus_ring(ui.painter(), band, 2.0, &theme);
        }
        response
    }

    /// How far the arrow keys moved a focused handle this frame, in points
    /// along its axis: 10 points a press. egui's own arrow-key focus moves
    /// leave the handle alone while it has focus.
    pub fn key_delta(response: &Response, axis: ResizableAxis) -> f32 {
        if !response.has_focus() {
            return 0.0;
        }
        let ctx = &response.ctx;
        ctx.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: axis == ResizableAxis::Horizontal,
                    vertical_arrows: axis == ResizableAxis::Vertical,
                    ..Default::default()
                },
            );
        });
        let (back, forth) = match axis {
            ResizableAxis::Horizontal => (Key::ArrowLeft, Key::ArrowRight),
            ResizableAxis::Vertical => (Key::ArrowUp, Key::ArrowDown),
        };
        ctx.input_mut(|input| {
            let mut delta = 0.0;
            if consume_plain_key(input, back) {
                delta -= KEY_STEP;
            }
            if consume_plain_key(input, forth) {
                delta += KEY_STEP;
            }
            delta
        })
    }
}

/// How engaged the pointer is with a handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HandleState {
    Idle,
    Hovered,
    Pressed,
    Dragging,
}

/// gpui-kit's indicator: its length along the line and its opacity, for
/// each level of engagement. Idle draws nothing but the hairline.
pub(crate) fn indicator(state: HandleState) -> (f32, f32) {
    match state {
        HandleState::Idle => (0.0, 0.0),
        HandleState::Hovered => (20.0, 0.35),
        HandleState::Pressed => (28.0, 0.6),
        HandleState::Dragging => (44.0, 0.9),
    }
}

/// gpui-kit's fast motion, in seconds.
const INDICATOR_SECONDS: f32 = 0.12;
/// The pill's thickness across the line.
const INDICATOR_THICKNESS: f32 = 3.0;

fn paint_handle(
    ui: &Ui,
    id: Id,
    line: Rect,
    axis: ResizableAxis,
    state: HandleState,
    line_color: Color32,
    pill_color: Color32,
) {
    let painter = ui.painter();
    painter.rect_filled(line, 0.0, line_color);
    let (length, opacity) = indicator(state);
    let seconds = if crate::spinner::reduced_motion(ui) {
        0.0
    } else {
        INDICATOR_SECONDS
    };
    let length = ui
        .ctx()
        .animate_value_with_time(id.with("length"), length, seconds);
    let opacity = ui
        .ctx()
        .animate_value_with_time(id.with("opacity"), opacity, seconds)
        .clamp(0.0, 1.0);
    if length > 0.5 {
        let size = match axis {
            ResizableAxis::Horizontal => vec2(INDICATOR_THICKNESS, length),
            ResizableAxis::Vertical => vec2(length, INDICATOR_THICKNESS),
        };
        let pill = Align2::CENTER_CENTER.align_size_within_rect(size, line);
        painter.rect_filled(
            pill,
            CornerRadius::from(INDICATOR_THICKNESS / 2.0),
            with_opacity(pill_color, opacity),
        );
    }
}

/// What a [`ResizablePanelGroup`] did this frame.
#[derive(Debug)]
pub struct ResizableResponse {
    /// The whole group.
    pub response: Response,
    /// Each panel's size this frame, zero for hidden and collapsed ones.
    pub sizes: Vec<f32>,
    /// Which panels are collapsed.
    pub collapsed: Vec<bool>,
    /// Whether a drag or a key changed the sizes the person chose.
    pub changed: bool,
}

/// Panels side by side or stacked, split by handles the person drags.
///
/// The group fills the space it is given, so give it a height (for side
/// by side panels) or a width (for stacked ones), for instance with
/// [`Ui::allocate_ui`].
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{ResizablePanel, ResizablePanelGroup};
///
/// ResizablePanelGroup::horizontal("editor")
///     .panel(ResizablePanel::new().size(200.0).size_range(150.0..=400.0))
///     .panel(ResizablePanel::new())
///     .show(ui, |ui, index| {
///         ui.label(if index == 0 { "Files" } else { "Editor" });
///     });
/// # }
/// ```
#[must_use = "show it with `group.show(ui, |ui, index| ...)`"]
#[derive(Debug)]
pub struct ResizablePanelGroup {
    id: Id,
    axis: ResizableAxis,
    panels: Vec<ResizablePanel>,
}

impl ResizablePanelGroup {
    /// Panels side by side.
    pub fn horizontal(id_salt: impl egui::AsIdSalt) -> Self {
        Self::new(id_salt, ResizableAxis::Horizontal)
    }

    /// Panels stacked.
    pub fn vertical(id_salt: impl egui::AsIdSalt) -> Self {
        Self::new(id_salt, ResizableAxis::Vertical)
    }

    fn new(id_salt: impl egui::AsIdSalt, axis: ResizableAxis) -> Self {
        Self {
            id: group_id(id_salt),
            axis,
            panels: Vec::new(),
        }
    }

    /// Adds a panel.
    pub fn panel(mut self, panel: ResizablePanel) -> Self {
        self.panels.push(panel);
        self
    }

    /// Sets the size the person chose for panel `index` of the group named
    /// `id_salt`, as a drag would, for a command such as "Reset layout".
    /// `None` makes it share the rest again.
    pub fn set_size(
        ctx: &egui::Context,
        id_salt: impl egui::AsIdSalt,
        index: usize,
        size: Option<f32>,
    ) {
        let id = group_id(id_salt);
        ctx.data_mut(|data| {
            if let Some(memory) = data.get_temp_mut_or_default::<Option<Memory>>(id)
                && let Some(chosen) = memory.chosen.get_mut(index)
            {
                *chosen = size;
                if let Some(collapsed) = memory.collapsed.get_mut(index) {
                    *collapsed = false;
                }
            }
        });
    }

    /// Shows the panels in the available space, with `add` filling panel
    /// `index`.
    pub fn show(self, ui: &mut Ui, mut add: impl FnMut(&mut Ui, usize)) -> ResizableResponse {
        let horizontal = self.axis == ResizableAxis::Horizontal;
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::hover());
        let panels = &self.panels;
        let mut memory = ui
            .ctx()
            .data(|data| data.get_temp::<Option<Memory>>(self.id))
            .flatten()
            .filter(|memory| memory.chosen.len() == panels.len())
            .unwrap_or_else(|| Memory {
                chosen: panels.iter().map(|panel| panel.size).collect(),
                collapsed: vec![false; panels.len()],
                drag_start: None,
            });
        let visible: Vec<usize> = (0..panels.len()).filter(|&ix| panels[ix].visible).collect();
        let length = if horizontal {
            rect.width()
        } else {
            rect.height()
        };
        let room = (length - LINE * visible.len().saturating_sub(1) as f32).max(0.0);
        let mut sizes = fit(panels, &memory.chosen, &memory.collapsed, room);
        let mut changed = false;

        // The handles first, so a drag this frame moves the panels now.
        let mut handle_rects = Vec::new();
        let mut offset = 0.0;
        for (n, &ix) in visible.iter().enumerate() {
            offset += sizes[ix];
            if let Some(&next) = visible.get(n + 1) {
                handle_rects.push((ix, next, offset));
                offset += LINE;
            }
        }
        for &(ix, next, at) in &handle_rects {
            let line = if horizontal {
                Rect::from_min_size(
                    pos2(rect.left() + at, rect.top()),
                    vec2(LINE, rect.height()),
                )
            } else {
                Rect::from_min_size(pos2(rect.left(), rect.top() + at), vec2(rect.width(), LINE))
            }
            .round_to_pixels(ui.pixels_per_point());
            let handle = ResizeHandle::new(("handle", self.id, ix), self.axis)
                .label("Resize")
                .value(sizes[ix])
                .show(ui, line);
            if handle.drag_started() {
                memory.drag_start = Some((sizes.clone(), memory.collapsed.clone()));
            }
            let key = ResizeHandle::key_delta(&handle, self.axis);
            let toggle = handle.double_clicked()
                || (handle.has_focus() && ui.input(|input| input.key_pressed(Key::Enter)));
            let next_sizes = if handle.dragged() {
                memory.drag_start.as_ref().and_then(|(start, collapsed)| {
                    let origin = ui.input(|input| input.pointer.press_origin())?;
                    let pointer = ui.input(|input| input.pointer.interact_pos())?;
                    let delta = if horizontal {
                        pointer.x - origin.x
                    } else {
                        pointer.y - origin.y
                    };
                    Some((
                        drag_sizes(panels, start, ix, next, delta),
                        drag_collapse(panels, start, collapsed, ix, next, delta),
                    ))
                })
            } else if key != 0.0 {
                Some((
                    drag_sizes(panels, &sizes, ix, next, key),
                    drag_collapse(panels, &sizes, &memory.collapsed, ix, next, key),
                ))
            } else if toggle {
                let target = [ix, next].into_iter().find(|&p| panels[p].collapsible);
                target.map(|p| {
                    let mut collapsed = memory.collapsed.clone();
                    collapsed[p] = !collapsed[p];
                    (sizes.clone(), collapsed)
                })
            } else {
                None
            };
            if handle.drag_stopped() {
                memory.drag_start = None;
            }
            if let Some((next_sizes, collapsed)) = next_sizes {
                let keep_flexible = panels.iter().rposition(|panel| panel.size.is_none());
                let chosen: Vec<Option<f32>> = (0..panels.len())
                    .map(|p| {
                        if Some(p) == keep_flexible || !panels[p].visible {
                            memory.chosen[p]
                        } else if collapsed[p] {
                            memory.chosen[p].or(Some(sizes[p]))
                        } else if memory.collapsed[p] {
                            // Coming back from folded: at least its least size.
                            Some(next_sizes[p].max(panels[p].min()))
                        } else {
                            Some(next_sizes[p])
                        }
                    })
                    .collect();
                if chosen != memory.chosen || collapsed != memory.collapsed {
                    memory.chosen = chosen;
                    memory.collapsed = collapsed;
                    changed = true;
                }
                sizes = fit(panels, &memory.chosen, &memory.collapsed, room);
            }
        }

        // The panels, in the sizes this frame settled on.
        let mut offset = 0.0;
        for (n, &ix) in visible.iter().enumerate() {
            let size = sizes[ix];
            let panel_rect = if horizontal {
                Rect::from_min_size(
                    pos2(rect.left() + offset, rect.top()),
                    vec2(size, rect.height()),
                )
            } else {
                Rect::from_min_size(
                    pos2(rect.left(), rect.top() + offset),
                    vec2(rect.width(), size),
                )
            };
            offset += size + if n + 1 < visible.len() { LINE } else { 0.0 };
            if size <= 0.0 || memory.collapsed[ix] {
                continue;
            }
            let mut child =
                ui.new_child(UiBuilder::new().id_salt(("panel", ix)).max_rect(panel_rect));
            child.set_clip_rect(panel_rect.intersect(ui.clip_rect()));
            add(&mut child, ix);
        }

        let collapsed = memory.collapsed.clone();
        ui.ctx()
            .data_mut(|data| data.insert_temp(self.id, Some(memory)));
        ResizableResponse {
            response,
            sizes,
            collapsed,
            changed,
        }
    }
}

fn group_id(id_salt: impl egui::AsIdSalt) -> Id {
    Id::unique(("fastframe-resizable", egui::IdSalt::new(id_salt)))
}

/// The size a side panel of `range` shows at, when `room` is all the page
/// beside it leaves: the chosen size, or less, down to its least size,
/// while the window is narrow. The second value says whether it is giving
/// up room (Spotifast's `yielding_panel`).
pub(crate) fn yield_width(chosen: f32, range: RangeInclusive<f32>, room: f32) -> (f32, bool) {
    let (min, max) = (*range.start(), range.end().max(*range.start()));
    let max = max.min(room).max(min);
    let width = chosen.clamp(min, max);
    (width, max < chosen - 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sidebar() -> ResizablePanel {
        ResizablePanel::new().size(240.0).size_range(100.0..=480.0)
    }

    #[test]
    fn shared_panels_split_what_the_sized_ones_leave() {
        let panels = [sidebar(), ResizablePanel::new(), ResizablePanel::new()];
        let sizes = fit(&panels, &[Some(240.0), None, None], &[false; 3], 840.0);
        assert_eq!(sizes, vec![240.0, 300.0, 300.0]);
    }

    #[test]
    fn a_narrow_window_takes_room_from_the_shared_panel_first() {
        let panels = [
            sidebar(),
            ResizablePanel::new().size_range(200.0..=f32::INFINITY),
        ];
        let sizes = fit(&panels, &[Some(240.0), None], &[false; 2], 340.0);
        assert_eq!(sizes, vec![140.0, 200.0]);
        // The chosen size is kept, so a wider window gets it back.
        let sizes = fit(&panels, &[Some(240.0), None], &[false; 2], 1000.0);
        assert_eq!(sizes, vec![240.0, 760.0]);
    }

    #[test]
    fn without_a_shared_panel_the_last_one_grows() {
        let panels = [sidebar(), ResizablePanel::new().size(200.0)];
        let sizes = fit(&panels, &[Some(240.0), Some(200.0)], &[false; 2], 600.0);
        assert_eq!(sizes, vec![240.0, 360.0]);
    }

    #[test]
    fn hidden_and_collapsed_panels_take_no_room() {
        let panels = [
            sidebar().visible(false),
            ResizablePanel::new(),
            sidebar().collapsible(),
        ];
        let sizes = fit(
            &panels,
            &[Some(240.0), None, Some(240.0)],
            &[false, false, true],
            500.0,
        );
        assert_eq!(sizes, vec![0.0, 500.0, 0.0]);
    }

    #[test]
    fn a_drag_moves_room_across_the_handle_within_the_ranges() {
        let panels = [
            sidebar(),
            ResizablePanel::new().size_range(200.0..=f32::INFINITY),
        ];
        let start = [240.0, 600.0];
        assert_eq!(drag_sizes(&panels, &start, 0, 1, 60.0), vec![300.0, 540.0]);
        // The sidebar stops at its greatest size.
        assert_eq!(drag_sizes(&panels, &start, 0, 1, 400.0), vec![480.0, 360.0]);
        // And at its least.
        assert_eq!(
            drag_sizes(&panels, &start, 0, 1, -200.0),
            vec![100.0, 740.0]
        );
    }

    #[test]
    fn a_fixed_panel_gives_room_only_to_its_own_handle() {
        let panels = [
            ResizablePanel::new()
                .size(200.0)
                .fixed()
                .size_range(100.0..=400.0),
            ResizablePanel::new().size(300.0).size_range(100.0..=600.0),
            ResizablePanel::new().size(300.0).size_range(300.0..=600.0),
        ];
        let start = [200.0, 300.0, 300.0];
        // Dragging the second handle left takes from the middle panel only.
        assert_eq!(
            drag_sizes(&panels, &start, 1, 2, -250.0),
            vec![200.0, 100.0, 500.0]
        );
        // Dragging the first one left shrinks the fixed panel beside it.
        assert_eq!(
            drag_sizes(&panels, &start, 0, 1, -50.0),
            vec![150.0, 350.0, 300.0]
        );
    }

    #[test]
    fn a_collapsible_panel_folds_below_half_its_least_size() {
        let panels = [sidebar().collapsible(), ResizablePanel::new()];
        let start = [240.0, 600.0];
        assert_eq!(
            drag_collapse(&panels, &start, &[false, false], 0, 1, -150.0),
            vec![false, false]
        );
        assert_eq!(
            drag_collapse(&panels, &start, &[false, false], 0, 1, -200.0),
            vec![true, false]
        );
        // Folded, it comes back once dragged out past half its least size.
        assert_eq!(
            drag_collapse(&panels, &[0.0, 840.0], &[true, false], 0, 1, 60.0),
            vec![false, false]
        );
    }

    #[test]
    fn a_yielding_panel_gives_way_and_says_so() {
        assert_eq!(yield_width(300.0, 200.0..=500.0, 800.0), (300.0, false));
        assert_eq!(yield_width(300.0, 200.0..=500.0, 250.0), (250.0, true));
        assert_eq!(yield_width(300.0, 200.0..=500.0, 100.0), (200.0, true));
    }

    #[test]
    fn the_indicator_grows_with_engagement() {
        assert_eq!(indicator(HandleState::Idle).0, 0.0);
        assert!(indicator(HandleState::Hovered).0 < indicator(HandleState::Pressed).0);
        assert!(indicator(HandleState::Pressed).0 < indicator(HandleState::Dragging).0);
    }

    #[test]
    fn panels_fill_the_group_with_a_line_between() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            ui.allocate_ui(egui::Vec2::new(401.0, 100.0), |ui| {
                ResizablePanelGroup::horizontal("split")
                    .panel(ResizablePanel::new().size(150.0))
                    .panel(ResizablePanel::new())
                    .show(ui, |ui, _| rects.push(ui.max_rect()));
            });
        });
        assert_eq!(rects.len(), 2);
        assert_eq!(rects[0].width(), 150.0);
        assert_eq!(rects[1].width(), 250.0);
        assert_eq!(rects[1].left() - rects[0].right(), 1.0);
    }

    #[test]
    fn only_plain_arrows_move_a_focused_handle() {
        let ctx = egui::Context::default();
        let delta = |modifiers| {
            let mut delta = 0.0;
            let input = egui::RawInput {
                events: vec![crate::keys::press(egui::Key::ArrowRight, modifiers)],
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(8.0, 100.0));
                let handle = ui.interact(rect, egui::Id::NULL.with("handle"), Sense::click());
                handle.request_focus();
                delta = ResizeHandle::key_delta(&handle, ResizableAxis::Horizontal);
            });
            delta
        };
        delta(egui::Modifiers::NONE);
        assert_eq!(delta(egui::Modifiers::SHIFT), 0.0);
        assert_eq!(delta(egui::Modifiers::ALT), 0.0);
        assert_eq!(delta(egui::Modifiers::NONE), KEY_STEP);
    }
}
