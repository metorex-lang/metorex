// What a method call costs, as METOREX_COUNTERS=1 reports it.

use super::metorex_cmd;

/// Run the example `calls/<name>.rb` with METOREX_COUNTERS=1, answering what
/// it printed and the report.
fn run_counted(name: &str) -> (String, String) {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("METOREX_COUNTERS", "1")
        .arg(format!("{manifest_dir}/tests/_examples/calls/{name}.rb"))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// The calls and the heap allocations on the report line for `path`.
fn calls_and_allocations(report: &str, path: &str) -> (u64, u64) {
    let line = report
        .lines()
        .find(|line| line.trim_end().ends_with(path))
        .unwrap_or_else(|| panic!("no line ends with {path:?} in:\n{report}"));
    let counts: Vec<u64> = line
        .split_whitespace()
        .map_while(|word| word.parse().ok())
        .collect();
    (counts[0], counts[1])
}

#[test]
fn a_bare_call_on_a_plain_instance_makes_at_most_two_heap_allocations() {
    let (printed, report) = run_counted("plain_instance_calls");
    assert_eq!(printed, "1000\n");
    let (calls, allocations) = calls_and_allocations(&report, "Counter#bare_call -> Counter#blank");
    assert_eq!(calls, 1000);
    assert!(allocations <= 2 * calls, "{allocations} allocations");
}

#[test]
fn a_call_with_self_on_a_plain_instance_makes_at_most_two_heap_allocations() {
    let (_, report) = run_counted("plain_instance_calls");
    let (calls, allocations) = calls_and_allocations(&report, "Counter#self_call -> Counter#blank");
    assert_eq!(calls, 1000);
    assert!(allocations <= 2 * calls, "{allocations} allocations");
}

#[test]
fn a_call_of_a_native_alias_makes_fewer_than_seven_heap_allocations() {
    let (printed, report) = run_counted("native_alias_calls");
    assert_eq!(printed, "1000\ntrue\n");
    let (calls, allocations) = calls_and_allocations(&report, "Shelf#vacant_call -> Array#vacant?");
    assert_eq!(calls, 1001);
    assert!(allocations < 7 * calls, "{allocations} allocations");
}

#[test]
fn a_regexp_match_predicate_makes_fewer_than_three_heap_allocations_in_the_native_method() {
    let (printed, report) = run_counted("match_predicate_calls");
    assert_eq!(
        printed,
        "500\nfalse\nfalse\ntrue\ntrue\nfalse\ntrue\ntrue\ntrue\n"
    );
    let (calls, allocations) =
        calls_and_allocations(&report, "Segmenter#breaks? -> Regexp#match? (native)");
    assert_eq!(calls, 1001);
    assert!(allocations < 3 * calls, "{allocations} allocations");
}

#[test]
fn a_hash_read_keyed_by_a_plain_instance_makes_fewer_than_two_heap_allocations() {
    let (printed, report) = run_counted("instance_key_lookups");
    assert_eq!(
        printed,
        "1500\nnil\n:one\n:pair\nnil\n:shared\n:listing\n:lone\n:before\nnil\n:before\n"
    );
    let (calls, allocations) = calls_and_allocations(&report, "<main> -> Spacing#glue_for");
    assert_eq!(calls, 1001);
    assert!(allocations < 2 * calls, "{allocations} allocations");
}

#[test]
fn a_method_written_under_using_takes_the_plain_entry_with_its_refinements_in_force() {
    let (printed, report) = run_counted("refined_method_calls");
    assert_eq!(printed, "144000\n36.0\n432\nLABEL\n");
    assert!(!report.contains("Ruler#width, "), "{report}");
    assert!(
        report.contains("#points, defined in a refinement"),
        "{report}"
    );
}

#[test]
fn calls_leave_the_method_state_where_it_was() {
    let (printed, _) = run_counted("method_state_across_calls");
    assert_eq!(printed, "0\n");
}

#[test]
fn a_send_naming_a_reader_reads_the_variable_without_a_call() {
    let (printed, report) = run_counted("send_to_readers");
    assert_eq!(
        printed,
        concat!(
            "[3, 100]\n",
            "100\n",
            "1000\n",
            ":missing\n",
            "\"private method 'keys' called for class Tables\"\n"
        )
    );
    let (calls, _) = calls_and_allocations(&report, "<main> -> Tables#bump");
    assert_eq!(calls, 100);
    assert!(!report.contains("-> Tables.keys"), "{report}");
    assert!(!report.contains("-> Tables#count"), "{report}");
}

#[test]
fn a_call_on_a_regexp_or_a_range_is_answered_from_the_call_site_until_a_method_is_added() {
    let (printed, _) = run_counted("value_receiver_calls");
    assert_eq!(
        printed,
        concat!(
            "[Regexp, Range]\n",
            "202\n",
            "[:own, Range]\n",
            "[Regexp, Range]\n",
            "[:reopened, :reopened_range]\n"
        )
    );
}

#[test]
fn a_call_on_a_class_or_a_module_is_answered_from_the_call_site_until_its_method_changes() {
    let (printed, _) = run_counted("class_method_call_site_kept");
    assert_eq!(
        printed,
        concat!(
            "first\n",
            "first\n",
            "[word]\n",
            "[word]\n",
            "5\n",
            "5\n",
            "second\n",
            "second\n",
            "private method 'title' called for class Report\n",
            "second\n",
            "second\n",
            "3\n",
            "protected method 'counted' called for class Report\n"
        )
    );
}

#[test]
fn a_top_level_define_method_runs_on_main_and_writes_the_variables_its_block_closed_over() {
    let (printed, _) = run_counted("top_level_bmethod_calls");
    assert_eq!(printed, "main\n4\nmain\n4\n3\n");
}

#[test]
fn keywords_written_as_pairs_reach_each_kind_of_callee() {
    let (printed, _) = run_counted("literal_keyword_calls");
    assert_eq!(
        printed,
        "3\n6\n11\n12\n0\n2\n4\n[1, {second: 2, third: 3}]\n{a: 1, b: 2}\n{c: 3}\n{\"d\" => 4, e: 5}\n33\n8\n\"hello X?\"\n{a: 1, b: 2}\n{a: 1, b: 2}\n{a: 300, b: 300}\n12\n-3\n\"missing keyword: :left\"\n\"unknown keyword: :middle\"\n"
    );
}

#[test]
fn keywords_written_as_pairs_bind_into_a_compiled_callers_known_method() {
    let (printed, _) = run_counted("hot_keyword_calls");
    assert_eq!(
        printed,
        "45150\n309\n[\"n0\", \"n1\"]\n[1, {other: 2}]\n[[1, [2], Proc, :block]]\n[[1, false], [2, false]]\n[[9, 4, \"shape\"]]\n[\"missing keyword: :left\"]\n[\"unknown keyword: :middle\"]\n"
    );
}

#[test]
fn a_block_literal_made_again_closes_over_the_variables_of_the_pass_it_runs_in() {
    let (printed, _) = run_counted("refreshed_block_literals");
    let listed = "[:at_top, :count, :kept, :listed, :maker, :odd, :pass, :read, :total]";
    assert_eq!(
        printed,
        format!(
            "[0, 1, 2]\n[[{listed}, nil], [{listed}, 1], [{listed}, nil]]\n[0, 1, 2]\n[0, 1, 2]\n[0, 1, 2]\n[17, 18, 19]\n[14, 15, 16]\n44850\n"
        )
    );
}

/// The count on the report line that starts with `label`.
fn reported_count(report: &str, label: &str) -> u64 {
    report
        .lines()
        .find_map(|line| line.strip_prefix(label))
        .and_then(|count| count.trim().parse().ok())
        .unwrap_or_else(|| panic!("no {label:?} line in:\n{report}"))
}

#[test]
fn a_block_literal_made_once_its_method_yields_reads_where_the_call_was_written() {
    let (printed, report) = run_counted("unmade_block_literals");
    let pass = r#"[[[[0, "caller", 2, "unmade_block_literals.rb"], [1, "caller", 2, "unmade_block_literals.rb"]], 1], 300, 10, [true, false], 8]"#;
    assert_eq!(printed, format!("{pass}\n{pass}\n{pass}\n44850\n"));
    let handed = reported_count(&report, "block literals handed unmade: ");
    assert!(handed >= 300, "{handed} literals handed unmade");
}

#[test]
fn a_block_literal_on_the_first_call_of_its_site_is_handed_unmade() {
    let (printed, report) = run_counted("yield_to_unmade_literal");
    assert_eq!(printed, "1000\n499500\n");
    assert_eq!(reported_count(&report, "block literals handed unmade: "), 1);
}

#[test]
fn yielding_to_a_literal_handed_unmade_builds_no_block() {
    let (printed, report) = run_counted("yields_build_no_block");
    assert_eq!(printed, "1000 499500\n");
    assert_eq!(reported_count(&report, "blocks built: "), 0);
}

#[test]
fn array_sum_with_a_block_adds_what_the_block_answers() {
    let (printed, _) = run_counted("sum_block_calls");
    assert_eq!(printed, "30000\n7.0\n0\n\"AB\"\n13\n");
}

#[test]
fn a_native_alias_on_array_and_hash_answers_what_the_aliased_method_answers() {
    let (printed, _) = run_counted("native_alias_predicates");
    assert_eq!(printed, "0\nfalse\ntrue\n");
}

#[test]
fn a_hash_subclass_reads_and_writes_through_super_with_its_keys_downcased() {
    let (printed, _) = run_counted("hash_subclass_super_reads");
    assert_eq!(printed, "1000\n{\"x-trace\" => \"abc\"}\n\"abc\"\nnil\n");
}

#[test]
fn a_call_filling_every_optional_parameter_enters_plainly_and_one_leaving_a_default_does_not() {
    let (printed, report) = run_counted("optional_parameter_calls");
    assert_eq!(
        printed,
        concat!(
            "before:2\n",
            "other:2\n",
            "[1, 5, 3]\n",
            "[1, 2, 3]\n",
            "[4, :given, nil]\n",
            "[4, :default, :default]\n",
            "1560\n",
            "13\n",
            "4\n",
            "wrong number of arguments (given 0, expected 1..2)\n",
        )
    );
    assert!(!report.contains("Endpoint#counted, "), "{report}");
    assert!(
        report.contains("Endpoint#run_filters, argument count"),
        "{report}"
    );
    assert!(
        report.contains("Endpoint#noted, default assigning a local"),
        "{report}"
    );
}

#[test]
fn a_method_declaring_a_block_parameter_enters_plainly_and_binds_the_block_or_nil() {
    let (printed, report) = run_counted("block_parameter_calls");
    assert_eq!(
        printed,
        concat!(
            "80\n",
            "2\n",
            "4\n",
            "\"no missing\"\n",
            "1\n",
            "[NilClass, false]\n",
            "[Proc, true]\n",
            "13\n",
            "11\n",
            "30\n",
            ":replaced\n",
            "-4\n",
            "2\n",
            "\"wrong number of arguments (given 0, expected 1)\"\n",
        )
    );
    assert!(!report.contains("Reader#read, "), "{report}");
    assert!(!report.contains("Reader#scaled, "), "{report}");
}

#[test]
fn a_symbol_answers_its_character_methods_and_the_object_methods_it_shares() {
    let (printed, _) = run_counted("symbol_character_calls");
    assert_eq!(
        printed,
        concat!(
            "22\n",
            "[6, 16]\n",
            ":BEFORE\n",
            "true\n",
            "false\n",
            "\"SHOUT\"\n",
            "true\n",
            "\":before\"\n",
            "true\n",
            ":beforf\n",
        )
    );
}
