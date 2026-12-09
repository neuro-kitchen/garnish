//! The app's calls (`app.call`), JSON in and out: what a screen asks of the tables it shows.
//!
//! | Method | Body | Answer |
//! |---|---|---|
//! | `garnish.view.draw` | [`DrawRequest`] | [`Drawn`]: the scene, the checks, the columns, the tests that fit |
//! | `garnish.view.table` | `{table, view}` | the view's table (its steps' columns), kept open |
//! | `garnish.view.figure` | [`FigureRequest`] | [`MadeFigure`]: a view as a figure for a paper |
//! | `garnish.figure.scene` | `{table, drawing}` | `{scene}` |
//! | `garnish.figure.svg` | `{table, drawing}` | `{svg}` |
//! | `garnish.figure.save` | `{table, drawing, path, raw}` | `{path}`: SVG, PDF or PNG (not on a page) |
//! | `garnish.source.path` | `{path}` | `{path}`: the file as a run reads it |
//! | `garnish.source.state` | `{path}` | the file's state now (size, date), to tell a change |
//! | `garnish.table.write` | `{table, path}` | `{path}`: written for a run to read, as a run names it |
//! | `garnish.table.save` | `{table, path, raw}` | `{path}`: a new file, never raw |
//! | `garnish.table.role` | `{table, column, role}` | the table's description again |
//! | `garnish.checks` | `{table, y, by}` | the assumption checks |
//! | `garnish.column.samples` | `{table, column}` | values to start a filter with |

use garnish_core::{Role, Table};
use garnish_pipeline::guide::{DataCheckItem, Mapping, Var, assess, compute_data_checks, suggest};
use garnish_session::ViewDoc;
use garnish_session::draw::view_table;
use lienzo::scene::Scene;
use lienzo::{Drawing, ThemeName};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Service;

/// Every method, for a runtime that lists what it answers.
pub const METHODS: &[&str] = &[
    "garnish.view.draw",
    "garnish.view.table",
    "garnish.view.figure",
    "garnish.figure.scene",
    "garnish.figure.svg",
    "garnish.figure.save",
    "garnish.source.state",
    "garnish.source.path",
    "garnish.table.write",
    "garnish.table.save",
    "garnish.table.role",
    "garnish.checks",
    "garnish.column.samples",
];

/// A view to draw over an open table.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawRequest {
    pub table: String,
    pub view: ViewDoc,
    #[serde(default)]
    pub dark: bool,
    #[serde(default)]
    pub palette: Vec<String>,
    /// A Figure node's theme.
    #[serde(default)]
    pub theme: Option<ThemeName>,
}

/// A view drawn.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Drawn {
    /// The plot (none when it could not be drawn: then `error`).
    pub scene: Option<Scene>,
    /// The checks of the view's question, on its data.
    pub checks: Vec<DataCheckItem>,
    /// Every column it can map (the table's and its steps'), with whether it holds numbers.
    pub columns: Vec<(String, bool)>,
    /// Why it could not be drawn, or a step failed.
    pub error: Option<String>,
    /// The tests that fit its question, best first, then the rest of their groups: (op, title, fits).
    pub tests: Vec<(String, String, bool)>,
}

/// A view made a figure for a paper: its plot in a journal's theme, at a size.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FigureRequest {
    pub table: String,
    pub view: ViewDoc,
    #[serde(default)]
    pub palette: Vec<String>,
    pub theme: ThemeName,
    /// Width and height, in points.
    pub size: (f64, f64),
}

/// A figure made from a view.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MadeFigure {
    /// The view's table (kept open): what the figure draws again.
    pub table: String,
    pub drawing: Drawing,
    pub scene: Scene,
}

fn field<'a>(body: &'a Value, key: &str) -> Result<&'a Value, String> {
    body.get(key).filter(|v| !v.is_null()).ok_or_else(|| format!("{key} is missing"))
}

fn text(body: &Value, key: &str) -> Result<String, String> {
    field(body, key)?.as_str().map(str::to_string).ok_or_else(|| format!("{key} is not text"))
}

fn of<T: serde::de::DeserializeOwned>(body: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(field(body, key)?.clone()).map_err(|e| format!("{key}: {e}"))
}

