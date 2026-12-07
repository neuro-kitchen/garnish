//! `garnish ops [op]`: the built-in ops by family, or one op's parameters and explainer.

use anyhow::anyhow;
use clap::Args;
use kitchen_contract::{ParamKind, ParamValue};

use super::run::op_id;

#[derive(Args, Debug)]
pub struct OpsArgs {
    /// One op to show (`welch_anova`); none: list them all
    op: Option<String>,
}

fn value(v: &ParamValue) -> String {
    match v {
        ParamValue::Switch(b) => b.to_string(),
        ParamValue::Integer(i) => i.to_string(),
        ParamValue::Number(x) => x.to_string(),
        ParamValue::Text(s) if s.is_empty() => "\"\"".into(),
        ParamValue::Text(s) => s.clone(),
    }
}

fn takes(k: &ParamKind) -> String {
    match k {
        ParamKind::Number { .. } => "number".into(),
        ParamKind::Integer { .. } => "whole number".into(),
        ParamKind::Switch => "true/false".into(),
        ParamKind::Choice { options } => options.join(" | "),
        _ => "column(s) or text".into(),
    }
}

pub fn run(args: OpsArgs) -> anyhow::Result<()> {
    let defs = garnish_operations::defs();
    let Some(op) = args.op else {
        let mut family = "";
        for d in &defs {
            if d.kind.group() != family {
                family = d.kind.group();
                println!("\n{family}");
            }
            println!("  {:<20} {}", d.spec.id.trim_start_matches("garnish:"), d.spec.summary);
        }
        println!("\nRun one: garnish run <op> <table> key=value…  (garnish ops <op> shows its parameters)");
        return Ok(());
    };
    let id = op_id(&op);
    let d =
        defs.iter().find(|d| d.spec.id == id).ok_or_else(|| anyhow!("unknown op `{op}`: `garnish ops` lists them"))?;
    println!("{} ({id})\n", d.spec.title);
    println!("Parameters:");
    for p in &d.spec.params {
        println!("  {:<18} {:<34} default {}", p.name, takes(&p.kind), value(&p.default));
    }
    println!("\n{}", d.doc.trim());
    Ok(())
}
