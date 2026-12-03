//! Button groups: buttons joined into one outlined strip, as gpui-kit's
//! `ButtonGroup`.

use egui::{Response, Role, Sense, Ui, WidgetInfo};

use crate::button::{Corners, Edges};
use crate::{Button, ButtonStyle, Size, Tint};

/// Buttons joined edge to edge, with only the outer corners rounded and
/// one line between neighbours. With [`ButtonGroup::selection`] it is a
/// toggle group: clicking a button selects it, alone or, with
/// [`ButtonGroup::multiple`], alongside the others.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, selection: &mut Vec<usize>) {
/// use fastframe_ui::{Button, ButtonGroup, button_styles};
///
/// ui.add(
///     ButtonGroup::new()
///         .style(&button_styles::Outline)
///         .button(Button::new("Left"))
///         .button(Button::new("Centre"))
///         .button(Button::new("Right"))
///         .selection(selection),
/// );
/// # }
/// ```
#[must_use = "add it with `ui.add(group)` or `group.show(ui)`"]
pub struct ButtonGroup<'a> {
    buttons: Vec<Button<'a>>,
    selection: Option<&'a mut Vec<usize>>,
    multiple: bool,
    vertical: bool,
    compact: bool,
    style: Option<&'a (dyn ButtonStyle + 'static)>,
    tint: Option<Tint>,
    size: Option<Size>,
    disabled: bool,
}

impl<'a> std::fmt::Debug for ButtonGroup<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ButtonGroup").finish_non_exhaustive()
    }
}

/// What [`ButtonGroup::show`] returns.
#[derive(Debug)]
pub struct ButtonGroupResponse {
    /// The whole group; changed when the selection changed.
    pub response: Response,
    /// The index of the button clicked this frame.
    pub clicked: Option<usize>,
}

impl Default for ButtonGroup<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> ButtonGroup<'a> {
    /// An empty horizontal group.
    pub fn new() -> Self {
        Self {
            buttons: Vec::new(),
            selection: None,
            multiple: false,
            vertical: false,
            compact: false,
            style: None,
            tint: None,
            size: None,
            disabled: false,
        }
    }

    /// Adds a button.
    pub fn button(mut self, button: Button<'a>) -> Self {
        self.buttons.push(button);
        self
    }

    /// Adds several buttons.
    pub fn buttons(mut self, buttons: impl IntoIterator<Item = Button<'a>>) -> Self {
        self.buttons.extend(buttons);
        self
    }

    /// Keeps the indices of the selected buttons in `selection`, drawing
    /// them pressed in and updating it on clicks.
    pub fn selection(mut self, selection: &'a mut Vec<usize>) -> Self {
        self.selection = Some(selection);
        self
    }

    /// Lets several buttons be selected at once; a click then toggles one.
    /// Off by default: a click selects that button alone.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Stacks the buttons top to bottom, as wide as the widest, when
    /// `vertical`.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// Tighter padding on every button.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Draws every button with `style`.
    pub fn style(mut self, style: &'a (dyn ButtonStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// Draws every button in `tint`.
    pub fn tint(mut self, tint: Tint) -> Self {
        self.tint = Some(tint);
        self
    }

    /// The size of every button.
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Greys every button out and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows the group.
    pub fn show(self, ui: &mut Ui) -> ButtonGroupResponse {
        let count = self.buttons.len();
        let vertical = self.vertical;
        let selection = self.selection;
        let mut buttons: Vec<Button<'a>> = self
            .buttons
            .into_iter()
            .enumerate()
            .map(|(index, mut button)| {
                if let Some(size) = self.size {
                    button = button.size(size);
                }
                if let Some(style) = self.style {
                    button = button.style(style);
                }
                if let Some(tint) = self.tint {
                    button = button.tint(tint);
                }
                if self.compact {
                    button = button.compact();
                }
                if self.disabled {
                    button = button.disabled(true);
                }
                if let Some(selection) = &selection {
                    button = button.selected(selection.contains(&index));
                }
                let (corners, edges) = joins(index, count, vertical);
                button.corners(corners).edges(edges)
            })
            .collect();
        // Whole points, so the shared lines land on pixels; one width for
        // a column.
        let widths: Vec<f32> = buttons
            .iter()
            .map(|button| button.desired_size(ui).x.ceil())
            .collect();
        let widest = widths.iter().copied().fold(0.0, f32::max);
        // The row's height without laying the labels out again: a button
        // is its size's control height.
        let controls = crate::tokens(ui.ctx()).shape.controls;
        let height = buttons
            .iter()
            .map(|button| controls.heights[button.resolved_size(ui.ctx())])
            .fold(0.0, f32::max);
        buttons = buttons
            .into_iter()
            .zip(&widths)
            .map(|(button, &width)| button.min_width(if vertical { widest } else { width }))
            .collect();

        let mut clicked = None;
        let id = ui.next_auto_id();
        let add = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            for (index, button) in buttons.into_iter().enumerate() {
                if ui.add(button).clicked() {
                    clicked = Some(index);
                }
            }
        };
        let rect = if vertical {
            ui.vertical(add).response.rect
        } else {
            crate::paint::row(ui, height, add).response.rect
        };
        let mut response = ui.interact(rect, id, Sense::hover());
        response.widget_info(|| WidgetInfo::new(Role::Group));
        if let (Some(index), Some(selection)) = (clicked, selection) {
            let before = selection.clone();
            select(selection, index, self.multiple);
            if *selection != before {
                response.mark_changed();
            }
        }
        ButtonGroupResponse { response, clicked }
    }
}

