//! What a test app tells its spacing checks about its layout: which
//! controls sit in one row, which items are stacked, and the padding of
//! each panel. The app records the rectangles its widgets returned, as any
//! app holds them; in the gallery the record is thrown away.

use eframe::egui::{Rect, Response};

/// How the items of a [`Line`] relate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineKind {
    /// Controls of one size side by side: one height, one centre line,
    /// their text on one line of capitals.
    Controls,
    /// Mixed items side by side (an avatar beside a name, a slider beside
    /// its value): one centre line, any heights.
    Centred,
    /// Texts side by side that may wrap (a caption beside a paragraph):
    /// their first lines on one line of capitals.
    Capitals,
}

/// Items side by side.
#[cfg_attr(not(test), allow(dead_code, reason = "read by the spacing checks"))]
pub(crate) struct Line {
    pub(crate) name: String,
    pub(crate) kind: LineKind,
    pub(crate) items: Vec<Rect>,
    /// Whether the gaps between the items are the app's own choice from
    /// the look's scale, so the checks hold them to it.
    pub(crate) gaps: bool,
}

/// Items stacked top to bottom, each gap a step of the look's scale.
#[cfg_attr(not(test), allow(dead_code, reason = "read by the spacing checks"))]
pub(crate) struct Stack {
    pub(crate) name: String,
    pub(crate) items: Vec<Rect>,
}

/// A panel and the content inside it: its padding is a step of the scale,
/// and a panel of the same role pads alike in every app.
#[cfg_attr(not(test), allow(dead_code, reason = "read by the spacing checks"))]
pub(crate) struct Inset {
    pub(crate) role: &'static str,
    pub(crate) outer: Rect,
    pub(crate) content: Rect,
}

/// Everything one frame of a test app recorded.
#[derive(Default)]
pub(crate) struct Probe {
    pub(crate) lines: Vec<Line>,
    pub(crate) stacks: Vec<Stack>,
    pub(crate) insets: Vec<Inset>,
}

impl Probe {
    /// Controls of one size in a row, laid out by the app with gaps from
    /// the scale.
    pub(crate) fn controls<'a>(
        &mut self,
        name: impl Into<String>,
        items: impl IntoIterator<Item = &'a Response>,
    ) {
        self.line(name, LineKind::Controls, items, true);
    }

    /// Controls of one size in a row a component laid out (a toolbar, a
    /// title bar): one height and centre, gaps the component's own.
    pub(crate) fn bar<'a>(
        &mut self,
        name: impl Into<String>,
        items: impl IntoIterator<Item = &'a Response>,
    ) {
        self.line(name, LineKind::Controls, items, false);
    }

    /// Mixed items in a row sharing a centre line.
    pub(crate) fn centred<'a>(
        &mut self,
        name: impl Into<String>,
        items: impl IntoIterator<Item = &'a Response>,
    ) {
        self.line(name, LineKind::Centred, items, false);
    }

    fn line<'a>(
        &mut self,
        name: impl Into<String>,
        kind: LineKind,
        items: impl IntoIterator<Item = &'a Response>,
        gaps: bool,
    ) {
        self.lines.push(Line {
            name: name.into(),
            kind,
            items: items.into_iter().map(|response| response.rect).collect(),
            gaps,
        });
    }

    /// Texts side by side whose first lines share their capitals.
    pub(crate) fn capitals<'a>(
        &mut self,
        name: impl Into<String>,
        items: impl IntoIterator<Item = &'a Response>,
    ) {
        self.line(name, LineKind::Capitals, items, false);
    }

    /// Items stacked top to bottom with gaps from the scale.
    pub(crate) fn stack(&mut self, name: impl Into<String>, items: impl IntoIterator<Item = Rect>) {
        self.stacks.push(Stack {
            name: name.into(),
            items: items.into_iter().collect(),
        });
    }

    /// A panel of `role` and the rectangle its content filled.
    pub(crate) fn inset(&mut self, role: &'static str, outer: Rect, content: Rect) {
        self.insets.push(Inset {
            role,
            outer,
            content,
        });
    }
}
