use super::*;

#[test]
fn the_mutants_build_without_debug_info_unless_the_environment_says_how() {
    let unset = environment(|_| false);
    let zero = |key: &str| (key.to_string(), "0".to_string());
    assert_eq!(
        unset,
        BTreeMap::from([
            zero("CARGO_PROFILE_DEV_DEBUG"),
            zero("CARGO_PROFILE_TEST_DEBUG")
        ])
    );
    let one_set = environment(|key| key == "CARGO_PROFILE_TEST_DEBUG");
    assert_eq!(one_set, BTreeMap::from([zero("CARGO_PROFILE_DEV_DEBUG")]));
    assert!(environment(|_| true).is_empty());
}
