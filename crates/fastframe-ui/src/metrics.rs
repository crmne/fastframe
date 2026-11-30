//! The look's measurements for the components without a style of their
//! own: how tall their rows are, how much padding their surfaces have and
//! how round their corners are.
//!
//! A look's [`Shape::metrics`](crate::Shape::metrics) holds them. The
//! defaults are gpui-kit's, so the shadcn look draws as gpui-kit does; a
//! [`Look`](crate::Look) sets its own, as
//! [`Look::fastframe`](crate::Look::fastframe) does. Colours stay in the
//! theme, shadows in [`Elevation`](crate::Elevation) and text in
//! [`TextStyles`](crate::TextStyles); what is here is the geometry.
//!
//! ```
//! use fastframe_ui::metrics::Corner;
//!
//! let mut shape = fastframe_ui::Shape::default();
//! // Rounded list rows a few points in from the list's edges.
//! shape.metrics.list_row.radius = Corner::Radius(1.0);
//! shape.metrics.list_row.inset = 4.0;
//! let look = fastframe_ui::Look::new("Rounded rows", shape.clone(), shape);
//! ```

use egui::{Vec2, vec2};

use crate::{Size, Tokens};

/// A corner radius as a look sets it: relative to the look's radii, so it
/// follows a theme file that changes them, or fixed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Corner {
    /// This many times the look's [`radius`](crate::Shape::radius).
    Radius(f32),
    /// This many times the look's [`radius_lg`](crate::Shape::radius_lg).
    LargeRadius(f32),
    /// A fixed radius, in points.
    Points(f32),
    /// Half the shorter side: a pill, or a circle on a square.
    Pill,
}

impl Corner {
    /// Square corners.
    pub const NONE: Self = Self::Points(0.0);

    /// The radius in points for a shape `height` points tall (its shorter
    /// side) in `theme`.
    #[must_use]
    pub fn resolve(self, theme: &Tokens, height: f32) -> f32 {
        match self {
            Self::Radius(times) => theme.shape.radius * times,
            Self::LargeRadius(times) => theme.shape.radius_lg * times,
            Self::Points(points) => points,
            Self::Pill => height / 2.0,
        }
    }
}

/// How a row in a list, tree, sidebar or palette is laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowMetrics {
    /// The row's height (its least height, for rows that grow with their
    /// content), in points.
    pub height: f32,
    /// The space between the row's edges and its content: across, then
    /// down.
    pub padding: Vec2,
    /// The corners of the row's hover and selection fill.
    pub radius: Corner,
    /// How far the row's fill sits in from the list's sides, in points:
    /// zero for rows that run edge to edge.
    pub inset: f32,
}

/// The padding and corners of a surface: a tooltip, a popover, a dialog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceMetrics {
    /// The space inside the surface's edge: across, then down.
    pub padding: Vec2,
    /// The surface's corners.
    pub radius: Corner,
}

impl SurfaceMetrics {
    /// The padding as an egui margin, rounded to whole points.
    #[must_use]
    pub fn margin(&self) -> egui::Margin {
        let clamp = |value: f32| value.round().clamp(0.0, 127.0) as i8;
        egui::Margin::symmetric(clamp(self.padding.x), clamp(self.padding.y))
    }
}

/// A table's rows and cells at each [`Size`], indexed
/// `[XSmall, Small, Medium, Large]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableMetrics {
    /// The height of a row, the header and the footer.
    pub row_heights: [f32; 4],
    /// The space inside a cell: across, then down.
    pub cell_paddings: [Vec2; 4],
    /// The corners of a bordered table.
    pub radius: Corner,
}

impl TableMetrics {
    /// The row height and cell padding at `size`.
    #[must_use]
    pub fn at(&self, size: Size) -> (f32, Vec2) {
        (
            self.row_heights[size as usize],
            self.cell_paddings[size as usize],
        )
    }
}

/// A calendar's day cells at each [`Size`], indexed
/// `[XSmall, Small, Medium, Large]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalendarMetrics {
    /// The side of a day's square cell, in points.
    pub cells: [f32; 4],
    /// The corners of a day's fill, by size.
    pub radii: [Corner; 4],
}

