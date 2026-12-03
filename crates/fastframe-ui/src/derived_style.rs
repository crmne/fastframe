//! Styles derived from a `Ui`'s own once a pass, rather than copied for
//! every row that changes the same setting.

use std::hash::{BuildHasher as _, Hash};
use std::sync::{Arc, LazyLock};

use egui::{Id, Style, Ui};

/// The styles derived this pass: each from the style it was derived from
/// (held, so no other style takes its address) and the caller's key.
#[derive(Clone, Default)]
struct Derived {
    pass: u64,
    styles: Vec<(Arc<Style>, u64, Arc<Style>)>,
}

/// Gives `ui` its own style changed by `edit`, as `edit(ui.style_mut())`
/// would, but shared with every caller this pass that asks with the same
/// `key` from the same style. [`Ui::style_mut`] copies the whole style
/// (its map of text styles too) whenever the style is shared, as a child's
/// is with its parent, and a list asks for a change on every row.
///
/// `key` must name everything `edit` reads besides the style.
pub(crate) fn set_derived_style(ui: &mut Ui, key: impl Hash, edit: impl FnOnce(&mut Style)) {
    let style = derived_style(ui, key, edit);
    ui.set_style(style);
}

/// `ui`'s style changed by `edit`, shared as [`set_derived_style`] shares
/// it, for a child to be built with.
pub(crate) fn derived_style(ui: &Ui, key: impl Hash, edit: impl FnOnce(&mut Style)) -> Arc<Style> {
    static ID: LazyLock<Id> = LazyLock::new(|| Id::unique("fastframe_ui::derived_styles"));
    let id = *ID;
    let key = std::hash::BuildHasherDefault::<std::collections::hash_map::DefaultHasher>::default()
        .hash_one(key);
    let pass = ui.ctx().cumulative_pass_nr();
    let base = ui.style();
    let found = ui.ctx().data(|data| {
        let derived = data.get_temp::<Arc<Derived>>(id)?;
        if derived.pass != pass {
            return None;
        }
        derived
            .styles
            .iter()
            .find(|(from, at, _)| *at == key && Arc::ptr_eq(from, base))
            .map(|(_, _, style)| Arc::clone(style))
    });
    if let Some(style) = found {
        return style;
    }
    let base = Arc::clone(base);
    let mut style = Style::clone(&base);
    edit(&mut style);
    let style = Arc::new(style);
    ui.ctx().data_mut(|data| {
        let derived = Arc::make_mut(data.get_temp_mut_or_default::<Arc<Derived>>(id));
        if derived.pass != pass {
            derived.pass = pass;
            derived.styles.clear();
        }
        derived.styles.push((base, key, Arc::clone(&style)));
    });
    style
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows that change the same setting share one style, the same as
    /// changing it on each would give; another key gets its own.
    #[test]
    fn rows_share_one_derived_style() {
        crate::test_ui(|ui| {
            let mut styles = Vec::new();
            for _ in 0..3 {
                ui.scope(|ui| {
                    set_derived_style(ui, ("gap", 3_u32), |style| {
                        style.spacing.item_spacing.x = 3.0;
                    });
                    styles.push(Arc::clone(ui.style()));
                });
            }
            assert!(Arc::ptr_eq(&styles[0], &styles[1]));
            assert!(Arc::ptr_eq(&styles[1], &styles[2]));
            let mut expected = Style::clone(ui.style());
            expected.spacing.item_spacing.x = 3.0;
            assert_eq!(*styles[0], expected);
            ui.scope(|ui| {
                set_derived_style(ui, ("gap", 5_u32), |style| {
                    style.spacing.item_spacing.x = 5.0;
                });
                assert_eq!(ui.spacing().item_spacing.x, 5.0);
                assert!(!Arc::ptr_eq(ui.style(), &styles[0]));
            });
        });
    }
}
