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
    /// Controls and avatars side by side in a bar (a title bar's
    /// account avatar beside its button): one height, one centre line.
    Bar,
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
    /// Which items take focus: controls (fields, buttons, pickers), which
    /// share a height with the controls beside them whatever the line.
    pub(crate) focusable: Vec<bool>,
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

/// What an [`Inset`] records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InsetKind {
    /// A panel the app pads: its padding is a step of the scale or one of
    /// the look's insets, a panel of the same role pads alike in every
    /// app, and its content starts on the look's text line (its content
    /// inset) in from its side; a page's starts the look's page inset in
    /// from its side and its top.
    Panel,
    /// A bar across a pane (a toolbar, a status bar): its first item
    /// starts, and its last ends, the look's bar inset from its sides.
    Bar,
    /// A bar whose start belongs to the platform (a title bar, after the
    /// traffic lights on macOS): its last item ends the look's bar inset
    /// from its side.
    Trailing,
}

/// A panel or bar and the content inside it.
#[cfg_attr(not(test), allow(dead_code, reason = "read by the spacing checks"))]
pub(crate) struct Inset {
    pub(crate) role: &'static str,
    pub(crate) kind: InsetKind,
    pub(crate) outer: Rect,
    pub(crate) content: Rect,
}

/// Everything one frame of a test app recorded.
#[derive(Default)]
pub(crate) struct Probe {
    pub(crate) lines: Vec<Line>,
    pub(crate) stacks: Vec<Stack>,
    pub(crate) insets: Vec<Inset>,
    /// Columns of controls that end on one right edge, by name: a
    /// settings page's switches, pickers and sliders.
    pub(crate) columns: std::collections::BTreeMap<String, Vec<Rect>>,
    /// Columns of items that start on one left edge, by name: the
    /// messages of a list's rows after a label of any width.
    pub(crate) left_columns: std::collections::BTreeMap<String, Vec<Rect>>,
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

    /// Controls and avatars side by side in a bar, which share a height
    /// and a centre line, an avatar as tall as the buttons beside it.
    pub(crate) fn bar_items<'a>(
        &mut self,
        name: impl Into<String>,
        items: impl IntoIterator<Item = &'a Response>,
    ) {
        self.line(name, LineKind::Bar, items, false);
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
        let items: Vec<&Response> = items.into_iter().collect();
        self.lines.push(Line {
            name: name.into(),
            kind,
            items: items.iter().map(|response| response.rect).collect(),
            focusable: items
                .iter()
                .map(|response| response.sense.is_focusable())
                .collect(),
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

    /// A control that ends on the right edge of column `name`, with the
    /// others recorded in it.
    pub(crate) fn right_edge(&mut self, name: &str, item: &Response) {
        self.columns
            .entry(name.to_owned())
            .or_default()
            .push(item.rect);
    }

    /// An item that starts on the left edge of column `name`, with the
    /// others recorded in it.
    pub(crate) fn left_edge(&mut self, name: &str, item: &Response) {
        self.left_columns
            .entry(name.to_owned())
            .or_default()
            .push(item.rect);
    }

    /// A panel of `role` and the rectangle its content filled.
    pub(crate) fn inset(&mut self, role: &'static str, outer: Rect, content: Rect) {
        self.insets.push(Inset {
            role,
            kind: InsetKind::Panel,
            outer,
            content,
        });
    }

    /// A bar across a pane (`outer`) and its items, the first and last
    /// of which line up with the pane's content.
    pub(crate) fn bar_edges<'a>(
        &mut self,
        role: &'static str,
        outer: Rect,
        items: impl IntoIterator<Item = &'a Response>,
    ) {
        self.edges(role, InsetKind::Bar, outer, items);
    }

    /// A bar whose start the platform owns, and its items, the last of
    /// which lines up with the content below.
    pub(crate) fn trailing_edge<'a>(
        &mut self,
        role: &'static str,
        outer: Rect,
        items: impl IntoIterator<Item = &'a Response>,
    ) {
        self.edges(role, InsetKind::Trailing, outer, items);
    }

    fn edges<'a>(
        &mut self,
        role: &'static str,
        kind: InsetKind,
        outer: Rect,
        items: impl IntoIterator<Item = &'a Response>,
    ) {
        let content = items
            .into_iter()
            .map(|response| response.rect)
            .fold(Rect::NOTHING, Rect::union);
        self.insets.push(Inset {
            role,
            kind,
            outer,
            content,
        });
    }
}
