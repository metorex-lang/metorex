// The checkout's own scripts, run against recorded answers.

use super::run_example;

#[test]
fn test_scripts_check_versions_execution() {
    let expected = "benchmarks/ruby-bench at cccccccccccc, ruby/ruby-bench at 999999999999\nrspec-core 3.13.6 carried, 3.13.7 released\nrspec-mocks 3.13.6 carried, 3.13.9 released\nrack 3.2.9 carried, 3.2.10 released\nthor 1.4.0 carried, 1.4.1 released\ndiff-lcs 1.6.2 carried, 1.6.3 released\n";
    let output = run_example("scripts/check_versions.rb");
    assert_eq!(output, expected);
}
