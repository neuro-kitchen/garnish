//! Unit-test helpers.

/// Defines a `#[test]` that runs `$body(&client)` on every CubeCL backend of
/// [`ComputeTarget::for_tests`](garnish_core::compute::ComputeTarget::for_tests) (compiled in,
/// limited by `GARNISH_TEST_BACKENDS`).
macro_rules! runtime_test {
    ($name:ident, $body:ident) => {
        #[test]
        fn $name() {
            garnish_core::init();
            struct Task;
            impl garnish_core::compute::ComputeTask for Task {
                type Output = ();
                fn run(self, client: cubecl::prelude::Client) {
                    $body(&client)
                }
            }
            let targets = garnish_core::compute::ComputeTarget::for_tests();
            assert!(!targets.is_empty(), "no CubeCL backend to test (compiled in and allowed by GARNISH_TEST_BACKENDS)");
            for target in targets {
                target.run(Task).expect("compiled-in backend");
            }
        }
    };
}
