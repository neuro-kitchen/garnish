//! Running an analysis: each node's operation, looked up by name in a [`Registry`], over tables.
//! A node reads its input tables (the analysis' input, or earlier nodes' results) and gives one:
//! a summary per group, a test's result, a set of pairwise comparisons.
//!
//! | Operation | Parameters (defaults) | Gives |
//! |---|---|---|
//! | `describe` | `value`, `by` ([]), `confidence` (0.95) | one row per group |
//! | `ttest` | `value`, `by` (two groups), `equal_variances` (false: Welch's), `alternative` | a result |
//! | `paired_ttest` | `a`, `b` (columns), `alternative` | a result |
//! | `anova` | `value`, `by` | a result |
//! | `mann_whitney` | `value`, `by` (two groups), `alternative` | a result |
//! | `wilcoxon` | `a`, `b`, `alternative` | a result |
//! | `kruskal_wallis` | `value`, `by` | a result |
//! | `pairwise` | `value`, `by`, `test` (`welch`), `correction` (`holm`) | one row per pair |
//! | `correlation` | `x`, `y`, `method` (`pearson`), `alternative` | a result |
//! | `regression` | `x`, `y` | the line: slope, intercept, r, r², p, standard errors |
//!
//! `alternative` is `two_sided` (default), `less` or `greater`.

use std::collections::BTreeMap;

use garnish_core::{ColumnData, Table};
use garnish_ops::anova::one_way;
use garnish_ops::correlation::{linear_regression, pearson, spearman};
use garnish_ops::describe::{Describe, describe_table};
use garnish_ops::dist::Alternative;
use garnish_ops::nonparametric::{kruskal_wallis, mann_whitney, wilcoxon};
use garnish_ops::pairwise::{Pairwise, pairwise_table};
use garnish_ops::result::{TestResult, results_table};
use garnish_ops::ttest::{TTest, paired, two_sample};
use serde::de::DeserializeOwned;

use crate::spec::INPUT;
use crate::{Node, PipelineError, PipelineResult, PipelineSpec};

/// An operation as the pipeline runs it: the node's input tables and the node, giving its table.
pub type OpFn = fn(&[&Table], &Node) -> PipelineResult<Table>;

/// Operations by name. The domain and plugins add theirs with [`Registry::register`].
pub struct Registry {
    ops: BTreeMap<&'static str, OpFn>,
}

impl Registry {
    /// The operations of garnish-ops.
    pub fn builtin() -> Self {
        let mut registry = Self { ops: BTreeMap::new() };
        for (name, op) in [
            ("describe", run_describe as OpFn),
            ("ttest", run_ttest),
            ("paired_ttest", run_paired_ttest),
            ("anova", run_anova),
            ("mann_whitney", run_mann_whitney),
            ("wilcoxon", run_wilcoxon),
            ("kruskal_wallis", run_kruskal_wallis),
            ("pairwise", run_pairwise),
            ("correlation", run_correlation),
            ("regression", run_regression),
        ] {
            registry.register(name, op);
        }
        registry
    }

    pub fn register(&mut self, name: &'static str, op: OpFn) {
        self.ops.insert(name, op);
    }

    /// The operations' names, sorted.
    pub fn names(&self) -> Vec<&'static str> {
        self.ops.keys().copied().collect()
    }

    fn get(&self, node: &Node) -> PipelineResult<OpFn> {
        self.ops.get(node.op.as_str()).copied().ok_or_else(|| PipelineError::UnknownOp {
            node: node.id.clone(),
            op: node.op.clone(),
            known: self.ops.keys().copied().collect::<Vec<_>>().join(", "),
        })
    }
}

