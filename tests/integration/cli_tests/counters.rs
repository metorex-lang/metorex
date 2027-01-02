// What METOREX_COUNTERS=1 reports at exit.

use super::metorex_cmd;

/// Run `cli_flags/counted_calls.rb` with the environment given, answering
/// what it wrote to standard output and to standard error.
fn run_counted_calls(environment: &[(&str, &str)]) -> (String, String) {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let path = format!("{manifest_dir}/tests/_examples/cli_flags/counted_calls.rb");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .envs(environment.iter().copied())
        .arg(path)
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// The count on the report line that ends with `label`.
fn counted(report: &str, label: &str) -> Vec<u64> {
    let line = report
        .lines()
        .find(|line| line.trim_end().ends_with(label))
        .unwrap_or_else(|| panic!("no line ends with {label:?} in:\n{report}"));
    line.split_whitespace()
        .map_while(|word| word.parse().ok())
        .collect()
}

#[test]
fn counters_report_nothing_unless_asked() {
    let (printed, reported) = run_counted_calls(&[]);
    assert_eq!(printed, "250\n");
    assert_eq!(reported, "");
}

#[test]
fn counters_report_each_call_path_with_its_count() {
    let (printed, reported) = run_counted_calls(&[("METOREX_COUNTERS", "1")]);
    assert_eq!(printed, "250\n");
    assert_eq!(counted(&reported, "<main> -> Tally#bump")[0], 250);
    assert_eq!(counted(&reported, "<main> -> Tally.start")[0], 251);
}

#[test]
fn counters_report_heap_allocations_for_each_call_path() {
    let (_, reported) = run_counted_calls(&[("METOREX_COUNTERS", "1")]);
    let total: u64 = reported
        .lines()
        .find_map(|line| line.strip_prefix("heap allocations: "))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|count| count.parse().ok())
        .expect("a heap allocations line");
    assert!(total > 0);
    assert!(counted(&reported, "<main> -> Tally#bump")[1] > 0);
}

#[test]
fn counters_stay_off_when_set_to_zero() {
    let (_, reported) = run_counted_calls(&[("METOREX_COUNTERS", "0")]);
    assert_eq!(reported, "");
}

#[test]
fn counters_report_the_instructions_executed() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .arg(format!(
            "{manifest_dir}/tests/_examples/cli_flags/engine_counted.rb"
        ))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    let reported = String::from_utf8(output.stderr).unwrap();
    assert!(reported.contains("\ninstructions executed: "), "{reported}");
    assert!(counted(&reported, "LoadNil")[0] >= 1);
    assert!(counted(&reported, "Return")[0] >= 1);
    assert!(counted(&reported, "Define")[0] >= 1);
}

/// What `cli_flags/blocks_in_a_loop.rb` reports for blocks built when it
/// makes `passes` passes.
fn blocks_built(passes: &str) -> u64 {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .env("PASSES", passes)
        .arg(format!(
            "{manifest_dir}/tests/_examples/cli_flags/blocks_in_a_loop.rb"
        ))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    let reported = String::from_utf8(output.stderr).unwrap();
    reported
        .lines()
        .find_map(|line| line.strip_prefix("blocks built: "))
        .and_then(|count| count.trim().parse().ok())
        .expect("a blocks built line")
}

#[test]
fn a_block_written_in_a_loop_is_built_once_however_many_passes_run_it() {
    assert_eq!(blocks_built("100"), blocks_built("200"));
}

/// The calls and the heap allocations `cli_flags/calls_in_a_loop.rb` reports
/// for the call path ending with `label`.
fn calls_in_a_loop(label: &str) -> (u64, u64) {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .env("PASSES", "1000")
        .arg(format!(
            "{manifest_dir}/tests/_examples/cli_flags/calls_in_a_loop.rb"
        ))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "1000\n");
    let reported = String::from_utf8(output.stderr).unwrap();
    let counts = counted(&reported, label);
    (counts[0], counts[1])
}

#[test]
fn a_call_of_a_method_returning_its_argument_makes_at_most_ten_heap_allocations() {
    let (calls, allocations) = calls_in_a_loop("Object#run -> Object#identity");
    assert_eq!(calls, 1000);
    assert!(
        allocations <= 10 * calls,
        "{allocations} allocations for {calls} calls"
    );
}

