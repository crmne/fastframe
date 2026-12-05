//! Specimens: components our apps already draw that fastframe-ui has no
//! counterpart for yet, copied from each app onto synthetic data and
//! fastframe-ui's theme, to decide which become fastframe-ui components.
//! They are not part of fastframe-ui's API and stay off the docs site.

use super::Story;

pub(crate) mod solco;
pub(crate) mod spotifast;
pub(crate) mod tonepush;
pub(crate) mod zapfast;

/// Each app's specimens, in the gallery's order.
pub(crate) const APPS: &[(&str, &[Story])] = &[
    ("ZapFast", zapfast::STORIES),
    ("Spotifast", spotifast::STORIES),
    ("TonePush", tonepush::STORIES),
    ("Solco", solco::STORIES),
];

/// What the specimens' controls hold between frames.
#[derive(Default)]
pub(crate) struct State {
    pub(crate) zapfast: zapfast::State,
    pub(crate) spotifast: spotifast::State,
    pub(crate) tonepush: tonepush::State,
    pub(crate) solco: solco::State,
}
