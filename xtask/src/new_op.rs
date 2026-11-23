//! `cargo xtask new-op <name>`: a new operation in `<px>-ops`, laid out as every operation is.
//! With a GPU (kitchen.toml `gpu = true`):
//!
//! - `src/<name>/mod.rs`: the launcher (`execute_<name>`), host side: sizes, geometry, launch;
//! - `src/<name>/kernels.rs`: the `#[cube]` kernel, beside the code that launches it;
//! - `tests/it/<name>.rs`: the result against a host reference on every compiled-in runtime.
//!
//! Without one: `src/<name>/mod.rs` (the operation, on slices) and `tests/it/<name>.rs` (against its
//! reference);
//!
//! and registers the module in `src/lib.rs` and `tests/it/main.rs` (above their
//! `// xtask new-op` marker lines). The generated operation copies its input: replace the body.

use std::path::Path;

use crate::TaskResult;
use crate::config::Kitchen;

const MARKER: &str = "// xtask new-op";

pub fn create(root: &Path, name: &str) -> TaskResult {
    let valid = name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !valid {
        return Err(format!("`{name}`: an operation name is snake_case (lowercase letters, digits, _)"));
    }
    let config = Kitchen::load(root)?;
    let px = &config.project.prefix;
    let ops = root.join("crates").join(format!("{px}-ops"));
    let module = ops.join("src").join(name);
    if module.exists() {
        return Err(format!("{} exists already", module.display()));
    }

    let fill = |text: &str| text.replace("__px__", px).replace("__op__", name);
    let test = ops.join("tests").join("it").join(format!("{name}.rs"));
    if config.project.gpu {
        write(&module.join("mod.rs"), &fill(LAUNCHER))?;
        write(&module.join("kernels.rs"), &fill(KERNEL))?;
        write(&test, &fill(TEST))?;
    } else {
        write(&module.join("mod.rs"), &fill(HOST_OP))?;
        write(&test, &fill(HOST_TEST))?;
    }
    register(&ops.join("src").join("lib.rs"), &format!("pub mod {name};"))?;
    register(&ops.join("tests").join("it").join("main.rs"), &format!("mod {name};"))?;
    let what = if config.project.gpu { "the kernel" } else { "the operation" };
    eprintln!(
        "xtask: added {px}_ops::{name} (src/{name}/, tests/it/{name}.rs): write {what}, then `cargo xtask test -- {name}::`"
    );
    Ok(())
}

fn write(path: &Path, text: &str) -> TaskResult {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Inserts `line` above the marker line of `path`.
fn register(path: &Path, line: &str) -> TaskResult {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let at = text
        .find(MARKER)
        .ok_or_else(|| format!("{}: no `{MARKER}` line to register the module above", path.display()))?;
    let updated = format!("{}{line}\n{}", &text[..at], &text[at..]);
    std::fs::write(path, updated).map_err(|e| format!("{}: {e}", path.display()))
}

const LAUNCHER: &str = r#"//! `__op__`: (one line: what it computes, and its reference, e.g. scipy.signal.x).

mod kernels;

use cubecl::prelude::*;
use cubecl::server::Handle;
use __px___core::compute::LaunchGeometry;

use crate::Element;

/// `output = __op__(input)` over `len` values.
pub fn execute___op__<F: Element>(client: &Client, input: &Handle, output: &Handle, len: usize) {
    let geom = LaunchGeometry::elementwise(client, len);
    // SAFETY: both buffers hold `len` values of `F` (the caller's contract)
    unsafe {
        kernels::__op___kernel::launch::<F>(
            client,
            geom.cube_count,
            geom.cube_dim,
            BufferArg::from_raw_parts(input.clone(), len),
            BufferArg::from_raw_parts(output.clone(), len),
        );
    }
}
"#;

const KERNEL: &str = r#"use cubecl::prelude::*;
use __px___core::compute::element_position;

/// One unit per value (bound-checked: the grid covers at least `input.len()` units).
#[cube(launch)]
pub fn __op___kernel<F: Float + CubeElement + LaunchArg>(input: &[F], output: &mut [F]) {
    let i = element_position();
    if i < input.len() {
        output[i] = input[i];
    }
}
"#;

const TEST: &str = r#"//! `__op__` against its host reference on every compiled-in runtime.

use cubecl::prelude::*;
use __px___core::compute::{ComputeTarget, ComputeTask};
use __px___ops::__op__::execute___op__;

use crate::common::{max_err, signal};

/// The host reference: what the kernel must compute.
fn reference(x: &[f32]) -> Vec<f32> {
    x.to_vec()
}

struct Check;

impl ComputeTask for Check {
    type Output = ();

    fn run(self, client: Client) {
        let x = signal(10_007);
        let input = client.create_from_slice(f32::as_bytes(&x));
        let output = client.empty(x.len() * size_of::<f32>());
        execute___op__::<f32>(&client, &input, &output, x.len());
        let got = f32::from_bytes(&client.read_one_unchecked(output)).to_vec();
        assert!(max_err(&got, &reference(&x)) < 1e-5, "{}: __op__", client.name());
    }
}

#[test]
fn matches_the_host_reference_on_every_runtime() {
    __px___core::init();
    for target in ComputeTarget::for_tests() {
        target.run(Check).unwrap();
    }
}
"#;

const HOST_OP: &str = r#"//! `__op__`: (one line: what it computes, and its reference, e.g. scipy.stats.x).

use num_traits::Float;

/// `__op__(input)`, in `F`'s precision.
pub fn __op__<F: Float>(input: &[F]) -> Vec<F> {
    input.to_vec()
}
"#;

const HOST_TEST: &str = r#"//! `__op__` against its reference.

use __px___ops::__op__::__op__;

use crate::common::{max_err, signal};

/// The reference: what the operation must compute (a direct computation, or a SciPy /
/// statsmodels result kept as a fixture).
fn reference(x: &[f32]) -> Vec<f32> {
    x.to_vec()
}

#[test]
fn matches_the_reference() {
    let x = signal(10_007);
    assert!(max_err(&__op__(&x), &reference(&x)) < 1e-6);
}
"#;
