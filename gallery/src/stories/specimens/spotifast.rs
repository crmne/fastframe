//! Spotifast's own components, on synthetic songs and painted covers, in
//! fastframe-ui's theme: what the app draws that gpui-kit has no
//! counterpart for.

use super::super::Story;

mod effects;
mod infra;
mod kit;
mod lists;
mod media;
mod text;

/// The specimens, one story each.
pub(crate) const STORIES: &[Story] = &[
    media::CARD,
    media::SKIN_CARDS,
    media::VISUALISER,
    media::LIGHTBOX,
    media::COVER_FALLBACK,
    lists::DRAG_GHOST,
    lists::REORDER,
    lists::DRAG_AUTOSCROLL,
    lists::ROW_SELECTION,
    lists::LOAD_MORE,
    lists::MIDDLE_AUTOSCROLL,
    lists::CHIP_ROW,
    text::SECTION_MARKER,
    text::COUNTDOWN,
    text::FONT_ROLES,
    effects::DROP_SHADOW,
    effects::GRADIENT,
    effects::HEADER_WASH,
    effects::EASED_TINT,
    effects::LISTENING_BARS,
    effects::COLOR_BLEND,
    infra::FOCUS_RING,
    infra::REDUCED_MOTION,
    infra::REPAINT_PACING,
    infra::WHEEL_NOTCHES,
];

/// What these specimens hold between frames.
#[derive(Default)]
pub(crate) struct State {
    media: media::State,
    lists: lists::State,
    text: text::State,
    effects: effects::State,
    infra: infra::State,
}
