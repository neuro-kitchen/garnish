//! `scale` against its reference, in both precisions.

use garnish_ops::scale::{Scale, scale};

use crate::common::{max_err, signal};

#[test]
fn matches_the_reference() {
    let x = signal(10_007);
    let params = Scale { factor: 0.5, offset: -3.0 };
    let expected: Vec<f32> = x.iter().map(|v| v * 0.5 - 3.0).collect();
    assert!(max_err(&scale(&x, params), &expected) < 1e-6);
    let wide: Vec<f64> = x.iter().map(|&v| f64::from(v)).collect();
    let got: Vec<f32> = scale(&wide, params).into_iter().map(|v| v as f32).collect();
    assert!(max_err(&got, &expected) < 1e-5);
    assert_eq!(scale(&x, Scale::default()), x, "the default is the identity");
}
