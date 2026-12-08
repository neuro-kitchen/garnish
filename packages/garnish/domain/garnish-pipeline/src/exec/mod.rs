//! Running each op on a table, one file per family; [`execute`] finds the op's file.

mod clusters;
mod common;
mod compare;
mod describe;
mod figures;
mod models;
mod post_hoc;
mod reduce;
mod survival;
mod tables;

use garnish_core::Table;
use garnish_core::compute::ComputeTarget;

use crate::OpOutput;
pub(crate) use common::Params;

/// Runs built-in op `op_id` on `t` with parameters `p` (a missing parameter: its default),
/// multivariate ops on `target`.
pub fn execute(op_id: &str, p: &Params, t: &Table, target: ComputeTarget) -> Result<OpOutput, String> {
    crate::memory::check(op_id, p, t)?;
    let is = |ops: &[&str]| ops.contains(&op_id);
    if is(describe::OPS) {
        describe::run(op_id, p, t)
    } else if is(compare::OPS) {
        compare::run(op_id, p, t)
    } else if is(post_hoc::OPS) {
        post_hoc::run(op_id, p, t)
    } else if is(models::OPS) {
        models::run(op_id, p, t)
    } else if is(survival::OPS) {
        survival::run(op_id, p, t)
    } else if is(clusters::OPS) {
        clusters::run(op_id, p, t, target)
    } else if is(reduce::OPS) {
        reduce::run(op_id, p, t, target)
    } else if is(figures::OPS) {
        figures::run(op_id, p, t, target)
    } else if is(tables::OPS) {
        tables::run(op_id, p, t)
    } else {
        Err(format!("unknown garnish op `{op_id}`"))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_op_runs_somewhere() {
        for d in crate::defs() {
            let id = d.spec.id.as_str();
            let found = [
                super::describe::OPS,
                super::compare::OPS,
                super::post_hoc::OPS,
                super::models::OPS,
                super::survival::OPS,
                super::clusters::OPS,
                super::reduce::OPS,
                super::figures::OPS,
                super::tables::OPS,
            ]
            .iter()
            .filter(|ops| ops.contains(&id))
            .count();
            assert_eq!(found, 1, "{id} is run by {found} files");
        }
    }
}