/// Runs `spec` on `input` and returns every node's table by id.
pub fn run(registry: &Registry, spec: &PipelineSpec, input: Table) -> PipelineResult<BTreeMap<String, Table>> {
    let order = spec.order()?;
    let mut tables: BTreeMap<String, Table> = BTreeMap::from([(INPUT.to_string(), input)]);
    for node in order {
        let op = registry.get(node)?;
        let output = {
            let inputs: Vec<&Table> = node.inputs.iter().map(|i| &tables[i.as_str()]).collect();
            if inputs.is_empty() {
                return Err(PipelineError::Op { node: node.id.clone(), message: "no input table".into() });
            }
            op(&inputs, node)?
        };
        tables.insert(node.id.clone(), output);
    }
    tables.remove(INPUT);
    Ok(tables)
}

// ---- parameters -------------------------------------------------------------------------------

fn parameter_error(node: &Node, name: &str, message: impl Into<String>) -> PipelineError {
    PipelineError::Parameter { node: node.id.clone(), param: name.to_string(), message: message.into() }
}

/// A parameter of `node` read as `T`, or `default` when the spec leaves it out.
fn param_or<T: DeserializeOwned>(node: &Node, name: &str, default: T) -> PipelineResult<T> {
    match node.params.get(name) {
        None => Ok(default),
        Some(value) => serde_json::from_value(value.clone()).map_err(|e| parameter_error(node, name, e.to_string())),
    }
}

/// A parameter of `node` the operation cannot do without.
fn param<T: DeserializeOwned>(node: &Node, name: &str) -> PipelineResult<T> {
    let value = node.params.get(name).ok_or_else(|| parameter_error(node, name, "required"))?;
    serde_json::from_value(value.clone()).map_err(|e| parameter_error(node, name, e.to_string()))
}

/// A number parameter of `node`, or `default` when the spec leaves it out.
pub fn param_f64(node: &Node, name: &str, default: f64) -> PipelineResult<f64> {
    param_or(node, name, default)
}

/// The grouping columns: `by` as one name or a list (none: one group).
fn by(node: &Node) -> PipelineResult<Vec<String>> {
    match node.params.get("by") {
        None => Ok(Vec::new()),
        Some(serde_json::Value::String(one)) => Ok(vec![one.clone()]),
        Some(_) => param(node, "by"),
    }
}

fn op_error(node: &Node, e: impl std::fmt::Display) -> PipelineError {
    PipelineError::Op { node: node.id.clone(), message: e.to_string() }
}

/// The value column's groups by the node's `by` columns, as (label, values).
fn groups(table: &Table, node: &Node) -> PipelineResult<Vec<(String, Vec<f64>)>> {
    let value: String = param(node, "value")?;
    let by = by(node)?;
    let by: Vec<&str> = by.iter().map(String::as_str).collect();
    let groups = table.groups(&value, &by).map_err(|e| op_error(node, e))?;
    Ok(groups.into_iter().map(|g| (g.label(), g.values)).collect())
}

/// Exactly two groups, for the two-sample tests.
fn two_groups(table: &Table, node: &Node) -> PipelineResult<((String, Vec<f64>), (String, Vec<f64>))> {
    let mut groups = groups(table, node)?;
    if groups.len() != 2 {
        let labels: Vec<&str> = groups.iter().map(|g| g.0.as_str()).collect();
        return Err(op_error(node, format!("compares two groups, `by` gives {}: {}", groups.len(), labels.join(", "))));
    }
    let second = groups.pop().expect("two");
    Ok((groups.pop().expect("two"), second))
}

/// Two numeric columns of equal length (pairs, x and y), rows with either missing left out.
fn column_pair(table: &Table, node: &Node, first: &str, second: &str) -> PipelineResult<(Vec<f64>, Vec<f64>)> {
    let (a, b): (String, String) = (param(node, first)?, param(node, second)?);
    let a = table.values(&a).map_err(|e| op_error(node, e))?;
    let b = table.values(&b).map_err(|e| op_error(node, e))?;
    Ok(a.into_iter().zip(b).filter_map(|(x, y)| Some((x?, y?))).unzip())
}