/// A slider's track and thumb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderMetrics {
    /// The thickness of the bar, in points.
    pub bar: f32,
    /// The thumb's diameter, in points.
    pub thumb: f32,
    /// How tall (or, standing up, wide) the slider is: the room the thumb
    /// has to be grabbed in.
    pub track: f32,
}

/// The look's measurements for the components without a style of their
/// own. See the [module](self).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// How far a window's content sits in from the edges of the pane
    /// holding it, in points: the first and last items of a toolbar, a
    /// title bar and a status bar, a tab strip, the fill of a sidebar's
    /// rows and its header, a list row's content and a page's padding
    /// all start this far in, so their edges line up down a window. An
    /// item's edge is its box (a field's or button's outline, a row's
    /// fill), or its text when it has none. 12 points.
    pub content_inset: f32,
    /// The space left and right of the text in a combobox's or a menu
    /// picker's field, by [`Size`] (`[XSmall, Small, Medium, Large]`):
    /// 4, 8, 10 and 12.
    pub field_paddings: [f32; 4],
    /// The space inside a bordered
    /// [`DescriptionList`](crate::DescriptionList)'s cells, by [`Size`]:
    /// 4 by 2 when small or extra small, 8 by 4, and 12 by 6 when large.
    pub description_cell_paddings: [Vec2; 4],
    /// A [`List`](crate::List) row: 28 points at least, 12 by 4 of
    /// padding, edge to edge with square corners.
    pub list_row: RowMetrics,
    /// A [`Tree`](crate::Tree) row: 28 points, 12 by 4 of padding before
    /// its indent, the look's radius.
    pub tree_row: RowMetrics,
    /// How far each level of a tree is indented, in points (16).
    pub tree_indent: f32,
    /// A sidebar's menu row: 28 points, 8 across, the look's radius, 12
    /// in from the sidebar's sides (its padding, the look's
    /// [`content_inset`](Self::content_inset); 8 when collapsed to a
    /// rail).
    pub sidebar_row: RowMetrics,
    /// A [`Command`](crate::Command) palette's row: 32 points, 8 across.
    /// Its `radius` is the palette's own corners (the large radius); the
    /// rows take them less the palette's padding, so the curves stay
    /// concentric.
    pub command_row: RowMetrics,
    /// A table's rows and cells.
    pub table: TableMetrics,
    /// A [`Tooltip`](crate::Tooltip): 8 by 2 of padding, the look's
    /// radius.
    pub tooltip: SurfaceMetrics,
    /// A [`Popover`](crate::Popover) and a hover card: 12 of padding, the
    /// look's radius.
    pub popover: SurfaceMetrics,
    /// A [`Dialog`](crate::Dialog) and an alert dialog: 16 of padding
    /// unless the dialog sets its own, the large radius.
    pub dialog: SurfaceMetrics,
    /// A [`Sheet`](crate::Sheet)'s header and footer: 16 across, 12 down.
    pub sheet: SurfaceMetrics,
    /// A notification (toast): 16 by 14 of padding, the large radius.
    pub notification: SurfaceMetrics,
    /// A settings group's card: 16 of padding, the look's radius on its
    /// search field.
    pub settings: SurfaceMetrics,
    /// An empty state: 24 of padding, its dashed edge twice the look's
    /// radius.
    pub empty: SurfaceMetrics,
    /// A calendar's day cells.
    pub calendar: CalendarMetrics,
    /// A [`Slider`](crate::Slider).
    pub slider: SliderMetrics,
}

