//! Any layer's computed data back as a table (ggplot's `layer_data`).

use super::*;

impl Built {
    /// Layer `index`'s computed data as a table: `x`, `x_offset`, `x_end`, `y`, `ymin`, `ymax`,
    /// `color`, `group`, and for box plots `lower`, `q1`, `median`, `q3`, `upper`, `outliers`.
    pub fn layer_table(&self, index: usize) -> PlotResult<Table> {
        let layer = self.layers.get(index).ok_or_else(|| PlotError::Figure(format!("no layer {index}")))?;
        let nan = |v: Option<f64>| v.unwrap_or(f64::NAN);
        let x = match &self.x {
            XKind::Discrete(levels) => ColumnData::Text(
                layer
                    .marks
                    .iter()
                    .map(|m| if let XValue::Level(i) = m.x { levels[i].clone() } else { String::new() })
                    .collect(),
            ),
            XKind::Continuous => ColumnData::F64(
                layer.marks.iter().map(|m| if let XValue::Number(v) = m.x { v } else { f64::NAN }).collect(),
            ),
        };
        let numbers = |f: &dyn Fn(&Mark) -> f64| ColumnData::F64(layer.marks.iter().map(f).collect());
        let mut columns = vec![
            ("x", x),
            ("x_offset", numbers(&|m| m.x_offset)),
            ("x_end", numbers(&|m| nan(m.x_end))),
            ("y", numbers(&|m| m.y)),
            ("ymin", numbers(&|m| nan(m.ymin))),
            ("ymax", numbers(&|m| nan(m.ymax))),
            (
                "color",
                ColumnData::Text(
                    layer.marks.iter().map(|m| m.color.map(|c| self.colors[c].clone()).unwrap_or_default()).collect(),
                ),
            ),
            ("group", ColumnData::Text(layer.marks.iter().map(|m| m.group.clone()).collect())),
        ];
        if layer.geom == Geom::BoxPlot {
            let stat = |f: &dyn Fn(&BoxStats) -> f64| {
                ColumnData::F64(layer.marks.iter().map(|m| m.boxplot.as_ref().map(f).unwrap_or(f64::NAN)).collect())
            };
            columns.push(("lower", stat(&|b| b.lower)));
            columns.push(("q1", stat(&|b| b.q1)));
            columns.push(("median", stat(&|b| b.median)));
            columns.push(("q3", stat(&|b| b.q3)));
            columns.push(("upper", stat(&|b| b.upper)));
            columns.push((
                "outliers",
                ColumnData::Text(
                    layer
                        .marks
                        .iter()
                        .map(|m| {
                            m.boxplot
                                .as_ref()
                                .map(|b| b.outliers.iter().map(f64::to_string).collect::<Vec<_>>().join(", "))
                                .unwrap_or_default()
                        })
                        .collect(),
                ),
            ));
        }
        Ok(Table::from_columns(columns)?)
    }
}
