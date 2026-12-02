//! A view drawn: its steps' columns added to the table ([`view_table`]), then its plot as a
//! grammar [`Figure`] or a gallery [`Chart`] ([`ViewDoc::drawing`]), the same in the app, the CLI
//! and a pipeline.

use std::collections::BTreeMap;

use garnish_core::Table;
use garnish_core::compute::ComputeTarget;
use garnish_operations::OpOutput;
use garnish_plot::annotate::Pairwise;
use garnish_plot::builder::{aes, figure, geom_boxplot, geom_histogram, geom_line, geom_point, geom_violin, jitter, stat_summary};
use garnish_plot::{Chart, ChartKind, Figure, Geom, Interval, PlotKind, ThemeName};
use kitchen_contract::ParamValue;

use crate::ViewDoc;

/// How a view is drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Drawing {
    /// A figure of the grammar (box, violin, bars, histogram, scatter, lines).
    Figure(Figure),
    /// A gallery chart (density, heatmap, treemap, sankey, 3-D scatter, …).
    Chart(Chart),
}

impl Drawing {
    /// As SVG over `table`, its spec kept in the SVG.
    pub fn svg(&self, table: &Table) -> Result<String, String> {
        match self {
            Drawing::Figure(f) => garnish_plot::render_svg(f, table),
            Drawing::Chart(c) => garnish_plot::gallery::render_svg(c, table),
        }
        .map_err(|e| e.to_string())
    }

    /// As a scene of shapes over `table`, for a canvas.
    pub fn scene(&self, table: &Table) -> Result<garnish_plot::scene::Scene, String> {
        match self {
            Drawing::Figure(f) => garnish_plot::build(f, table).map(|b| garnish_plot::layout::layout(&b, f)),
            Drawing::Chart(c) => garnish_plot::gallery::render(c, table),
        }
        .map_err(|e| e.to_string())
    }
}

/// The parameters a view's step runs with: its own, then the columns it is fed.
pub fn step_params(view: &ViewDoc, op: &str, columns: &[String]) -> BTreeMap<String, ParamValue> {
    let mut p: BTreeMap<String, ParamValue> = view.step_params.get(op).cloned().unwrap_or_default();
    if !columns.is_empty() {
        p.entry("columns".into()).or_insert_with(|| ParamValue::Text(columns.join(", ")));
    }
    p
}

/// A view's table: `table` with its steps' columns added, in order (k-means after PCA clusters
/// the scores). Blocking.
pub fn view_table(table: &Table, view: &ViewDoc, target: ComputeTarget) -> Result<Table, String> {
    let mut t = table.clone();
    let mut feed: Vec<String> = view.columns.clone();
    for op in &view.transforms {
        let out = match garnish_operations::execute(op, &step_params(view, op, &feed), &t, target)? {
            OpOutput::Table(out) => out,
            OpOutput::Figure { .. } => return Err(format!("{op} makes a figure, not columns")),
        };
        let added = out.names();
        t = t.with_columns_of(&out).map_err(|e| e.to_string())?;
        // The next step works on what this one added (scores), when it added measures
        if added.iter().all(|n| out.is_numeric(n)) && added.len() > 1 {
            feed = added;
        }
    }
    Ok(t)
}

impl ViewDoc {
    /// How it is drawn over `t` (its steps' columns included), in a theme and palette.
    pub fn drawing(&self, t: &Table, dark: bool, palette: &[String]) -> Result<Drawing, String> {
        match self.chart(dark, palette) {
            Some(c) => Ok(Drawing::Chart(c)),
            None => self.figure(t, dark, palette).map(Drawing::Figure),
        }
    }