fn answer<T: Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

impl Service {
    /// One of the app's calls (`garnish.*`).
    pub fn call(&self, method: &str, body: &Value) -> Result<Value, String> {
        match method {
            "garnish.view.draw" => answer(self.draw(&serde_json::from_value(body.clone()).map_err(|e| e.to_string())?)),
            "garnish.view.table" => {
                let id = text(body, "table")?;
                let view: ViewDoc = of(body, "view")?;
                let t = view_table(&self.table(&id)?, &view, self.target())?;
                // What makes the view's columns: its steps, their settings and the columns they take
                let what =
                    serde_json::to_string(&(&view.transforms, &view.step_params, &view.columns)).unwrap_or_default();
                answer(self.keep(&id, &what, &view.title(), t))
            }
            "garnish.view.figure" => {
                let ask: FigureRequest = serde_json::from_value(body.clone()).map_err(|e| e.to_string())?;
                let t = view_table(&self.table(&ask.table)?, &ask.view, self.target())?;
                let what = serde_json::to_string(&(&ask.view.transforms, &ask.view.step_params, &ask.view.columns))
                    .unwrap_or_default();
                let mut drawing = ask.view.drawing(&t, false, &ask.palette)?;
                drawing.set_theme(ask.theme);
                drawing.set_size(ask.size.0, ask.size.1);
                let scene =
                    garnish_pipeline::plots::data(&t).and_then(|t| drawing.scene(&t)).map_err(|e| e.to_string())?;
                let kept = self.keep(&ask.table, &what, &ask.view.title(), t);
                answer(MadeFigure { table: kept.id, drawing, scene })
            }
            "garnish.figure.scene" => {
                let t = self.table(&text(body, "table")?)?;
                let drawing: Drawing = of(body, "drawing")?;
                Ok(
                    json!({ "scene": garnish_pipeline::plots::data(&t).and_then(|t| drawing.scene(&t)).map_err(|e| e.to_string())? }),
                )
            }
            "garnish.figure.svg" => {
                let t = self.table(&text(body, "table")?)?;
                let drawing: Drawing = of(body, "drawing")?;
                Ok(
                    json!({ "svg": garnish_pipeline::plots::data(&t).and_then(|t| drawing.svg(&t)).map_err(|e| e.to_string())? }),
                )
            }
            "garnish.figure.save" => {
                let t = self.table(&text(body, "table")?)?;
                let drawing: Drawing = of(body, "drawing")?;
                let svg = garnish_pipeline::plots::data(&t).and_then(|t| drawing.svg(&t)).map_err(|e| e.to_string())?;
                let raw = body.get("raw").and_then(Value::as_str);
                Ok(json!({ "path": self.files().write_figure(&svg, &text(body, "path")?, raw)? }))
            }
            "garnish.source.path" => Ok(json!({ "path": self.files().locate(&text(body, "path")?)? })),
            "garnish.source.state" => Ok(self.files().state(&text(body, "path")?)),
            "garnish.table.write" => {
                let path = self.files().write(&self.table(&text(body, "table")?)?, &text(body, "path")?)?;
                Ok(json!({ "path": path }))
            }
            "garnish.table.save" => {
                let path = text(body, "path")?;
                let raw = body.get("raw").and_then(Value::as_str);
                self.files().save(&self.table(&text(body, "table")?)?, &path, raw)?;
                Ok(json!({ "path": path }))
            }
            "garnish.table.role" => {
                let role: Role = of(body, "role")?;
                answer(self.set_role(&text(body, "table")?, &text(body, "column")?, role)?)
            }
            "garnish.checks" => {
                let t = self.table(&text(body, "table")?)?;
                let by = body.get("by").and_then(Value::as_str);
                answer(compute_data_checks(&t, &text(body, "y")?, by))
            }
            "garnish.column.samples" => answer(samples(&self.table(&text(body, "table")?)?, &text(body, "column")?)),
            other => Err(format!("garnish has no call {other}")),
        }
    }