/// The calls and the heap allocations `cli_flags/bmethod_calls_in_a_loop.rb`
/// reports for `Object#zero` when it makes `passes` passes.
fn bmethod_calls(passes: &str) -> (u64, u64) {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .env("PASSES", passes)
        .arg(format!(
            "{manifest_dir}/tests/_examples/cli_flags/bmethod_calls_in_a_loop.rb"
        ))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("[{passes}, :b]\n")
    );
    let reported = String::from_utf8(output.stderr).unwrap();
    let counts = counted(&reported, "<main> -> Object#zero");
    (counts[0], counts[1])
}

#[test]
fn a_warm_call_of_a_define_method_method_makes_no_heap_allocation() {
    let (fewer_calls, fewer_allocations) = bmethod_calls("1000");
    let (more_calls, more_allocations) = bmethod_calls("2000");
    assert_eq!((fewer_calls, more_calls), (1000, 2000));
    assert_eq!(fewer_allocations, more_allocations);
}

fn keyword_calls(passes: &str) -> (u64, u64) {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .env("PASSES", passes)
        .arg(format!(
            "{manifest_dir}/tests/_examples/cli_flags/keyword_calls_in_a_loop.rb"
        ))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    let last = passes.parse::<u64>().unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("[{passes}, {last}]\n")
    );
    let reported = String::from_utf8(output.stderr).unwrap();
    let counts = counted(&reported, "<main> -> Object#add");
    (counts[0], counts[1])
}

/// The block calls reported, the heap allocations made during them, and
/// how many blocks were built.
fn block_calls(passes: &str) -> (u64, u64, u64) {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .env("PASSES", passes)
        .arg(format!(
            "{manifest_dir}/tests/_examples/cli_flags/block_calls_in_a_loop.rb"
        ))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("[{passes}, {passes}]\n")
    );
    let reported = String::from_utf8(output.stderr).unwrap();
    let counts = counted(&reported, "<main> -> C#ruby_func");
    let built = reported
        .lines()
        .find_map(|line| line.strip_prefix("blocks built: "))
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("no blocks built line in:\n{reported}"));
    (counts[0], counts[1], built)
}

#[test]
fn a_warm_call_handed_a_block_literal_makes_no_heap_allocation() {
    let (fewer_calls, fewer_allocations, _) = block_calls("1000");
    let (more_calls, more_allocations, _) = block_calls("2000");
    assert_eq!((fewer_calls, more_calls), (1000, 2000));
    assert_eq!(fewer_allocations, more_allocations);
}

#[test]
fn a_block_literal_run_on_each_pass_of_a_loop_is_built_once() {
    let (_, _, fewer_built) = block_calls("1000");
    let (_, _, more_built) = block_calls("2000");
    assert_eq!(fewer_built, more_built);
}

#[test]
fn a_warm_call_passing_keywords_as_pairs_makes_no_heap_allocation() {
    let (fewer_calls, fewer_allocations) = keyword_calls("1000");
    let (more_calls, more_allocations) = keyword_calls("2000");
    assert_eq!((fewer_calls, more_calls), (1000, 2000));
    assert_eq!(fewer_allocations, more_allocations);
}

#[test]
fn fib_calls_prints_the_twentieth_fibonacci_number() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .arg(format!(
            "{manifest_dir}/tests/_examples/cli_flags/fib_calls.rb"
        ))
        .output()
        .expect("failed to execute");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "6765\n");
}

/// The names under the "libraries parsed from source" line of the report
/// a run of the example `script` writes.
fn libraries_parsed(script: &str) -> Vec<String> {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .arg(format!("{manifest_dir}/tests/_examples/cli_flags/{script}"))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    let report = String::from_utf8(output.stderr).unwrap();
    let mut lines = report
        .lines()
        .skip_while(|line| !line.starts_with("libraries parsed from source: "));
    let count: usize = lines
        .next()
        .and_then(|line| line.strip_prefix("libraries parsed from source: "))
        .expect("a libraries parsed line")
        .parse()
        .unwrap();
    lines
        .take(count)
        .map(|line| line.trim().to_string())
        .collect()
}

#[test]
fn a_default_start_parses_no_library_from_source() {
    assert_eq!(libraries_parsed("counted_calls.rb"), Vec::<String>::new());
}

