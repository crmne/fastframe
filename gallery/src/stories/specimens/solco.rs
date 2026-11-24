//! Specimens from Solco: its general components that gpui-kit has no
//! counterpart for, copied from `~/Code/solco` onto a made-up library and
//! fastframe-ui's theme (Solco's palette roles read from the theme fields
//! `Theme::from_base_colors` maps them to).

use super::super::Story;

mod choices;
mod lists;
mod misc;
mod palette;
mod query;
mod track;
mod tree;
mod waveform;

/// The specimens, one story each.
pub(crate) const STORIES: &[Story] = &[
    query::STORY,
    tree::RENAME,
    choices::TILES,
    choices::CARD,
    misc::VALUE_SCALE,
    waveform::WAVEFORM,
    waveform::OVERVIEW,
    waveform::ROW_PREVIEW,
    waveform::TIMELINE,
    tree::DROP,
    lists::SELECTION,
    lists::STABLE,
    lists::PRESETS,
    misc::RESPONSIVE,
    misc::CAPTION,
    misc::READOUT,
    misc::PANEL_EDGES,
    misc::ACTIVITY,
    misc::LAYOUT_GUARDS,
    misc::FONT_ROLES,
];

/// What these specimens hold between frames.
#[derive(Default)]
pub(crate) struct State {
    query: query::State,
    tree: tree::State,
    choices: choices::State,
    waveform: waveform::State,
    lists: lists::State,
    misc: misc::State,
}
