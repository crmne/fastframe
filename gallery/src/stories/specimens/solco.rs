//! Specimens from Solco: its general components that the built-in set has
//! no counterpart for, copied from `~/Code/solco` onto a made-up library and
//! fastframe-ui's theme (Solco's palette roles read from the theme fields
//! `Colors::from_base` maps them to).

use super::super::Story;

pub(crate) mod choices;
mod lists;
mod misc;
pub(crate) mod palette;
mod query;
mod track;
mod waveform;

/// The specimens, one story each.
pub(crate) const STORIES: &[Story] = &[
    query::STORY,
    misc::VALUE_SCALE,
    waveform::WAVEFORM,
    waveform::OVERVIEW,
    waveform::ROW_PREVIEW,
    waveform::TIMELINE,
    lists::SELECTION,
    lists::STABLE,
    lists::PRESETS,
    misc::CAPTION,
    misc::READOUT,
    misc::PANEL_EDGES,
    misc::LAYOUT_GUARDS,
    misc::FONT_ROLES,
];

/// What these specimens hold between frames.
#[derive(Default)]
pub(crate) struct State {
    query: query::State,
    waveform: waveform::State,
    lists: lists::State,
    misc: misc::State,
}
