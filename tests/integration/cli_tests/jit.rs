// The JIT, which METOREX_JIT=0 turns off.

use super::metorex_cmd;

/// A gem directory that is never made. RubyGems reads the specifications
/// installed in the gem directories at startup, in code the JIT compiles
/// when there are enough of them, so the examples run with none.
const NO_GEMS: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/jit_examples_have_no_gems");

/// Run the example `script` under `environment`, and none of the JIT's
/// settings this process was run with, answering what it printed and the
/// report METOREX_COUNTERS wrote.
fn run_example(script: &str, environment: &[(&str, &str)]) -> (String, String) {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let output = metorex_cmd()
        .current_dir(manifest_dir)
        .env("GEM_HOME", NO_GEMS)
        .env("GEM_PATH", NO_GEMS)
        .env("METOREX_COUNTERS", "1")
        .env_remove("METOREX_JIT")
        .env_remove("METOREX_JIT_CALL_THRESHOLD")
        .envs(environment.iter().copied())
        .arg(format!("{manifest_dir}/tests/_examples/{script}"))
        .output()
        .expect("failed to execute");
    assert!(output.status.success());
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// The count on the report's "units compiled to machine code" line.
fn units_compiled(report: &str) -> u64 {
    report
        .lines()
        .find_map(|line| line.strip_prefix("units compiled to machine code: "))
        .expect("a units compiled line")
        .parse()
        .unwrap()
}

const EVERY_UNIT: [(&str, &str); 2] = [("METOREX_JIT", "1"), ("METOREX_JIT_CALL_THRESHOLD", "1")];

#[test]
fn the_jit_is_on_unless_turned_off() {
    let (_, report) = run_example("cli_flags/fib_calls.rb", &[]);
    assert!(units_compiled(&report) >= 1);
}

#[test]
fn without_the_jit_no_unit_is_compiled_to_machine_code() {
    let (_, report) = run_example("cli_flags/fib_calls.rb", &[("METOREX_JIT", "0")]);
    assert_eq!(units_compiled(&report), 0);
}

#[test]
fn the_jit_compiles_every_unit_on_its_first_run_when_the_threshold_is_one() {
    let (printed, report) = run_example("cli_flags/fib_calls.rb", &EVERY_UNIT);
    assert_eq!(printed, "6765\n");
    assert!(units_compiled(&report) > 100);
}

#[test]
fn the_jit_leaves_a_unit_run_fewer_times_than_the_threshold_to_the_interpreter() {
    let (_, every) = run_example("cli_flags/fib_calls.rb", &EVERY_UNIT);
    let (_, hot) = run_example(
        "cli_flags/fib_calls.rb",
        &[("METOREX_JIT", "1"), ("METOREX_JIT_CALL_THRESHOLD", "1000")],
    );
    assert!(units_compiled(&hot) >= 1);
    assert!(units_compiled(&hot) < units_compiled(&every));
}

#[test]
fn a_unit_whose_instructions_all_call_into_rust_is_left_to_the_interpreter() {
    let (printed, report) = run_example("jit/calls_only.rb", &[("METOREX_JIT", "1")]);
    assert_eq!(
        printed,
        "[\"<done>\", [\"done\", \"done\"], {\"done\" => \"done\"}]\n"
    );
    // The loop alone, and none of the three methods it calls.
    assert_eq!(units_compiled(&report), 1);
}

#[test]
fn a_unit_whose_instructions_mostly_call_into_rust_waits_longer_to_be_compiled() {
    let (printed, report) = run_example("jit/own_thresholds.rb", &[("METOREX_JIT", "1")]);
    assert_eq!(printed, "4950\n24\n");
    // The loop of Integer operations, and not the loop that builds a string.
    assert_eq!(units_compiled(&report), 1);
}

#[test]
fn machine_code_raises_rescues_breaks_and_jumps_as_the_interpreter_does() {
    let (interpreted, _) = run_example("jit/control_flow.rb", &[("METOREX_JIT", "0")]);
    let (compiled, _) = run_example("jit/control_flow.rb", &EVERY_UNIT);
    assert_eq!(compiled, interpreted);
}

/// The output of the example `jit/<name>.rb` under the interpreter and with
/// the JIT compiling every unit on its first run.
fn interpreted_and_compiled(name: &str) -> (String, String) {
    let script = format!("jit/{name}.rb");
    let (interpreted, _) = run_example(&script, &[("METOREX_JIT", "0")]);
    let (compiled, _) = run_example(&script, &EVERY_UNIT);
    (interpreted, compiled)
}

#[test]
fn machine_code_applies_integer_operations_and_leaves_other_operands_to_the_interpreter() {
    let (interpreted, compiled) = interpreted_and_compiled("integer_operands");
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_calls_the_method_each_side_of_a_branch_names_as_the_interpreter_does() {
    let (interpreted, compiled) = interpreted_and_compiled("branching_calls");
    assert_eq!(interpreted, "100\n");
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_loads_symbol_literals_as_the_interpreter_makes_them() {
    let (interpreted, compiled) = interpreted_and_compiled("symbol_literals");
    assert_eq!(
        interpreted,
        "[:plain, :\"two words\", :café]\ntrue\n#<Encoding:UTF-8>\n1\n#<Encoding:BINARY (ASCII-8BIT)>\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_calls_what_a_bare_name_names_after_the_method_or_a_local_of_its_name_changes() {
    let (interpreted, compiled) = interpreted_and_compiled("bare_calls");
    assert_eq!(
        interpreted,
        "[\"hello\"]\n[\"hi\"]\n[\"hi\", \"hi\"]\n[\"hi\", \"hi\"]\n[\"own\"]\n[\"hi\"]\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_calls_a_bare_name_on_the_self_a_block_closed_over() {
    let (interpreted, compiled) = interpreted_and_compiled("bare_calls_in_blocks");
    assert_eq!(
        interpreted,
        "[200, \"ok\"]\n2000\n[:top_level, :top_level]\n"
    );
    assert_eq!(compiled, interpreted);
    let (_, report) = run_example("jit/bare_calls_in_blocks.rb", &[]);
    let left: Vec<&str> = report
        .lines()
        .skip_while(|line| !line.starts_with("bare names machine code left to the interpreter: "))
        .take_while(|line| !line.is_empty())
        .filter(|line| line.contains("Endpoint"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn machine_code_calls_what_a_built_in_value_answers_after_a_method_of_its_name_is_written() {
    let (interpreted, compiled) = interpreted_and_compiled("native_calls");
    assert_eq!(interpreted, "[3]\n[99]\n[3]\n[-1]\n[4]\n");
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_answers_plain_native_calls_as_the_interpreter_does() {
    let (interpreted, compiled) = interpreted_and_compiled("frameless_native_calls");
    assert_eq!(
        interpreted,
        "[true]\n[false]\n[[0, 0, true, nil, nil]]\n[[3, 3, false, 3, 5]]\n[4]\n[1]\n\
         [[40, 0]]\n[[-16, -4]]\n[[4611686018427387904, 0]]\n[[13835058055282163712, 0]]\n\
         [[9223372036854775808, 0]]\n[[0, 4]]\n\
         [[4722366482869645213696, 295147905179352825856]]\n[[7]]\n100\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_calls_what_a_top_level_definition_names_after_it_is_redefined() {
    let (interpreted, compiled) = interpreted_and_compiled("top_level_bare_calls");
    assert_eq!(interpreted, "60\n60\n[2]\n");
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_decides_a_bare_call_at_the_call_as_the_interpreter_decides_it_first() {
    let (interpreted, compiled) = interpreted_and_compiled("routes_decided_at_call");
    assert_eq!(
        interpreted,
        "820\n[6]\n117\n[:local, 1]\n[\"refused 38\", \"refused 39\"]\n40\n80\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_body_of_moves_and_operators_runs_without_its_method_records_as_ruby_runs_it() {
    let (interpreted, compiled) = interpreted_and_compiled("bodies_without_method_records");
    let pass = |made: u32| {
        format!(
            "[:+, [Units::Meter, Units], {made}, [:base, 2]]\n\
             [[10, 11, 12], :kept, {}, 3, [Caller]]\n\
             false\n\
             :from_the_caller\n\
             [\"undefined method '+' for nil\", true]\n\
             [\"Integer#/\", \"Object#halve\"]\n",
            made * 3
        )
    };
    assert_eq!(interpreted, format!("{}{}", pass(1), pass(2)));
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_body_reading_constants_and_its_block_runs_without_its_running_method_as_ruby_runs_it() {
    let (interpreted, compiled) = interpreted_and_compiled("bodies_without_running_methods");
    let pass = |first: u32| {
        format!(
            "[:probe, :probe]\n\
             [false, true]\n\
             [[:probe, :label, :base, {first}], [:probe, :label, :base, {}]]\n\
             [:stopped, :probe]\n\
             [nil, 2]\n\
             [:skipped, :skipped]\n\
             [\"uninitialized constant Probe::UNDEFINED_HERE\", \
             [\"Probe#missing\", \"Object#missing_labels\"]]\n",
            first + 1
        )
    };
    assert_eq!(interpreted, format!("{}{}", pass(1), pass(3)));
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_body_run_without_a_frame_id_lets_a_yielded_block_return_from_where_it_was_written() {
    let (interpreted, compiled) = interpreted_and_compiled("bodies_without_frame_ids");
    let pass = "[[:returned, 1], [:holder, 1]]\n\
                [[:proc, 1], [1, 2]]\n";
    assert_eq!(interpreted, pass.repeat(3));
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_lean_body_takes_keywords_in_any_order_names_itself_in_a_backtrace_and_returns_to_a_trace() {
    let (interpreted, compiled) = interpreted_and_compiled("lean_entries");
    let pass = "[7, 7]\n\
                [\"divided by 0\", \"Sums#divide\"]\n\
                10\n\
                [[:through, 10]]\n\
                42\n\
                \"Sums.halve\"\n\
                4\n\
                [[:through, 4]]\n";
    assert_eq!(interpreted, pass.repeat(2));
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_body_that_cannot_set_the_last_match_keeps_its_callers_and_gives_a_trace_its_return() {
    let (interpreted, compiled) = interpreted_and_compiled("bodies_without_running_code");
    let pass = "\"all\"\n\
                \"nn\"\n\
                [[:through, 4], [:sum, 14], [:through, 4]]\n\
                9\n\
                [[:checked, 8]]\n\
                [[:traced_after, 20]]\n";
    assert_eq!(interpreted, pass.repeat(2));
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_calls_what_a_bare_name_names_on_self_in_nested_blocks() {
    let (interpreted, compiled) = interpreted_and_compiled("nested_bare_calls");
    assert_eq!(
        interpreted,
        "[:b]\n[:main]\n[:counter]\n[:own]\n[[:counter], [:other]]\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_writes_instance_variables_as_the_interpreter_does_whatever_the_shape() {
    let (interpreted, compiled) = interpreted_and_compiled("slot_writes");
    assert_eq!(
        interpreted,
        "[[38, -38, nil], [39, -39, :odd]]\n[[-38, 38, nil], [-39, 39, :odd]]\n\
         [:@left, :@right]\n[:@left, :@right, :@__seen]\nFrozenError\n[1, 2, nil]\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_leaves_calls_on_other_values_to_the_interpreter_once_a_site_gives_up() {
    let (interpreted, compiled) = interpreted_and_compiled("given_up_calls");
    assert_eq!(interpreted, "[\"box\"]\n\"39\"\n[Object]\n70\n");
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_writes_through_writers_as_the_interpreter_calls_them() {
    let (interpreted, compiled) = interpreted_and_compiled("attribute_writes");
    assert_eq!(
        interpreted,
        "[49, -49, 49, 2]\n[49, 2]\n[]\n:kept\nNoMethodError\nFrozenError\n-490\n1049\n3\n"
    );
    assert_eq!(compiled, interpreted);
}

/// How many calls the report counted from `caller` to `callee`, made in
/// Ruby rather than natively.
fn calls_counted(report: &str, caller: &str, callee: &str) -> u64 {
    let path = format!("{caller} -> {callee}");
    report
        .lines()
        .find_map(|line| {
            let mut fields = line.split_whitespace();
            let calls = fields.next()?.parse().ok()?;
            fields.next()?;
            (fields.collect::<Vec<_>>().join(" ") == path).then_some(calls)
        })
        .unwrap_or(0)
}

#[test]
fn machine_code_writes_struct_members_into_their_slots_without_calling_the_writer() {
    let script = "jit/struct_member_writes.rb";
    let (interpreted, interpreted_report) = run_example(script, &[("METOREX_JIT", "0")]);
    let (compiled, compiled_report) = run_example(script, &EVERY_UNIT);
    assert_eq!(interpreted, "[:north, 999]\n[]\nFrozenError\n");
    assert_eq!(compiled, interpreted);
    assert_eq!(
        calls_counted(&interpreted_report, "Object#record", "#level="),
        1001
    );
    assert!(calls_counted(&compiled_report, "Object#record", "#level=") <= 2);
}

#[test]
fn machine_code_reads_through_readers_as_the_interpreter_calls_them() {
    let (interpreted, compiled) = interpreted_and_compiled("attribute_reads");
    assert_eq!(
        interpreted,
        "[700, :first]\n60\n[5550, :first]\n[350, :first]\n80\n1\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_calls_methods_on_main_as_the_interpreter_looks_them_up() {
    let (interpreted, compiled) = interpreted_and_compiled("resolved_calls");
    assert_eq!(
        interpreted,
        "100\n9900\n[:broke]\n117\n-39\n:singleton\n[:not_written, 39]\n780\n0\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_calls_the_native_methods_core_stubs_stand_for_as_the_interpreter_does() {
    let (interpreted, compiled) = interpreted_and_compiled("native_stubs");
    assert_eq!(
        interpreted,
        "70\n[:<<, :<<, :<<]\n\"private method '<<' called for an instance of String\"\n\
         70\n\"0!1!2!\"\n80\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_reads_closed_over_locals_as_the_interpreter_does_however_they_change() {
    let (interpreted, compiled) = interpreted_and_compiled("closed_over_locals");
    assert_eq!(
        interpreted,
        "80\n[20, 20, 20]\n[2, 20]\n[20, -1]\n[:p]\n78\n[-1, 5]\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_closes_blocks_over_what_the_interpreter_does_when_one_scope_makes_several() {
    let (interpreted, compiled) = interpreted_and_compiled("kept_closures");
    assert_eq!(
        interpreted,
        "[39, [39, 78], [39, 79]]\n120\n[19, :held, 21]\n451\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn an_integer_operand_that_turns_out_otherwise_returns_the_run_to_the_interpreter() {
    let (_, report) = run_example("jit/integer_operands.rb", &EVERY_UNIT);
    assert!(returns_to_the_interpreter(&report) > 0);
}

/// The count on the report's "returns from machine code" line.
fn returns_to_the_interpreter(report: &str) -> u64 {
    report
        .lines()
        .find_map(|line| line.strip_prefix("returns from machine code to the interpreter: "))
        .expect("a returns line")
        .parse()
        .unwrap()
}

#[test]
fn a_unit_that_returned_to_the_interpreter_waits_twice_as_long_to_be_compiled_again() {
    let (printed, waiting) = run_example("jit/backoff.rb", &[("METOREX_JIT", "1")]);
    assert_eq!(printed, "1600\n");
    // The add_ones method's own threshold, kept after each return.
    let (_, fixed) = run_example(
        "jit/backoff.rb",
        &[("METOREX_JIT", "1"), ("METOREX_JIT_CALL_THRESHOLD", "53")],
    );
    assert_eq!(returns_to_the_interpreter(&fixed), 4);
    assert_eq!(returns_to_the_interpreter(&waiting), 2);
}

#[test]
fn a_method_defined_with_no_operator_name_keeps_the_machine_code() {
    let (printed, report) = run_example("jit/unrelated_method_defined.rb", &[("METOREX_JIT", "1")]);
    assert_eq!(printed, "79800\n");
    assert_eq!(units_compiled(&report), 1);
    assert_eq!(returns_to_the_interpreter(&report), 0);
}

#[test]
fn recursion_past_the_depth_allowed_raises_as_the_interpreter_does() {
    let (interpreted, compiled) = interpreted_and_compiled("deep_recursion");
    assert_eq!(interpreted, "stack level too deep\n".repeat(5));
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_method_redefined_while_machine_code_runs_is_called_from_then_on() {
    let (interpreted, compiled) = interpreted_and_compiled("method_redefined");
    assert_eq!(interpreted, "2028\n");
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_constant_set_while_machine_code_runs_is_read_from_then_on() {
    let (interpreted, compiled) = interpreted_and_compiled("constant_set");
    assert_eq!(interpreted, "[3, 4, 102, 103]\n");
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_reads_constants_from_their_caches_and_looks_up_the_rest() {
    let (interpreted, compiled) = interpreted_and_compiled("constant_reads");
    assert_eq!(
        interpreted,
        "[3, Binding, :Undefined, 4, Binding, :Undefined, 5, Binding, :Undefined]\n[7, 8, 9]\n"
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_hands_a_block_literal_unmade_to_the_method_its_site_cached() {
    let (interpreted, compiled) = interpreted_and_compiled("literals_handed_unmade");
    let pass = r#"[6, 300, 20, "at 1", [[0, 0], [0, 1], [1, 0], [1, 1]]]"#;
    assert_eq!(interpreted, format!("{pass}\n{pass}\n{pass}\n"));
    assert_eq!(compiled, interpreted);
}

#[test]
fn an_instance_variable_read_follows_a_change_of_shape() {
    let (interpreted, compiled) = interpreted_and_compiled("shape_changed");
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_tracepoint_enabled_while_machine_code_runs_sees_each_line_from_then_on() {
    let (interpreted, compiled) = interpreted_and_compiled("tracepoint_enabled");
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_trace_func_set_while_machine_code_runs_sees_each_line_from_then_on() {
    let (interpreted, compiled) = interpreted_and_compiled("trace_func_set");
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_local_set_through_a_binding_is_seen_by_machine_code() {
    let (interpreted, compiled) = interpreted_and_compiled("binding_taken");
    assert_eq!(interpreted, "37\n");
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_bare_super_in_a_return_modifier_hands_on_the_arguments_once_compiled() {
    let (compiled, _) = run_example(
        "jit/zsuper_in_a_prepended_module_when_hot.rb",
        &[("METOREX_JIT", "1"), ("METOREX_JIT_CALL_THRESHOLD", "1")],
    );
    assert_eq!(compiled, "40000\n");
}

#[test]
fn a_tracepoint_hears_the_native_calls_of_compiled_code() {
    let (interpreted, _) = run_example(
        "stdlib_libraries/power_assert_method_chain.rb",
        &[("METOREX_JIT", "0")],
    );
    let (compiled, _) = run_example("stdlib_libraries/power_assert_method_chain.rb", &EVERY_UNIT);
    assert_eq!(compiled, interpreted);
}

#[test]
fn machine_code_reads_and_writes_locals_as_the_interpreter_does() {
    let (interpreted, compiled) = interpreted_and_compiled("inline_locals");
    assert_eq!(interpreted, "[1225, 50, [nil, 1, 1], 20, 6]\n");
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_method_body_holds_its_parameters_and_locals_in_registers() {
    let (interpreted, compiled) = interpreted_and_compiled("locals_in_registers");
    assert_eq!(
        interpreted,
        concat!(
            "160400\n12\n10\n5\n",
            "total 10\n10\ntotal 10\n10\n",
            "step nil\nstep 5\nstep 10\n10\n",
            "step nil\nstep 5\nstep 10\n10\n",
        )
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_method_body_making_no_call_by_name_runs_with_its_frame_unpushed() {
    let (interpreted, compiled) = interpreted_and_compiled("unpushed_frames");
    let pass = concat!(
        "true\n3\n[0, 1, 2]\n:yielded\n\"no block given (yield)\"\n",
        "7\n4\n[\"'Amount#-'\", \"'Counter#minus'\"]\n:Absent\n",
        "\"negative\"\n\"'Counter#check'\"\n2\n",
    );
    assert_eq!(interpreted, format!("401\n{pass}{pass}"));
    assert_eq!(compiled, interpreted);
}

#[test]
fn keywords_filling_each_keyword_parameter_are_written_into_the_callees_registers() {
    let (interpreted, compiled) = interpreted_and_compiled("keywords_in_registers");
    let pass = "5\n11\n\"'Object#checked'\"\n\"negative\"\n\"'Object#checked'\"\n";
    assert_eq!(
        interpreted,
        format!(
            "81400\n12\n13\n10\n{pass}{pass}{}",
            "\"missing keyword: :right\"\n\"unknown keyword: :up\"\n1\n:removed\n"
        )
    );
    assert_eq!(compiled, interpreted);
}

#[test]
fn a_method_define_method_made_from_a_block_runs_its_body_as_ruby_does() {
    let (interpreted, compiled) = interpreted_and_compiled("define_method_bodies");
    let pass = |count: u8| {
        format!(
            "{count}\n1\n6\n5\n3\n9\n{count}\n:given\n\"'block in <main>'\"\n{}",
            "\"wrong number of arguments (given 2, expected 1)\"\n"
        )
    };
    let holder = "3\n5\n:inside\n:inside\n2\n4\n8\n";
    assert_eq!(
        interpreted,
        format!(
            "878200\n:b\n1\n{}{}{holder}{holder}1\n1\n",
            pass(1),
            pass(2)
        )
    );
    assert_eq!(compiled, interpreted);
}
