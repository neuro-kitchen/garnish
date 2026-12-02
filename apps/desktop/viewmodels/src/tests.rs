use super::*;

#[test]
fn screen_titles_match_design_system() {
    let titles: Vec<&str> = Screen::ALL.into_iter().map(Screen::title).collect();
    assert_eq!(titles, vec!["Data", "Statistics", "Figures", "Analyses", "Pipeline", "Code"]);
}

#[test]
fn classic_datasets_load_real_rows() {
    let iris = ExampleKind::Iris.build_table().expect("iris");
    assert_eq!(iris.height(), 150);
    let tooth = ExampleKind::ToothGrowth.build_table().expect("toothgrowth");
    assert_eq!(tooth.height(), 60);
    let sleep = ExampleKind::StudentSleep.build_table().expect("sleep");
    assert_eq!(sleep.height(), 20);
}
