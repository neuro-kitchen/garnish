//! The text, Python and command line that reproduce an analysis, for a paper's methods.

/// Formats reproducible paper text, Python snippet, and CLI command for an analysis.
pub struct PaperReport {
    pub results_text: String,
    pub python_code: String,
    pub cli_command: String,
}

pub fn build_paper_report(
    table_name: &str,
    op_id: &str,
    headline: &str,
    y: &str,
    by: Option<&str>,
) -> PaperReport {
    let short = op_id.strip_prefix("garnish:").unwrap_or(op_id);
    let results_text = match by {
        Some(g) => format!("Analysis of {y} across {g} ({short}) yielded: {headline}."),
        None => format!("Analysis of {y} ({short}) yielded: {headline}."),
    };
    let by_py = match by {
        Some(g) => format!(", by=\"{g}\""),
        None => String::new(),
    };
    let python_code = format!("import garnish\nres = garnish.run(\"{op_id}\", \"{table_name}\", value=\"{y}\"{by_py})");
    let by_cli = match by {
        Some(g) => format!(" by={g}"),
        None => String::new(),
    };
    let cli_command = format!("garnish run {short} \"{table_name}\" value={y}{by_cli}");
    PaperReport { results_text, python_code, cli_command }
}