#[test]
fn a_library_required_after_startup_is_parsed_from_source() {
    assert_eq!(libraries_parsed("requires_shellwords.rb"), ["shellwords"]);
}

/// The blocks the report says an empty program built, run with the
/// command-line words given before the program's path.
fn blocks_an_empty_program_built(flags: &[&str]) -> u64 {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .args(flags)
        .arg(format!(
            "{manifest_dir}/tests/_examples/cli_flags/empty_program.rb"
        ))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    let report = String::from_utf8(output.stderr).unwrap();
    report
        .lines()
        .find_map(|line| line.strip_prefix("blocks built: "))
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("no blocks built line in:\n{report}"))
}

#[test]
fn an_empty_program_builds_no_block_with_gems_loaded() {
    assert_eq!(blocks_an_empty_program_built(&[]), 0);
}

#[test]
fn an_empty_program_builds_no_block_with_gems_disabled() {
    assert_eq!(blocks_an_empty_program_built(&["--disable-gems"]), 0);
}

/// The report `cli_flags/general_entries.rb` makes with counters on.
fn general_entries_report() -> String {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .arg(format!(
            "{manifest_dir}/tests/_examples/cli_flags/general_entries.rb"
        ))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "25\n");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn counters_report_each_method_entered_without_the_plain_entry_by_reason() {
    let report = general_entries_report();
    let expected = [
        "Account#deposit, default assigning a local",
        "Account#fee, keywords in a Hash",
        "Account#label, argument count",
        "Account#label, keywords to a method declaring none",
        "Account#label, native method may answer: methods of its own",
        "NilClass#missing_value, native method may answer: not an instance",
    ];
    for label in expected {
        assert_eq!(counted(&report, label)[0], 3, "{label}");
    }
}

#[test]
fn a_call_filling_every_optional_parameter_takes_the_plain_entry() {
    let report = general_entries_report();
    assert!(!report.contains("Account#quote"), "{report}");
}

#[test]
fn a_method_reached_by_super_on_a_module_and_a_class_method_take_the_plain_entry() {
    let report = general_entries_report();
    assert!(!report.contains("Stamped#stamp"), "{report}");
    assert!(!report.contains("Account.open"), "{report}");
}

#[test]
fn a_method_the_program_writes_on_a_hash_subclass_takes_the_plain_entry() {
    let report = general_entries_report();
    assert!(!report.contains("Ledger#total"), "{report}");
}

#[test]
fn counters_report_calls_kept_from_the_plain_entry_by_a_trace_or_a_refinement() {
    let report = general_entries_report();
    assert!(counted(&report, "  trace or coverage")[0] >= 1);
    assert!(counted(&report, "  defined in a refinement")[0] >= 1);
}

#[test]
fn slicing_the_rest_of_a_long_array_shares_its_elements_rather_than_copying_them() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .arg(format!(
            "{manifest_dir}/tests/_examples/array_methods/shared_slice_bytes.rb"
        ))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "99500500\n");
    let report = String::from_utf8(output.stderr).unwrap();
    let line = report
        .lines()
        .find(|line| line.starts_with("heap allocations: "))
        .unwrap_or_else(|| panic!("no heap allocation line in:\n{report}"));
    let bytes: u64 = line
        .split('(')
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("no byte count in {line:?}"));
    assert!(bytes < 50_000_000, "{bytes} bytes");
}

#[test]
fn walking_a_long_array_allocates_nothing_per_block_call_and_first_n_copies_only_what_it_answers() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .arg(format!(
            "{manifest_dir}/tests/_examples/array_methods/walks_without_copying.rb"
        ))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "29999700000\n59999400\n1200\n[0, 2, 4]\n"
    );
    let report = String::from_utf8(output.stderr).unwrap();
    let line = report
        .lines()
        .find(|line| line.starts_with("heap allocations: "))
        .unwrap_or_else(|| panic!("no heap allocation line in:\n{report}"));
    let mut counts = line
        .trim_start_matches("heap allocations: ")
        .split(|character: char| !character.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u64>().unwrap());
    let (allocations, bytes) = (counts.next().unwrap(), counts.next().unwrap());
    assert!(allocations < 1_000_000, "{allocations} allocations");
    assert!(bytes < 50_000_000, "{bytes} bytes");
}
