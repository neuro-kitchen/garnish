//! `scale`: `y = x · factor + offset`, element-wise (gain calibration, unit conversion). The worked
//! example of the module layout `cargo xtask new-op` writes; replace or keep it.

use num_traits::Float;

/// The parameters of [`scale`], with their defaults visible (`Default`: the identity).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    pub factor: f64,
    pub offset: f64,
}

impl Default for Scale {
    fn default() -> Self {
        Self { factor: 1.0, offset: 0.0 }
    }
}

/// `input · factor + offset` for every value (any shape: element-wise), in `F`'s precision.
pub fn scale<F: Float>(input: &[F], params: Scale) -> Vec<F> {
    let factor = F::from(params.factor).expect("a finite factor");
    let offset = F::from(params.offset).expect("a finite offset");
    input.iter().map(|&x| x * factor + offset).collect()
}
