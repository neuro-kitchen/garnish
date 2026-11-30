use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult};

/// The dimensions of the base data, outermost first (e.g. `[rows, cols]`: channels × samples, or
/// image rows × columns). Rename and extend it for the project's data.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Shape {
    pub dims: Vec<usize>,
}

impl Shape {
    pub fn new(dims: impl Into<Vec<usize>>) -> Self {
        Self { dims: dims.into() }
    }

    /// Number of values (host side: may exceed one device buffer).
    pub fn len(&self) -> usize {
        self.dims.iter().product()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `Ok` when `other` has the same dimensions.
    pub fn expect(&self, other: &Shape) -> CoreResult<()> {
        if self == other {
            Ok(())
        } else {
            Err(CoreError::ShapeMismatch { expected: self.dims.clone(), got: other.dims.clone() })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_shapes() {
        let shape = Shape::new([3, 1024]);
        assert_eq!(shape.len(), 3072);
        assert!(shape.expect(&Shape::new([3, 1024])).is_ok());
        assert!(shape.expect(&Shape::new([1024, 3])).is_err());
    }
}