    /// Its gallery chart; `None` when the grammar draws it.
    pub fn chart(&self, dark: bool, palette: &[String]) -> Option<Chart> {
        let kind = self.kind.chart_kind(self.z.is_some())?;
        let mut c = Chart::new(kind);
        c.x = self.x.clone();
        c.y = self.y.clone();
        c.z = self.z.clone();
        // The 3-D scatter colours by the colour column, the rest group by the groups
        c.group = if kind == ChartKind::Scatter3d { self.color_by.clone().or_else(|| self.groups.clone()) } else { self.groups.clone() };
        c.columns = self.columns.clone();
        c.bins = self.bins;
        c.stacked = self.stacked;
        c.theme = theme(dark);
        c.style = self.style.clone();
        c.palette = palette.to_vec();
        Some(c)
    }

    /// Its figure of the grammar over `t`; an error for the kinds the gallery draws.
    pub fn figure(&self, t: &Table, dark: bool, palette: &[String]) -> Result<Figure, String> {
        if self.kind.chart_kind(self.z.is_some()).is_some() {
            return Err(format!("{} is drawn as a chart, not a figure", self.kind.label()));
        }
        let y = self.y.clone().ok_or("choose a measure (y)")?;
        if !t.has(&y) {
            return Err(format!("{y} is not a column of this table"));
        }
        let groups = self.groups.clone().filter(|g| t.has(g));
        let colour = self.color_by.clone().filter(|c| t.has(c)).or_else(|| groups.clone());
        let x = self.x.clone().filter(|x| t.has(x));
        let mut base = figure();
        let fig = match self.kind {
            PlotKind::Histogram => {
                let mut a = aes().x(&y);
                if let Some(c) = &colour {
                    a = a.color(c);
                }
                base = base.aes(a) + geom_histogram(self.bins.clamp(4, 120)).alpha(0.75);
                base.x_label(&t.axis_label(&y)).y_label("count")
            }
            kind if kind.numeric_x() => {
                let x = x.ok_or("choose a second measure (x)")?;
                let mut a = aes().x(&x).y(&y);
                if let Some(c) = &colour {
                    a = a.color(c);
                }
                base = base.aes(a);
                base = match kind {
                    PlotKind::Line | PlotKind::TimeSeries | PlotKind::ConnectedScatter => base + geom_line().size(2.0) + geom_point().size(3.0),
                    PlotKind::Bubble => base + geom_point().size(5.5).alpha(0.68),
                    _ => base + geom_point().size(3.2).alpha(0.8),
                };
                base.x_label(&t.axis_label(&x)).y_label(&t.axis_label(&y))
            }
            kind => {
                let g = groups.clone().ok_or("choose the groups")?;
                base = base.aes(aes().x(&g).y(&y).color(colour.as_deref().unwrap_or(&g)));
                base = match kind {
                    PlotKind::Box => base + geom_boxplot().width(0.45).alpha(0.7),
                    PlotKind::Violin => base + geom_violin().width(0.6).alpha(0.6),
                    PlotKind::Bar => base + stat_summary(Geom::Bar, Interval::MeanCi).width(0.55).alpha(0.85),
                    _ => base,
                };
                if self.show_points || kind == PlotKind::Beeswarm {
                    base = base + geom_point().position(jitter(if kind == PlotKind::Beeswarm { 0.25 } else { 0.1 })).size(2.6).alpha(0.7);
                }
                if self.show_ci {
                    base = base + stat_summary(Geom::ErrorBar, Interval::MeanCi);
                }
                base.x_label(&t.axis_label(&g)).y_label(&t.axis_label(&y))
            }
        };
        let mut fig = fig.theme(theme(dark)).palette(palette.to_vec()).size(640.0, 340.0);
        fig.style = self.style.clone();
        if self.draw_overlay
            && self.kind.compares_groups()
            && let Some(g) = &groups
        {
            // `garnish_ops::pairwise` (Welch, Holm): the p-values the Statistics tests report; up to six groups
            fig.brackets = garnish_plot::significance_brackets(t, &y, g, Pairwise::default(), self.bracket_style, 6).unwrap_or_default();
        }
        Ok(fig)
    }
}

fn theme(dark: bool) -> ThemeName {
    if dark { ThemeName::Dark } else { ThemeName::Light }
}