    /// A view drawn over its open table (its steps first): what Statistics shows.
    pub fn draw(&self, ask: &DrawRequest) -> Drawn {
        let mut out = Drawn::default();
        let base = match self.table(&ask.table) {
            Ok(t) => t,
            Err(e) => {
                out.error = Some(e);
                return out;
            }
        };
        let t = match view_table(&base, &ask.view, self.target()) {
            Ok(t) => t,
            Err(e) => {
                out.error = Some(format!("A step failed: {e}"));
                base
            }
        };
        out.columns = t.names().into_iter().map(|n| (n.clone(), t.is_numeric(&n))).collect();
        match ask.view.drawing(&t, ask.dark, &ask.palette).and_then(|mut d| {
            if let Some(theme) = ask.theme {
                d.set_theme(theme);
            }
            garnish_pipeline::plots::data(&t).and_then(|t| d.scene(&t)).map_err(|e| e.to_string())
        }) {
            Ok(scene) => out.scene = Some(scene),
            Err(e) => out.error = out.error.or(Some(e)),
        }
        if let Some(y) = ask.view.y.as_deref().filter(|y| t.is_numeric(y)) {
            let by = if ask.view.kind.uses_groups() { ask.view.groups.as_deref() } else { None };
            out.checks = compute_data_checks(&t, y, by);
        }
        out.tests = tests(&t, &ask.view);
        out
    }
}

/// The ops that fit `view`'s question over `t`, best first, then every op of the same groups
/// (Tests, Models, Describe): (op, title, fits).
fn tests(t: &Table, view: &ViewDoc) -> Vec<(String, String, bool)> {
    let var = |name: &Option<String>| -> Option<Var> {
        let n = name.clone()?;
        let numeric = t.is_numeric(&n);
        let levels = if numeric {
            0
        } else {
            t.labels(&n).map(|l| l.into_iter().collect::<std::collections::BTreeSet<_>>().len()).unwrap_or(0)
        };
        Some(Var { name: n, numeric, levels })
    };
    let m = Mapping {
        y: var(&view.y),
        x: if view.kind.numeric_x() {
            var(&view.x)
        } else if view.kind.uses_groups() {
            var(&view.groups)
        } else {
            None
        },
        pair_by: view.pair_by.clone(),
        ..Default::default()
    };
    let a = view
        .y
        .as_deref()
        .map(|y| assess(t, y, &view.groups.as_deref().into_iter().collect::<Vec<_>>()))
        .unwrap_or_default();
    let picks = suggest(&m, &a);
    let defs = garnish_pipeline::defs();
    let title =
        |id: &str| defs.iter().find(|d| d.spec.id == id).map(|d| d.spec.title.clone()).unwrap_or_else(|| id.into());
    let mut out: Vec<(String, String, bool)> = picks.iter().map(|s| (s.op.to_string(), title(s.op), true)).collect();
    for d in &defs {
        let g = d.kind.group();
        if (g == "Tests" || g == "Models" || g == "Describe") && !out.iter().any(|o| o.0 == d.spec.id) {
            out.push((d.spec.id.clone(), d.spec.title.clone(), false));
        }
    }
    out
}

/// Values to start a filter on `column` with: the quartiles of a number column, else its first
/// distinct values (up to 12). Read from the first 100 000 rows.
fn samples(t: &Table, column: &str) -> Vec<String> {
    let t = t.slice(0, t.height().min(100_000));
    if t.is_numeric(column) {
        let mut finite: Vec<f64> =
            t.values(column).unwrap_or_default().into_iter().flatten().filter(|v| v.is_finite()).collect();
        if finite.is_empty() {
            return vec!["0".into()];
        }
        finite.sort_by(|a, b| a.total_cmp(b));
        let q = |p: f64| format!("{:.2}", finite[((finite.len() - 1) as f64 * p).round() as usize]);
        let mut out = vec![q(0.25), q(0.50), q(0.75)];
        out.dedup();
        return out;
    }
    let mut uniq: Vec<String> = Vec::new();
    for l in t.labels(column).unwrap_or_default() {
        if !l.is_empty() && !uniq.contains(&l) {
            uniq.push(l);
            if uniq.len() >= 12 {
                break;
            }
        }
    }
    if uniq.is_empty() { vec!["value".into()] } else { uniq }
}