fn one_result(node: &Node, comparison: String, result: TestResult) -> PipelineResult<Table> {
    results_table(&[(comparison, result)]).map_err(|e| op_error(node, e))
}

// ---- operations -------------------------------------------------------------------------------

fn run_describe(inputs: &[&Table], node: &Node) -> PipelineResult<Table> {
    let value: String = param(node, "value")?;
    let by = by(node)?;
    let by: Vec<&str> = by.iter().map(String::as_str).collect();
    let settings = Describe { confidence: param_or(node, "confidence", Describe::default().confidence)? };
    describe_table(inputs[0], &value, &by, settings).map_err(|e| op_error(node, e))
}

fn t_settings(node: &Node) -> PipelineResult<TTest> {
    Ok(TTest { alternative: param_or(node, "alternative", Alternative::TwoSided)?, ..TTest::default() })
}

fn run_ttest(inputs: &[&Table], node: &Node) -> PipelineResult<Table> {
    let ((la, a), (lb, b)) = two_groups(inputs[0], node)?;
    let equal = param_or(node, "equal_variances", false)?;
    let result = two_sample(&a, &b, equal, t_settings(node)?).map_err(|e| op_error(node, e))?;
    one_result(node, format!("{la} vs {lb}"), result)
}

fn run_paired_ttest(inputs: &[&Table], node: &Node) -> PipelineResult<Table> {
    let (a, b) = column_pair(inputs[0], node, "a", "b")?;
    let result = paired(&a, &b, t_settings(node)?).map_err(|e| op_error(node, e))?;
    one_result(node, format!("{} − {}", param::<String>(node, "a")?, param::<String>(node, "b")?), result)
}

fn run_anova(inputs: &[&Table], node: &Node) -> PipelineResult<Table> {
    let groups = groups(inputs[0], node)?;
    let slices: Vec<&[f64]> = groups.iter().map(|g| g.1.as_slice()).collect();
    let result = one_way(&slices).map_err(|e| op_error(node, e))?;
    one_result(node, groups.iter().map(|g| g.0.as_str()).collect::<Vec<_>>().join(", "), result)
}

fn run_mann_whitney(inputs: &[&Table], node: &Node) -> PipelineResult<Table> {
    let ((la, a), (lb, b)) = two_groups(inputs[0], node)?;
    let alternative = param_or(node, "alternative", Alternative::TwoSided)?;
    let result = mann_whitney(&a, &b, alternative).map_err(|e| op_error(node, e))?;
    one_result(node, format!("{la} vs {lb}"), result)
}

fn run_wilcoxon(inputs: &[&Table], node: &Node) -> PipelineResult<Table> {
    let (a, b) = column_pair(inputs[0], node, "a", "b")?;
    let alternative = param_or(node, "alternative", Alternative::TwoSided)?;
    let result = wilcoxon(&a, &b, alternative).map_err(|e| op_error(node, e))?;
    one_result(node, format!("{} − {}", param::<String>(node, "a")?, param::<String>(node, "b")?), result)
}

fn run_kruskal_wallis(inputs: &[&Table], node: &Node) -> PipelineResult<Table> {
    let groups = groups(inputs[0], node)?;
    let slices: Vec<&[f64]> = groups.iter().map(|g| g.1.as_slice()).collect();
    let result = kruskal_wallis(&slices).map_err(|e| op_error(node, e))?;
    one_result(node, groups.iter().map(|g| g.0.as_str()).collect::<Vec<_>>().join(", "), result)
}

fn run_pairwise(inputs: &[&Table], node: &Node) -> PipelineResult<Table> {
    let value: String = param(node, "value")?;
    let by = by(node)?;
    let by: Vec<&str> = by.iter().map(String::as_str).collect();
    let defaults = Pairwise::default();
    let settings = Pairwise {
        test: param_or(node, "test", defaults.test)?,
        correction: param_or(node, "correction", defaults.correction)?,
    };
    pairwise_table(inputs[0], &value, &by, settings).map_err(|e| op_error(node, e))
}

