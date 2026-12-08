//! The Data & aesthetics card: the plot's inputs, drawn from its roles in `garnish-pipeline`'s plot catalog
//! ([`PlotKind::inputs`](garnish_app_viewmodels::session::PlotKind::inputs)): a column menu per input
//! (only columns of the kind it takes, its empty choice named by the role), chips for several
//! measures; then colour, palette and the plot's options.
//!
//! | File | What |
//! |---|---|
//! | `columns.rs` | the `columns` input as chips |
//! | `palette.rs` | the palette picker |
//! | `options.rs` | bins, stacking |

mod columns;
mod options;
mod palette;

use garnish_app_viewmodels::session::{ColumnKind, ViewDoc};
use gpui::{AnyElement, Context, IntoElement, ParentElement as _, SharedString};
use kitchen_ui::widgets::MenuSelect;

use super::{PlotSettingsPanel, card_heading, field_row, section_box};
impl PlotSettingsPanel {
    pub(super) fn data_card(&self, view: &ViewDoc, stats_locked: bool, cx: &mut Context<Self>) -> AnyElement {
        let vm = &self.wb.read(cx).vm;
        let id = view.id;
        let kind = view.kind;

        // Every column the view can map: the table's, and those its steps add
        let all_cols: Vec<(String, bool)> = vm
            .view_output(id)
            .map(|o| o.columns.clone())
            .filter(|c| !c.is_empty())
            .or_else(|| {
                vm.active_table.as_ref().map(|t| t.columns.iter().map(|c| (c.name.clone(), c.is_numeric)).collect())
            })
            .unwrap_or_default();
        let all_names: Vec<String> = all_cols.iter().map(|(n, _)| n.clone()).collect();
        let num_names: Vec<String> = all_cols.iter().filter(|(_, num)| *num).map(|(n, _)| n.clone()).collect();

        let mut card = section_box(!stats_locked).child(card_heading(if stats_locked {
            "Colour & palette"
        } else {
            "Data & aesthetics"
        }));

        if !stats_locked {
            for role in kind.inputs() {
                if role.kind == ColumnKind::NumericList {
                    if !num_names.is_empty() {
                        card = card.child(self.columns_field(view, &num_names));
                    }
                    continue;
                }
                // The columns of the kind the input takes (all of them when the table has none)
                let fits: Vec<String> =
                    all_cols.iter().filter(|(_, num)| role.accepts(*num)).map(|(n, _)| n.clone()).collect();
                let pool = if fits.is_empty() { all_names.clone() } else { fits };
                let none = role.optional.then_some(role.when_empty);
                let param = role.param;
                card = card.child(field_row(
                    role.label,
                    self.column_select(
                        id,
                        param,
                        pool,
                        view.input(param),
                        none,
                        Box::new(move |p, v| v.set_input(param, p)),
                    ),
                ));
            }
        }

        card = card.child(field_row(
            "Colour by",
            self.column_select(
                id,
                "color",
                all_names,
                view.color_by.clone(),
                Some("None"),
                Box::new(|p, v| v.color_by = p),
            ),
        ));
        card = card.child(self.palette_field(id, cx));
        self.options_fields(view, card).into_any_element()
    }

    /// A menu of `pool` for view `id`'s `key`, `current` chosen; `none` names the empty choice
    /// (none: a column must be chosen).
    fn column_select(
        &self,
        id: usize,
        key: &'static str,
        pool: Vec<String>,
        current: Option<String>,
        none: Option<&'static str>,
        on_pick: Box<dyn Fn(Option<String>, &mut ViewDoc) + 'static>,
    ) -> AnyElement {
        let mut labels: Vec<SharedString> = Vec::new();
        if let Some(nl) = none {
            labels.push(nl.into());
        }
        labels.extend(pool.iter().cloned().map(SharedString::from));
        let offset = usize::from(none.is_some());
        let at =
            current.as_ref().and_then(|c| pool.iter().position(|p| p == c)).map(|i| i + offset).or(none.map(|_| 0));
        let wb = self.wb.clone();
        MenuSelect::new(SharedString::from(format!("ps-{key}-{id}")), labels, at, move |i, _, cx| {
            let pick = if offset > 0 && i == 0 { None } else { pool.get(i.saturating_sub(offset)).cloned() };
            wb.update(cx, |w, cx| {
                w.vm.edit_view(id, |v| on_pick(pick.clone(), v));
                cx.notify();
            });
        })
        .placeholder("Choose column")
        .into_any_element()
    }
}