impl egui::Widget for ButtonGroup<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response
    }
}

/// Selects button `index`: alone, or toggled among the others when
/// `multiple`.
pub(crate) fn select(selection: &mut Vec<usize>, index: usize, multiple: bool) {
    if !multiple {
        selection.clear();
        selection.push(index);
    } else if let Some(position) = selection.iter().position(|&item| item == index) {
        selection.remove(position);
    } else {
        selection.push(index);
    }
}

/// Which corners round and which edges draw for button `index` of
/// `count`, as gpui-kit joins them: the first keeps all its edges, each
/// later one drops the edge it shares with the one before, and only the
/// group's outer corners round.
pub(crate) fn joins(index: usize, count: usize, vertical: bool) -> (Corners, Edges) {
    if count <= 1 {
        return (Corners::ALL, Edges::ALL);
    }
    let first = index == 0;
    let last = index + 1 == count;
    let corners = Corners {
        top_left: first,
        top_right: if vertical { first } else { last },
        bottom_left: if vertical { last } else { first },
        bottom_right: last,
    };
    let edges = if first {
        Edges::ALL
    } else {
        Edges {
            left: vertical,
            top: !vertical,
            right: true,
            bottom: true,
        }
    };
    (corners, edges)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_selection_moves() {
        let mut selection = vec![1];
        select(&mut selection, 0, false);
        assert_eq!(selection, vec![0]);
        select(&mut selection, 0, false);
        assert_eq!(selection, vec![0]);
    }

    #[test]
    fn a_multiple_selection_toggles() {
        let mut selection = vec![1];
        select(&mut selection, 0, true);
        assert_eq!(selection, vec![1, 0]);
        select(&mut selection, 1, true);
        assert_eq!(selection, vec![0]);
    }

    #[test]
    fn only_the_outer_corners_round() {
        let (first, _) = joins(0, 3, false);
        assert!(first.top_left && first.bottom_left && !first.top_right && !first.bottom_right);
        let (middle, _) = joins(1, 3, false);
        assert_eq!(
            middle,
            Corners {
                top_left: false,
                top_right: false,
                bottom_left: false,
                bottom_right: false
            }
        );
        let (last, _) = joins(2, 3, true);
        assert!(last.bottom_left && last.bottom_right && !last.top_left && !last.top_right);
        assert_eq!(joins(0, 1, false), (Corners::ALL, Edges::ALL));
    }

    #[test]
    fn neighbours_share_one_line() {
        assert_eq!(joins(0, 3, false).1, Edges::ALL);
        let (_, horizontal) = joins(1, 3, false);
        assert!(!horizontal.left && horizontal.top && horizontal.right);
        let (_, vertical) = joins(2, 3, true);
        assert!(!vertical.top && vertical.left && vertical.bottom);
    }

    #[test]
    fn buttons_touch_and_a_column_is_as_wide_as_its_widest() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            let row = ui.add(
                ButtonGroup::new()
                    .button(Button::new("One"))
                    .button(Button::new("Two")),
            );
            let column = ui.add(
                ButtonGroup::new()
                    .vertical(true)
                    .button(Button::new("A"))
                    .button(Button::new("A much longer label")),
            );
            rects.push((row.rect, column.rect));
        });
        let (row, column) = rects[0];
        assert_eq!(row.height(), 36.0);
        assert_eq!(column.height(), 72.0);
    }
}
