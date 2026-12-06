//! Modifiers on any element's [`Response`], as SwiftUI's view modifiers:
//! a badge, a tooltip, dragging it and dropping onto it.
//!
//! ```
//! # fn ui(ui: &mut egui::Ui) {
//! use fastframe_ui::{Button, ResponseExt};
//!
//! ui.add(Button::new("Inbox")).badge(ui, 3).help("Unread mail");
//! # }
//! ```
//!
//! Each costs a few comparisons a frame until it has something to draw:
//! a badge with a count, a tooltip under a resting pointer, a drag under
//! way.

use std::any::Any;
use std::sync::Arc;

use egui::{CursorIcon, DragAndDrop, Response, Ui, WidgetText};

use crate::drag::{self, DropState};
use crate::{Badge, Tooltip};

/// Modifiers on an element's [`Response`]. Each returns the response, so
/// they chain.
pub trait ResponseExt: Sized {
    /// A count on the element's top right corner, as
    /// [`Badge::count`](crate::Badge::count): hidden at zero, "99+" above
    /// 99, like SwiftUI's `.badge(_:)`.
    fn badge(self, ui: &Ui, count: usize) -> Self;

    /// A small dot on the element's top right corner, as
    /// [`Badge::dot`](crate::Badge::dot): something new, no count.
    fn badge_dot(self, ui: &Ui) -> Self;

    /// Describes the element in a [`Tooltip`] while the pointer rests on
    /// it, like SwiftUI's `.help(_:)`.
    fn help(self, text: impl Into<WidgetText>) -> Self;

    /// Lets the element be dragged, carrying `payload`, with `preview`
    /// drawn in the drag ghost beside the pointer, like SwiftUI's
    /// `.draggable(_:preview:)`. The element must sense drags
    /// ([`egui::Sense::drag`] or [`egui::Sense::click_and_drag`]).
    ///
    /// The payload is handed over when the drag starts; `preview` runs
    /// only while this element is being dragged.
    fn draggable<T: Any + Send + Sync>(self, payload: T, preview: impl FnOnce(&mut Ui)) -> Self;

    /// Makes the element a place to drop a `T`, like SwiftUI's
    /// `.dropDestination(for:)`: highlighted in the [`DragStyle`](crate::DragStyle)
    /// while a `T` is being dragged, brighter while the pointer is over
    /// it. Returns the payload when one is dropped on it this frame.
    fn drop_target<T: Any + Send + Sync>(&self, ui: &Ui) -> Option<Arc<T>>;

    /// [`drop_target`](Self::drop_target) that takes only the payloads
    /// `accepts` says yes to. A refused payload shows no highlight and is
    /// never dropped here.
    fn drop_target_if<T: Any + Send + Sync>(
        &self,
        ui: &Ui,
        accepts: impl FnOnce(&T) -> bool,
    ) -> Option<Arc<T>>;
}

impl ResponseExt for Response {
    fn badge(self, ui: &Ui, count: usize) -> Self {
        if count == 0 {
            return self;
        }
        Badge::new().count(count).attach(ui, self)
    }

    fn badge_dot(self, ui: &Ui) -> Self {
        Badge::new().dot().attach(ui, self)
    }

    fn help(self, text: impl Into<WidgetText>) -> Self {
        Tooltip::new(text).show(self)
    }

    fn draggable<T: Any + Send + Sync>(self, payload: T, preview: impl FnOnce(&mut Ui)) -> Self {
        if self.drag_started() {
            DragAndDrop::set_payload(&self.ctx, payload);
        }
        if self.dragged() && DragAndDrop::has_payload_of_type::<T>(&self.ctx) {
            self.ctx.set_cursor_icon(CursorIcon::Grabbing);
            drag::ghost_at_pointer(&self.ctx, None, preview);
        }
        self
    }

    fn drop_target<T: Any + Send + Sync>(&self, ui: &Ui) -> Option<Arc<T>> {
        self.drop_target_if::<T>(ui, |_| true)
    }

    fn drop_target_if<T: Any + Send + Sync>(
        &self,
        ui: &Ui,
        accepts: impl FnOnce(&T) -> bool,
    ) -> Option<Arc<T>> {
        // Nothing to draw or take unless a `T` is being dragged.
        let payload = DragAndDrop::payload::<T>(&self.ctx)?;
        let state = DropState {
            hovered: self.contains_pointer(),
            refused: !accepts(&payload),
        };
        drag::paint_drop(ui, self.rect, state);
        let released = self.ctx.input(|input| input.pointer.any_released());
        if state.hovered && !state.refused && released {
            DragAndDrop::take_payload::<T>(&self.ctx)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_badge_draws_nothing_and_keeps_the_response() {
        crate::test_ui(|ui| {
            let plain = ui.label("Inbox");
            let id = plain.id;
            let badged = plain.badge(ui, 0);
            assert_eq!(badged.id, id);
            assert!(ui.ctx().read_response(id.with("badge")).is_none());
        });
    }

    #[test]
    fn a_target_ignores_payloads_of_other_types() {
        crate::test_ui(|ui| {
            DragAndDrop::set_payload(ui.ctx(), 7_u32);
            let target = ui.label("Drop here");
            assert!(target.drop_target::<String>(ui).is_none());
            DragAndDrop::clear_payload(ui.ctx());
        });
    }
}
