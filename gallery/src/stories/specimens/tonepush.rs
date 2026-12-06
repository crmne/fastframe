//! Specimens from TonePush (`~/Code/tonepush/crates/tonepush-gui`): its
//! components that fastframe-ui has no counterpart for, copied onto
//! synthetic data and fastframe-ui's theme.

mod controls;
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
    surfaces::WAVEFORM,
    lists::SELECTION,
    lists::COLUMN_CHOOSER,
    surfaces::PAGE_HEAD,
    surfaces::CAPTION,
    surfaces::BASELINE,
    surfaces::PAINT,
    surfaces::DOTS,
    surfaces::PACED_SPINNER,
];

/// What these specimens hold between frames.
#[derive(Default)]
pub(crate) struct State {
    controls: controls::State,
    lists: lists::State,
    surfaces: surfaces::State,
}
