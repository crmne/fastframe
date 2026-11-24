//! Specimens from TonePush (`~/Code/tonepush/crates/tonepush-gui`): its
//! components that gpui-kit has no counterpart for, copied onto synthetic
//! data and fastframe-ui's theme.

mod controls;
mod drag;
mod kit;
mod lists;
mod paint;
mod surfaces;

use super::super::Story;

/// The specimens, one story each.
pub(crate) const STORIES: &[Story] = &[
    controls::KNOB,
    controls::LED,
    controls::MOOD,
    controls::EDITABLE_TEXT,
    surfaces::WAVEFORM,
    drag::DRAG_GHOST,
    drag::DROP_ZONE,
    lists::SELECTION,
    lists::COLUMN_CHOOSER,
    lists::EDGE_FADE,
    surfaces::PAGE_HEAD,
    surfaces::CAPTION,
    surfaces::CALLOUT,
    surfaces::TIERS,
    surfaces::BASELINE,
    surfaces::PAINT,
    surfaces::DOTS,
    surfaces::PACED_SPINNER,
];

/// What these specimens hold between frames.
#[derive(Default)]
pub(crate) struct State {
    controls: controls::State,
    drag: drag::State,
    lists: lists::State,
    surfaces: surfaces::State,
}