impl Default for Metrics {
    /// gpui-kit's measurements.
    fn default() -> Self {
        Self {
            content_inset: 12.0,
            field_paddings: [4.0, 8.0, 10.0, 12.0],
            description_cell_paddings: [
                vec2(4.0, 2.0),
                vec2(4.0, 2.0),
                vec2(8.0, 4.0),
                vec2(12.0, 6.0),
            ],
            list_row: RowMetrics {
                height: 28.0,
                padding: vec2(12.0, 4.0),
                radius: Corner::NONE,
                inset: 0.0,
            },
            tree_row: RowMetrics {
                height: 28.0,
                padding: vec2(12.0, 4.0),
                radius: Corner::Radius(1.0),
                inset: 0.0,
            },
            tree_indent: 16.0,
            sidebar_row: RowMetrics {
                height: 28.0,
                padding: vec2(8.0, 0.0),
                radius: Corner::Radius(1.0),
                inset: 12.0,
            },
            command_row: RowMetrics {
                height: 32.0,
                padding: vec2(8.0, 0.0),
                radius: Corner::LargeRadius(1.0),
                inset: 0.0,
            },
            table: TableMetrics {
                row_heights: [26.0, 30.0, 32.0, 40.0],
                cell_paddings: [
                    vec2(4.0, 2.0),
                    vec2(6.0, 3.0),
                    vec2(8.0, 4.0),
                    vec2(12.0, 8.0),
                ],
                radius: Corner::Radius(1.0),
            },
            tooltip: SurfaceMetrics {
                padding: vec2(8.0, 2.0),
                radius: Corner::Radius(1.0),
            },
            popover: SurfaceMetrics {
                padding: vec2(12.0, 12.0),
                radius: Corner::Radius(1.0),
            },
            dialog: SurfaceMetrics {
                padding: vec2(16.0, 16.0),
                radius: Corner::LargeRadius(1.0),
            },
            sheet: SurfaceMetrics {
                padding: vec2(16.0, 12.0),
                radius: Corner::NONE,
            },
            notification: SurfaceMetrics {
                padding: vec2(16.0, 14.0),
                radius: Corner::LargeRadius(1.0),
            },
            settings: SurfaceMetrics {
                padding: vec2(16.0, 16.0),
                radius: Corner::Radius(1.0),
            },
            empty: SurfaceMetrics {
                padding: vec2(24.0, 24.0),
                radius: Corner::Radius(2.0),
            },
            calendar: CalendarMetrics {
                cells: [28.0, 28.0, 32.0, 40.0],
                radii: [
                    Corner::Radius(0.5),
                    Corner::Radius(0.5),
                    Corner::Radius(1.0),
                    Corner::Radius(2.0),
                ],
            },
            slider: SliderMetrics {
                bar: 6.0,
                thumb: 16.0,
                track: 24.0,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_follow_the_theme_radii() {
        let mut theme = Tokens::light();
        theme.shape.radius = 4.0;
        theme.shape.radius_lg = 10.0;
        assert_eq!(Corner::Radius(0.5).resolve(&theme, 30.0), 2.0);
        assert_eq!(Corner::LargeRadius(1.0).resolve(&theme, 30.0), 10.0);
        assert_eq!(Corner::Points(3.0).resolve(&theme, 30.0), 3.0);
        assert_eq!(Corner::Pill.resolve(&theme, 30.0), 15.0);
        assert_eq!(Corner::NONE.resolve(&theme, 30.0), 0.0);
    }

    /// In every built-in look a sidebar's row fills and a list row's
    /// content start at the content inset, as the toolbars, title bar and
    /// pages do, so their edges line up down a window; and the inset is a
    /// step of the look's spacing.
    #[test]
    fn rows_line_up_with_the_content_inset() {
        for look in [
            crate::Look::shadcn(),
            crate::Look::fastframe(),
            crate::Look::signal(),
            crate::Look::studio(),
        ] {
            for shape in [&look.light, &look.dark] {
                let metrics = shape.metrics;
                let inset = metrics.content_inset;
                assert_eq!(metrics.sidebar_row.inset, inset, "{}", look.name);
                assert_eq!(
                    metrics.list_row.inset + metrics.list_row.padding.x,
                    inset,
                    "{}",
                    look.name
                );
                assert!(shape.spacing.scale().contains(&inset), "{}", look.name);
            }
        }
    }

    #[test]
    fn the_defaults_are_gpui_kits() {
        let metrics = Tokens::dark().shape.metrics;
        assert_eq!(metrics, Metrics::default());
        assert_eq!(metrics.table.at(Size::Medium), (32.0, vec2(8.0, 4.0)));
        assert_eq!(metrics.list_row.height, 28.0);
        assert_eq!(metrics.tooltip.margin(), egui::Margin::symmetric(8, 2));
    }
}
