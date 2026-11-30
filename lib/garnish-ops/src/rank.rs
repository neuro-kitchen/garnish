//! Ranks with ties averaged (SciPy's `rankdata`, method `average`), and the sizes of the ties:
//! what every rank test and Spearman's correlation start from.

/// The ranks of `values` (1-based, ties given their average rank) and the size of every tie
/// (groups of two or more equal values).
pub fn rank_average(values: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|&i, &j| values[i].total_cmp(&values[j]));
    let mut ranks = vec![0.0; values.len()];
    let mut ties = Vec::new();
    let mut start = 0;
    while start < order.len() {
        let mut end = start + 1;
        while end < order.len() && values[order[end]] == values[order[start]] {
            end += 1;
        }
        // Positions start..end hold ranks start+1 ..= end: their average
        let rank = (start + end + 1) as f64 / 2.0;
        for &i in &order[start..end] {
            ranks[i] = rank;
        }
        if end - start > 1 {
            ties.push(end - start);
        }
        start = end;
    }
    (ranks, ties)
}

/// Σ (t³ − t) over the ties: the correction rank tests subtract.
pub fn tie_sum(ties: &[usize]) -> f64 {
    ties.iter().map(|&t| (t as f64).powi(3) - t as f64).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ties_share_their_average_rank() {
        let (ranks, ties) = rank_average(&[10.0, 20.0, 10.0, 30.0, 10.0]);
        assert_eq!(ranks, [2.0, 4.0, 2.0, 5.0, 2.0]);
        assert_eq!(ties, [3]);
        assert_eq!(tie_sum(&ties), 24.0);
    }
}
