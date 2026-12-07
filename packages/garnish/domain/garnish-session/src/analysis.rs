//! One statistical analysis of the session.

use std::collections::BTreeMap;

use kitchen_contract::ParamValue;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One statistical analysis: the op, what it compares (its inputs by role), its options, and
/// who computes it. Its plots are Statistics views pointing at it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AnalysisDoc {
    pub id: usize,
    /// The op (`garnish:welch_anova`).
    pub op: String,
    /// Each input parameter's column (a list of columns joined by ", ").
    #[serde(default)]
    pub inputs: BTreeMap<String, String>,
    /// The other parameters (alternative, correction, k, …); left out: the op's default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, ParamValue>,
    /// Who computes it (`garnish`, or a plugin).
    #[serde(default = "garnish_provider")]
    pub provider: String,
}

fn garnish_provider() -> String {
    "garnish".into()
}

impl AnalysisDoc {
    /// Its name for people: the op and what it compares ("Welch's ANOVA · sepal_length by species").
    pub fn title(&self) -> String {
        let op = garnish_operations::defs()
            .into_iter()
            .find(|d| d.spec.id == self.op)
            .map(|d| d.spec.title)
            .unwrap_or_else(|| self.op.clone());
        let ins: Vec<&str> = garnish_operations::roles::inputs(&self.op)
            .iter()
            .filter_map(|r| self.inputs.get(r.param).map(String::as_str))
            .filter(|c| !c.is_empty())
            .collect();
        if ins.is_empty() { op } else { format!("{op} · {}", ins.join(", ")) }
    }

    /// The op's parameters from the inputs and the options.
    pub fn params(&self) -> BTreeMap<String, ParamValue> {
        let mut p = self.options.clone();
        for (k, v) in &self.inputs {
            if !v.is_empty() {
                p.insert(k.clone(), ParamValue::Text(v.clone()));
            }
        }
        p
    }

    /// Every required input is filled.
    pub fn ready(&self) -> bool {
        garnish_operations::roles::inputs(&self.op)
            .iter()
            .all(|r| r.optional || self.inputs.get(r.param).is_some_and(|v| !v.is_empty()))
    }
}
