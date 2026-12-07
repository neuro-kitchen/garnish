//! Reading an op's parameters (a value missing or of another type: the default).

use std::collections::BTreeMap;

use kitchen_contract::ParamValue;

pub(crate) fn str_param<'a>(params: &'a BTreeMap<String, ParamValue>, key: &str, default: &'a str) -> &'a str {
    match params.get(key) {
        Some(ParamValue::Text(s)) => s.as_str(),
        _ => default,
    }
}

pub(crate) fn f64_param(params: &BTreeMap<String, ParamValue>, key: &str, default: f64) -> f64 {
    params.get(key).and_then(ParamValue::as_f64).unwrap_or(default)
}

pub(crate) fn i64_param(params: &BTreeMap<String, ParamValue>, key: &str, default: i64) -> i64 {
    match params.get(key) {
        Some(ParamValue::Integer(v)) => *v,
        Some(ParamValue::Number(v)) => *v as i64,
        _ => default,
    }
}

pub(crate) fn bool_param(params: &BTreeMap<String, ParamValue>, key: &str, default: bool) -> bool {
    match params.get(key) {
        Some(ParamValue::Switch(b)) => *b,
        _ => default,
    }
}

pub(crate) fn parse_list(s: &str) -> Vec<&str> {
    s.split(',').map(str::trim).filter(|c| !c.is_empty()).collect()
}

/// `key=value` pairs typed by op `op_id`'s parameters, as the CLI and Python pass them: a
/// number, a whole number, `true`/`false`, a choice (checked against the op's) or text. An
/// unknown key or a value of the wrong type is an error that names the op's parameters.
pub fn parse_params(op_id: &str, pairs: &[(String, String)]) -> Result<BTreeMap<String, ParamValue>, String> {
    use kitchen_contract::ParamKind;
    let def = crate::defs()
        .into_iter()
        .find(|d| d.spec.id == op_id)
        .ok_or_else(|| format!("unknown garnish op `{op_id}`"))?;
    let names = || def.spec.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
    let mut out = BTreeMap::new();
    for (key, text) in pairs {
        let spec = def
            .spec
            .params
            .iter()
            .find(|p| p.name == *key)
            .ok_or_else(|| format!("{op_id} has no parameter `{key}` (it has: {})", names()))?;
        let bad = |what: &str| format!("{op_id}: `{key}` takes {what}, not `{text}`");
        let value = match &spec.kind {
            ParamKind::Number { .. } => ParamValue::Number(text.trim().parse().map_err(|_| bad("a number"))?),
            ParamKind::Integer { .. } => ParamValue::Integer(text.trim().parse().map_err(|_| bad("a whole number"))?),
            ParamKind::Switch => ParamValue::Switch(match text.trim().to_ascii_lowercase().as_str() {
                "true" | "yes" | "on" | "1" => true,
                "false" | "no" | "off" | "0" => false,
                _ => return Err(bad("true or false")),
            }),
            ParamKind::Choice { options } => {
                if !options.iter().any(|o| o == text) {
                    return Err(bad(&format!("one of {}", options.join(", "))));
                }
                ParamValue::Text(text.clone())
            }
            _ => ParamValue::Text(text.clone()),
        };
        out.insert(key.clone(), value);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_are_typed_by_the_op() {
        let p = parse_params(
            "garnish:ttest",
            &[
                ("value".into(), "rate".into()),
                ("equal_var".into(), "true".into()),
                ("confidence".into(), "0.99".into()),
            ],
        )
        .unwrap();
        assert_eq!(p["equal_var"], ParamValue::Switch(true));
        assert_eq!(p["confidence"], ParamValue::Number(0.99));
        assert!(
            parse_params("garnish:ttest", &[("nope".into(), "1".into())]).unwrap_err().contains("has no parameter")
        );
        assert!(parse_params("garnish:ttest", &[("alternative".into(), "sideways".into())]).is_err());
    }
}
