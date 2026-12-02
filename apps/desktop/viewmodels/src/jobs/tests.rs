use std::sync::Arc;

use kitchen_client::Runtime;

use crate::{AppViewModel, ExampleKind, StatOp};

/// The Statistics screen's and the Pipeline's path: an example table, two statistics as one
/// pipeline through garnish's runtime, a record in `.garnish/`, both result tables back.
#[test]
fn statistics_run_through_the_runtime_and_are_recorded() {
    let dir = std::env::temp_dir().join(format!("garnish-vm-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let target = garnish_core::compute::ComputeTarget::Cpu;
    let runtime: Arc<dyn Runtime> = Arc::new(garnish_runtime::local(&dir, target, 1).unwrap());
    let mut vm = AppViewModel::new(runtime, dir.clone(), "cpu");
    vm.load_example(ExampleKind::Iris);
    while vm.has_calls() {
        for c in vm.take_calls() {
            let (then, answer) = c.run();
            vm.finish_call(then, answer);
        }
    }
    assert!(vm.selected_value_col.is_some() && vm.selected_group_col.is_some(), "a value and a group are chosen");
    let job = vm.run_job(vec![StatOp::Describe, StatOp::OneWayAnova]).unwrap();
    assert_eq!(job.pipeline().nodes.len(), 2);
    let outcome = job.run();
    assert!(
        outcome.entries.iter().all(Result::is_ok),
        "{:?}",
        outcome.entries.iter().filter_map(|e| e.as_ref().err()).collect::<Vec<_>>()
    );
    vm.take_runs(outcome, false);
    assert_eq!(vm.analyses.len(), 2);
    assert!(
        vm.analyses.iter().any(|a| a.headline.contains("p")),
        "{:?}",
        vm.analyses.iter().map(|a| &a.headline).collect::<Vec<_>>()
    );
    assert_eq!(vm.runs.len(), 1, "one run record for the two");
    assert!(dir.join(".garnish/runs").is_dir());
    // A statistic that needs groups says so when there are none
    vm.selected_group_col = None;
    assert!(vm.run_job(vec![StatOp::TukeyHsd]).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
