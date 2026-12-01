//! Figures in ggplot's idioms, from Rust (Python's `garnish.plot` mirrors them):
//!
//! ```
//! use garnish_plot::builder::*;
//!
//! let figure = figure()
//!     .aes(aes().x("condition").y("rate").color("genotype"))
//!     .add(geom_bar())
//!     .add(geom_errorbar())
//!     .add(geom_point().position(jitter(0.25)).alpha(0.6))
//!     .title("Firing rate by condition");
//! assert!(figure.check().is_ok());
//! ```

use crate::spec::*;

/// An empty figure (the default size and theme).
pub fn figure() -> Figure {
    Figure::default()
}

/// An empty mapping, to fill with [`Aes::x`], [`Aes::y`], ….
pub fn aes() -> Aes {
    Aes::default()
}

impl Aes {
    pub fn x(mut self, column: &str) -> Self {
        self.x = Some(column.into());
        self
    }
    pub fn y(mut self, column: &str) -> Self {
        self.y = Some(column.into());
        self
    }
    pub fn color(mut self, column: &str) -> Self {
        self.color = Some(column.into());
        self
    }
    pub fn group(mut self, column: &str) -> Self {
        self.group = Some(column.into());
        self
    }
    pub fn ymin(mut self, column: &str) -> Self {
        self.ymin = Some(column.into());
        self
    }
    pub fn ymax(mut self, column: &str) -> Self {
        self.ymax = Some(column.into());
        self
    }
}

fn layer(geom: Geom) -> Layer {
    Layer { geom, aes: Aes::default(), stat: None, position: None, style: Style::default() }
}

pub fn geom_point() -> Layer {
    layer(Geom::Point)
}
pub fn geom_line() -> Layer {
    layer(Geom::Line)
}
/// Bars of each group's mean (a summary), from zero.
pub fn geom_bar() -> Layer {
    layer(Geom::Bar)
}
/// Mean ± SEM per group, unless given another stat.
pub fn geom_errorbar() -> Layer {
    layer(Geom::ErrorBar)
}
pub fn geom_boxplot() -> Layer {
    layer(Geom::BoxPlot)
}
pub fn geom_violin() -> Layer {
    layer(Geom::Violin)
}
pub fn geom_histogram(bins: usize) -> Layer {
    Layer { stat: Some(Stat::Bin { bins }), ..layer(Geom::Histogram) }
}

/// Format a p-value as standard significance stars (`"***"`, `"**"`, `"*"`, `"ns"`).
pub fn stars(p: f64) -> &'static str {
    if p < 0.001 {
        "***"
    } else if p < 0.01 {
        "**"
    } else if p < 0.05 {
        "*"
    } else {
        "ns"
    }
}

/// A significance bracket comparing x levels `start` and `end` with `label`.
pub fn bracket(start: &str, end: &str, label: &str) -> Bracket {
    Bracket { start: start.into(), end: end.into(), label: label.into(), y: None }
}

/// Means with an interval, drawn by `geom` (points, bars, error bars).
pub fn stat_summary(geom: Geom, interval: Interval) -> Layer {
    Layer { stat: Some(Stat::Summary { interval }), ..layer(geom) }
}

/// Random offsets of ±`width` / 2 of the band (seed 0: the same figure every time).
pub fn jitter(width: f64) -> Position {
    Position::Jitter { width, height: 0.0, seed: 0 }
}

/// Colours side by side over `width` of the band.
pub fn dodge(width: f64) -> Position {
    Position::Dodge { width }
}

impl Layer {
    pub fn aes(mut self, aes: Aes) -> Self {
        self.aes = aes;
        self
    }
    pub fn stat(mut self, stat: Stat) -> Self {
        self.stat = Some(stat);
        self
    }
    pub fn position(mut self, position: Position) -> Self {
        self.position = Some(position);
        self
    }
    pub fn size(mut self, size: f64) -> Self {
        self.style.size = Some(size);
        self
    }
    pub fn alpha(mut self, alpha: f64) -> Self {
        self.style.alpha = Some(alpha);
        self
    }
    pub fn width(mut self, width: f64) -> Self {
        self.style.width = Some(width);
        self
    }
    pub fn color(mut self, color: &str) -> Self {
        self.style.color = Some(color.into());
        self
    }
}

impl Figure {
    pub fn aes(mut self, aes: Aes) -> Self {
        self.aes = aes;
        self
    }
    /// Adds a layer on top (ggplot's `+`).
    pub fn add(mut self, layer: Layer) -> Self {
        self.layers.push(layer);
        self
    }
    pub fn title(mut self, title: &str) -> Self {
        self.labels.title = Some(title.into());
        self
    }
    pub fn x_label(mut self, label: &str) -> Self {
        self.labels.x = Some(label.into());
        self
    }
    pub fn y_label(mut self, label: &str) -> Self {
        self.labels.y = Some(label.into());
        self
    }
    pub fn y_log10(mut self) -> Self {
        self.y.transform = Transform::Log10;
        self
    }
    pub fn x_log10(mut self) -> Self {
        self.x.transform = Transform::Log10;
        self
    }
    pub fn y_limits(mut self, low: f64, high: f64) -> Self {
        self.y.limits = Some((low, high));
        self
    }
    pub fn theme(mut self, theme: ThemeName) -> Self {
        self.theme = theme;
        self
    }
    pub fn facet_wrap(mut self, by: &str, ncol: Option<usize>) -> Self {
        self.facet = Some(Facet::Wrap { by: by.into(), ncol });
        self
    }
    pub fn facet_grid(mut self, rows: Option<&str>, cols: Option<&str>) -> Self {
        self.facet = Some(Facet::Grid { rows: rows.map(Into::into), cols: cols.map(Into::into) });
        self
    }
    pub fn add_bracket(mut self, bracket: Bracket) -> Self {
        self.brackets.push(bracket);
        self
    }
    /// The colours of the colour levels, in order (a palette a person chose).
    pub fn palette(mut self, colors: Vec<String>) -> Self {
        self.palette = colors;
        self
    }

    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = width;
        self.height = height;
        self
    }
}

impl std::ops::Add<Layer> for Figure {
    type Output = Figure;
    /// `figure + geom_point()`, as in ggplot.
    fn add(self, layer: Layer) -> Figure {
        Figure::add(self, layer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_are_checked_and_saved_as_data() {
        let fig = figure().aes(aes().x("condition").y("rate"))
            + geom_bar()
            + geom_errorbar()
            + geom_point().position(jitter(0.2));
        assert!(fig.check().is_ok());
        let json = serde_json::to_string(&fig).unwrap();
        assert_eq!(serde_json::from_str::<Figure>(&json).unwrap(), fig);
        assert!(figure().check().is_err(), "no layers");
        assert!((figure() + geom_point().aes(aes().x("a"))).check().is_err(), "no y");
        assert!((figure() + geom_histogram(20).aes(aes().x("a"))).check().is_ok(), "a histogram needs no y");
        let identity_bars = figure().aes(aes().x("a").y("b")) + geom_errorbar().stat(Stat::Identity);
        assert!(identity_bars.check().is_err(), "error bars from the data need ymin and ymax");
    }
}