fn run_correlation(inputs: &[&Table], node: &Node) -> PipelineResult<Table> {
    let (x, y) = column_pair(inputs[0], node, "x", "y")?;
    let alternative = param_or(node, "alternative", Alternative::TwoSided)?;
    let method: String = param_or(node, "method", "pearson".to_string())?;
    let result = match method.as_str() {
        "pearson" => pearson(&x, &y, alternative, 0.95),
        "spearman" => spearman(&x, &y, alternative),
        other => return Err(parameter_error(node, "method", format!("{other}: pearson or spearman"))),
    }
    .map_err(|e| op_error(node, e))?;
    one_result(node, format!("{} ~ {}", param::<String>(node, "y")?, param::<String>(node, "x")?), result)
}

fn run_regression(inputs: &[&Table], node: &Node) -> PipelineResult<Table> {
    let (x, y) = column_pair(inputs[0], node, "x", "y")?;
    let line = linear_regression(&x, &y).map_err(|e| op_error(node, e))?;
    let one = |v: f64| ColumnData::F64(vec![v]);
    Table::from_columns(vec![
        ("slope", one(line.slope)),
        ("intercept", one(line.intercept)),
        ("r", one(line.r)),
        ("r_squared", one(line.r_squared)),
        ("p_value", one(line.p_value)),
        ("slope_se", one(line.slope_se)),
        ("intercept_se", one(line.intercept_se)),
        ("n", ColumnData::U64(vec![line.n as u64])),
    ])
    .map_err(|e| op_error(node, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(op: &str, params: serde_json::Value) -> Node {
        Node {
            id: "n".into(),
            op: op.into(),
            inputs: vec![INPUT.into()],
            params: serde_json::from_value(params).unwrap(),
        }
    }

    fn data() -> Table {
        Table::from_columns(vec![
            ("condition", ColumnData::Text(["wt", "wt", "wt", "ko", "ko", "ko"].map(String::from).to_vec())),
            ("rate", ColumnData::F64(vec![1.0, 2.0, 3.0, 4.0, 5.0, 7.0])),
        ])
        .unwrap()
    }

    #[test]
    fn an_analysis_runs_node_by_node() {
        let spec = PipelineSpec {
            nodes: vec![
                node("describe", serde_json::json!({ "value": "rate", "by": "condition" })),
                Node { id: "t".into(), ..node("ttest", serde_json::json!({ "value": "rate", "by": ["condition"] })) },
            ],
            ..PipelineSpec::default()
        };
        let tables = run(&Registry::builtin(), &spec, data()).unwrap();
        assert_eq!(tables["n"].labels("condition").unwrap(), ["wt", "ko"]);
        assert_eq!(tables["t"].labels("comparison").unwrap(), ["wt vs ko"]);
        assert_eq!(tables["t"].labels("test").unwrap(), ["Welch's t-test"]);
    }

    #[test]
    fn parameters_are_checked() {
        let missing = run_ttest(&[&data()], &node("ttest", serde_json::json!({})));
        assert!(matches!(missing, Err(PipelineError::Parameter { .. })));
        let three = Table::from_columns(vec![
            ("g", ColumnData::Text(["a", "b", "c"].map(String::from).to_vec())),
            ("v", ColumnData::F64(vec![1.0, 2.0, 3.0])),
        ])
        .unwrap();
        assert!(matches!(
            run_ttest(&[&three], &node("ttest", serde_json::json!({ "value": "v", "by": "g" }))),
            Err(PipelineError::Op { .. })
        ));
        let bad = node("ttest", serde_json::json!({ "value": "rate", "by": "condition", "alternative": "sideways" }));
        assert!(matches!(run_ttest(&[&data()], &bad), Err(PipelineError::Parameter { .. })));
    }
}
