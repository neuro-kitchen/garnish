//! Hierarchy: the dendrogram of the chosen measures, clustered by average linkage (UPGMA) on the
//! correlation distance `1 − r`, R's `hclust(as.dist(1 - cor(x)), "average")`.

use garnish_core::Table;

use crate::error::PlotResult;
use crate::scene::{Anchor, Scene};

use super::frame::Frame;
use super::{Chart, data};

/// One merge: the two clusters joined (leaves `0..n`, then merges `n..` in order) and the height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Merge {
    pub a: usize,
    pub b: usize,
    pub height: f64,
}

/// Average-linkage agglomerative clustering of `dist` (symmetric, n × n): n − 1 merges, lowest
/// first. A tie goes to the pair found first.
pub fn average_linkage(dist: &[Vec<f64>]) -> Vec<Merge> {
    let n = dist.len();
    // Active clusters: (id, size), with the distance between any two active ones
    let mut active: Vec<(usize, usize)> = (0..n).map(|i| (i, 1)).collect();
    let mut d: Vec<Vec<f64>> = dist.to_vec();
    let mut merges = Vec::with_capacity(n.saturating_sub(1));
    // `d` is indexed by position in `active`
    while active.len() > 1 {
        let (mut bi, mut bj, mut best) = (0, 1, f64::INFINITY);
        for i in 0..active.len() {
            for j in (i + 1)..active.len() {
                if d[i][j] < best {
                    (bi, bj, best) = (i, j, d[i][j]);
                }
            }
        }
        let (ia, sa) = active[bi];
        let (ib, sb) = active[bj];
        merges.push(Merge { a: ia, b: ib, height: best });
        // The new cluster's distance to each other: the size-weighted mean (UPGMA)
        let row: Vec<f64> =
            (0..active.len()).map(|k| (d[bi][k] * sa as f64 + d[bj][k] * sb as f64) / (sa + sb) as f64).collect();
        let id = n + merges.len() - 1;
        active[bi] = (id, sa + sb);
        for k in 0..active.len() {
            d[bi][k] = row[k];
            d[k][bi] = row[k];
        }
        d[bi][bi] = 0.0;
        active.remove(bj);
        d.remove(bj);
        for r in &mut d {
            r.remove(bj);
        }
    }
    merges
}

/// The dendrogram of the chosen measures (2 to 40): leaves along the bottom in the tree's order,
/// merges at their heights on a distance axis. A pair with too few complete rows counts as
/// uncorrelated (distance 1).
pub fn dendrogram(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let cols = data::columns(chart, table, 2, 40)?;
    let m = data::correlation_matrix(table, &cols)?;
    let dist: Vec<Vec<f64>> = m.iter().map(|row| row.iter().map(|r| 1.0 - r.unwrap_or(0.0)).collect()).collect();
    let merges = average_linkage(&dist);
    let n = cols.len();
    // Leaf order: the tree walked left to right from its root
    let children = |id: usize| -> Option<(usize, usize)> { (id >= n).then(|| (merges[id - n].a, merges[id - n].b)) };
    let mut order = Vec::with_capacity(n);
    let mut stack = vec![n + merges.len() - 1];
    while let Some(id) = stack.pop() {
        match children(id) {
            Some((a, b)) => {
                stack.push(b);
                stack.push(a);
            }
            None => order.push(id),
        }
    }
    let mut f = Frame::new(chart);
    let longest = cols.iter().map(|c| c.chars().count()).max().unwrap_or(0) as f64;
    let area = f.area(chart, 72.0, 16.0, 24.0, 20.0 + longest * f.size * 0.45);
    let top = merges.iter().map(|m| m.height).fold(0.0_f64, f64::max);
    let y = Frame::scale([0.0, top], true, (area.bottom, area.top));
    f.y_axis(area, &y, "1 − r");
    let step = area.width() / n as f64;
    // Each node's x and height
    let mut pos = vec![(0.0, 0.0); n + merges.len()];
    for (slot, &leaf) in order.iter().enumerate() {
        pos[leaf] = (area.left + (slot as f64 + 0.5) * step, 0.0);
        let x = pos[leaf].0;
        f.push(crate::scene::Shape::Text {
            x,
            y: area.bottom + f.size + 2.0,
            text: cols[leaf].clone(),
            size: f.size,
            color: f.muted.clone(),
            anchor: Anchor::End,
            rotate: -45.0,
            bold: false,
        });
    }
    let (col, lw) = (f.color(0), f.line_width);
    for (k, m) in merges.iter().enumerate() {
        let ((xa, ha), (xb, hb)) = (pos[m.a], pos[m.b]);
        let h = m.height;
        f.line(vec![(xa, y.map(ha)), (xa, y.map(h)), (xb, y.map(h)), (xb, y.map(hb))], &col, lw, 1.0);
        pos[n + k] = ((xa + xb) / 2.0, h);
    }
    Ok(f.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgma_merges_like_hclust_average() {
        // R: hclust(as.dist(m), "average")$height for this matrix = 2, 4.5, 7.5 (merge order:
        // {0,1}, {2,3}, then the two)
        let m = vec![
            vec![0.0, 2.0, 6.0, 10.0],
            vec![2.0, 0.0, 5.0, 9.0],
            vec![6.0, 5.0, 0.0, 4.5],
            vec![10.0, 9.0, 4.5, 0.0],
        ];
        let h: Vec<f64> = average_linkage(&m).iter().map(|m| m.height).collect();
        assert_eq!(h, [2.0, 4.5, 7.5]);
    }
}
