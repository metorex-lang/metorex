use super::run_example;

#[test]
fn test_parser_pattern_matching_execution() {
    let expected = "two\nstopping\nother number\none point zero\nfive\n";
    let output = run_example("control_flow/test_pattern_matching.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_guard_execution() {
    let expected = "Warm\nLarge hundred\n";
    let output = run_example("control_flow/case_guard.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_array_destructure_execution() {
    let expected = "a=1, b=2, c=3\nFirst: 1\nRest: [2, 3, 4, 5]\nFirst: 1, Last: 5\nMiddle: [2, 3, 4]\nSum: 10\nFirst is 1, last is 4\n";
    let output = run_example("control_flow/case_array_destructure.rb");
    assert_eq!(output, expected);
}

#[test]
fn an_array_pattern_ending_in_a_bare_rest_matches_longer_arrays_in_a_method() {
    let output = run_example("control_flow/array_pattern_rest_in_a_method.rb");
    assert_eq!(output, "1\n3\n[4, 5]\n:none\n");
}

#[test]
fn test_control_flow_case_object_destructure_execution() {
    let expected = "Point at (10, 20)\nName: Alice, Age: 30\nAlice is 30 years old\n";
    let output = run_example("control_flow/case_object_destructure.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_variable_binding_execution() {
    let expected = "Matched: 42\nNot Found\nWorking age: 25\n";
    let output = run_example("control_flow/case_variable_binding.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_type_basic_execution() {
    let expected = "It's an integer\nIt's a string\nIt's an array\nIt's a hash\nFloat\n";
    let output = run_example("control_flow/case_type_basic.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_type_custom_class_execution() {
    let expected =
        "It's a dog!\nBuddy says woof!\nIt's a cat!\nWhiskers says meow!\nIt's just a string\n";
    let output = run_example("control_flow/case_type_custom_class.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_type_mixed_execution() {
    let expected = "It's an integer: 42\nGeneric string\nProcessing integer: 20\nProcessing float: 4.71\nProcessing string: TEST\nProcessing array of 3 elements\nProcessing hash with 2 keys\n";
    let output = run_example("control_flow/case_type_mixed.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_expr_inline_execution() {
    let expected = "two\nten\nfirst\n";
    let output = run_example("control_flow/case_expr_inline.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_expr_block_execution() {
    let expected = "two\ngreeting\nit's an integer\n";
    let output = run_example("control_flow/case_expr_block.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_expr_mixed_execution() {
    let expected = "Hello, Alice!\ntwo\nB\nweekend\n";
    let output = run_example("control_flow/case_expr_mixed.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_expression_basic_execution() {
    let expected = "two\nThe answer!\n\na=1, b=2\n";
    let output = run_example("control_flow/case_expression_basic.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_expression_patterns_execution() {
    let expected = "6\n10\n84\nIt's an integer\nmatches anything\n30\n";
    let output = run_example("control_flow/case_expression_patterns.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_expression_nested_execution() {
    let expected = "25\nall match\n1\n20\n3\n30\nfruit\n120\n150\nundefined state\n";
    let output = run_example("control_flow/case_expression_nested.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_case_multi_value_execution() {
    let expected = "small\nmedium\nlarge\nGood\nsuccess\n";
    let output = run_example("control_flow/case_multi_value.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_logical_operators_execution() {
    let expected = "false\ntrue\nfalse\ntrue\n42\n\ntrue\nfalse\ntrue\n";
    let output = run_example("control_flow/logical_operators.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_logical_operators_parens_execution() {
    let expected = "false\ntrue\nfalse\ntrue\n42\n\ntrue\nfalse\ntrue\n";
    let output = run_example("control_flow/logical_operators_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_bang_operator_execution() {
    let expected = "false\ntrue\ntrue\ntrue\ntrue\n";
    let output = run_example("control_flow/bang_operator.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_bang_operator_parens_execution() {
    let expected = "false\ntrue\ntrue\ntrue\ntrue\n";
    let output = run_example("control_flow/bang_operator_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_in_basic_execution() {
    let expected = "42\nhello\n1\n2\n3\n99\n";
    let output = run_example("control_flow/case_in_basic.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_in_basic_parens_execution() {
    let expected = "42\nhello\n1\n2\n3\n99\n";
    let output = run_example("control_flow/case_in_basic_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_in_else_execution() {
    let expected = "no match\nnil or other\n";
    let output = run_example("control_flow/case_in_else.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_in_else_parens_execution() {
    let expected = "no match\nnil or other\n";
    let output = run_example("control_flow/case_in_else_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_if_expression_execution() {
    let expected = "42\n2\n\n10\npositive\n";
    let output = run_example("control_flow/if_expression.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_if_expression_parens_execution() {
    let expected = "42\n2\n\n10\npositive\n";
    let output = run_example("control_flow/if_expression_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_range_pattern_execution() {
    let expected = "B\nmid\ninclusive or out\n";
    let output = run_example("control_flow/case_range_pattern.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_range_pattern_parens_execution() {
    let expected = "B\nmid\ninclusive or out\n";
    let output = run_example("control_flow/case_range_pattern_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_range_of_constants_execution() {
    let expected = "none\nnone\nup\npaeth\ninside\noutside\n";
    let output = run_example("control_flow/case_range_of_constants.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_as_expression_execution() {
    let expected = "two\n2\ntrue\n31\n";
    let output = run_example("control_flow/case_as_expression.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_as_expression_parens_execution() {
    let expected = "two\n2\ntrue\n31\n";
    let output = run_example("control_flow/case_as_expression_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_multi_when_execution() {
    let expected = "small\nsmall\nmedium\nlarge\nother\n";
    let output = run_example("control_flow/case_multi_when.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_case_multi_when_parens_execution() {
    let expected = "small\nsmall\nmedium\nlarge\nother\n";
    let output = run_example("control_flow/case_multi_when_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_ternary_operator_execution() {
    let expected = "yes\nno\nbig\nb\n";
    let output = run_example("control_flow/ternary.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_ternary_operator_parens_execution() {
    let expected = "yes\nno\nbig\nb\n";
    let output = run_example("control_flow/ternary_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_unless_else_execution() {
    let expected = "not big\ntruthy path\n";
    let output = run_example("control_flow/unless_else.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_unless_else_parens_execution() {
    let expected = "not big\ntruthy path\n";
    let output = run_example("control_flow/unless_else_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_catch_throw_execution() {
    let expected = "thrown value\nblock value\nunwound to the outer catch\n-4\nnil\nObject\nmatched by identity\nUncaughtThrowError\nuncaught throw :b\nLocalJumpError\n";
    let output = run_example("control_flow/catch_throw.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_kernel_loop() {
    let expected = concat!(
        "10\n123\nnil\n3\nnil\n1\n",
        "anonymous subclass ended the loop\n",
        "ArgumentError: not swallowed\ntrue\n"
    );
    let output = run_example("control_flow/kernel_loop.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_kernel_loop_no_parens() {
    let expected = concat!(
        "10\n123\nnil\n3\nnil\n1\n",
        "anonymous subclass ended the loop\n",
        "ArgumentError: not swallowed\ntrue\n"
    );
    let output = run_example("control_flow/kernel_loop_no_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_throw_and_tap() {
    let expected = concat!(
        "3\nnil\n",
        "ArgumentError: wrong number of arguments (given 3, expected 1..2)\n",
        "ArgumentError\nUncaughtThrowError\ntrue\ntrue\n",
        "LocalJumpError: no block given (yield)\nfalse\nfalse\n"
    );
    let output = run_example("control_flow/throw_and_tap.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_throw_and_tap_parens() {
    let expected = concat!(
        "3\nnil\n",
        "ArgumentError: wrong number of arguments (given 3, expected 1..2)\n",
        "ArgumentError\nUncaughtThrowError\ntrue\ntrue\n",
        "LocalJumpError: no block given (yield)\nfalse\nfalse\n"
    );
    let output = run_example("control_flow/throw_and_tap_parens.rb");
    assert_eq!(output, expected);
}

/// The expected output of both `control_flow/jumps_as_values` variants, which
/// differ only in whether the calls are written with parentheses.
const JUMPS_AS_VALUES_OUTPUT: &str = "[1, 0, 2]\n123\nnil\nnil\nnil\nnil\ntrue\n:doubled\n42\n";

#[test]
fn test_control_flow_jumps_as_values_execution() {
    let output = run_example("control_flow/jumps_as_values.rb");
    assert_eq!(output, JUMPS_AS_VALUES_OUTPUT);
}

#[test]
fn test_control_flow_jumps_as_values_no_parens_execution() {
    let output = run_example("control_flow/jumps_as_values_no_parens.rb");
    assert_eq!(output, JUMPS_AS_VALUES_OUTPUT);
}

/// The expected output of both `control_flow/for_loops` variants.
const FOR_LOOPS_OUTPUT: &str =
    "[3, 6]\n[1, 2]\n[3, 4]\n1\n3\n[1, [2, 3]]\n8\n[1, 3]\n1..3\n10\n[6, 6]\n";

#[test]
fn test_control_flow_for_loops_execution() {
    let output = run_example("control_flow/for_loops.rb");
    assert_eq!(output, FOR_LOOPS_OUTPUT);
}

#[test]
fn test_control_flow_for_loops_no_parens_execution() {
    let output = run_example("control_flow/for_loops_no_parens.rb");
    assert_eq!(output, FOR_LOOPS_OUTPUT);
}

/// The expected output of both `control_flow/post_test_loops` variants.
const POST_TEST_LOOPS_OUTPUT: &str = "1\n[0, 1, 2, 3]\n[0, 1, 3]\n[0, 0, 0, 1, 2]\n123\nnil\n3\n";

#[test]
fn test_control_flow_post_test_loops_execution() {
    let output = run_example("control_flow/post_test_loops.rb");
    assert_eq!(output, POST_TEST_LOOPS_OUTPUT);
}

#[test]
fn test_control_flow_post_test_loops_no_parens_execution() {
    let output = run_example("control_flow/post_test_loops_no_parens.rb");
    assert_eq!(output, POST_TEST_LOOPS_OUTPUT);
}

/// The expected output of both `control_flow/case_when_forms` variants, which differ only
/// in whether the calls are written with parentheses.
const CASE_WHEN_FORMS_OUTPUT: &str = "\"second\"\n\"even\"\n\"small and odd\"\n\"large and odd\"\n[]\n[1, 2]\n42\n[2, 2, 6]\n\"before\"\n\"same\"\n\"after\"\n";

#[test]
fn test_control_flow_case_when_forms_execution() {
    let output = run_example("control_flow/case_when_forms.rb");
    assert_eq!(output, CASE_WHEN_FORMS_OUTPUT);
}

#[test]
fn test_control_flow_case_when_forms_no_parens_execution() {
    let output = run_example("control_flow/case_when_forms_no_parens.rb");
    assert_eq!(output, CASE_WHEN_FORMS_OUTPUT);
}

/// The expected output of both `control_flow/yield_placement` variants.
const YIELD_PLACEMENT_OUTPUT: &str = "2\ntrue\ntrue\ntrue\n";

#[test]
fn test_control_flow_yield_placement_execution() {
    let output = run_example("control_flow/yield_placement.rb");
    assert_eq!(output, YIELD_PLACEMENT_OUTPUT);
}

#[test]
fn test_control_flow_yield_placement_no_parens_execution() {
    let output = run_example("control_flow/yield_placement_no_parens.rb");
    assert_eq!(output, YIELD_PLACEMENT_OUTPUT);
}

/// The expected output of both `control_flow/flip_flop` variants, which
/// differ only in whether the calls are written with parentheses.
const FLIP_FLOP_OUTPUT: &str = concat!(
    "[4, 5, 6]\n",
    "[4, 5, 6, 7, 8, 9]\n",
    "[4]\n",
    "[1, 2, 7, 8]\n"
);

#[test]
fn test_control_flow_flip_flop_execution() {
    let output = run_example("control_flow/flip_flop.rb");
    assert_eq!(output, FLIP_FLOP_OUTPUT);
}

#[test]
fn test_control_flow_flip_flop_parens_execution() {
    let output = run_example("control_flow/flip_flop_parens.rb");
    assert_eq!(output, FLIP_FLOP_OUTPUT);
}

/// The expected output of both `control_flow/return_from_nested_blocks`
/// variants, which differ only in whether the calls are written with
/// parentheses.
const RETURN_FROM_NESTED_BLOCKS_OUTPUT: &str = concat!(
    ":from_the_inner_block\n",
    ":from_the_saved_block\n",
    "SyntaxError\n",
    "unexpected return\n",
);

#[test]
fn test_control_flow_return_from_nested_blocks_execution() {
    let output = run_example("control_flow/return_from_nested_blocks.rb");
    assert_eq!(output, RETURN_FROM_NESTED_BLOCKS_OUTPUT);
}

#[test]
fn test_control_flow_return_from_nested_blocks_no_parens_execution() {
    let output = run_example("control_flow/return_from_nested_blocks_no_parens.rb");
    assert_eq!(output, RETURN_FROM_NESTED_BLOCKS_OUTPUT);
}

#[test]
fn test_control_flow_pattern_matching_in_execution() {
    let expected = "empty\none integer 4\na pair\nseven, then 2 more\nAda is 36\nprivileged\nid 11 with 2 extra\norigin\npoint 3,4\na name\nunknown\npinned match\n8080\ntrue\nfalse\n6\nok starting at 1\n{x: 1}: key not found: :y\ny\n{x: 1}\n[1, 2]: 3 === 2 does not return true\n{x: 1}\n";
    let output = run_example("control_flow/pattern_matching_in.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_control_flow_pattern_matching_in_no_parens_execution() {
    let expected = "empty\none integer 4\na pair\nseven, then 2 more\nAda is 36\nprivileged\nid 11 with 2 extra\norigin\npoint 3,4\na name\nunknown\npinned match\n8080\ntrue\nfalse\n6\nok starting at 1\n{x: 1}: key not found: :y\ny\n{x: 1}\n[1, 2]: 3 === 2 does not return true\n{x: 1}\n";
    let output = run_example("control_flow/pattern_matching_in_no_parens.rb");
    assert_eq!(output, expected);
}

/// The expected output of both `control_flow/break_from_a_finished_call`
/// variants.
const BREAK_FROM_A_FINISHED_CALL_OUTPUT: &str = "\"break from proc-closure\"\nLocalJumpError\nLocalJumpError\nLocalJumpError\n:returned\n:from_super\nrefused: def stops; break; end\nrefused: module Stops; break; end\n";

#[test]
fn test_control_flow_break_from_a_finished_call_execution() {
    let output = run_example("control_flow/break_from_a_finished_call.rb");
    assert_eq!(output, BREAK_FROM_A_FINISHED_CALL_OUTPUT);
}

#[test]
fn test_control_flow_break_from_a_finished_call_no_parens_execution() {
    let output = run_example("control_flow/break_from_a_finished_call_no_parens.rb");
    assert_eq!(output, BREAK_FROM_A_FINISHED_CALL_OUTPUT);
}

/// The expected output of both `control_flow/redo_forms` variants.
const REDO_FORMS_OUTPUT: &str = "[1, 1, 2]\n[1, 2, 2, 3, 3, 4]\n[1, 2, 3, 3, 3, 3]\n[1, 10, 100, 1, 10, 100, 2, 20, 200, 3, 30, 300]\nSyntaxError\n";

#[test]
fn test_control_flow_redo_forms_execution() {
    let output = run_example("control_flow/redo_forms.rb");
    assert_eq!(output, REDO_FORMS_OUTPUT);
}

#[test]
fn test_control_flow_redo_forms_no_parens_execution() {
    let output = run_example("control_flow/redo_forms_no_parens.rb");
    assert_eq!(output, REDO_FORMS_OUTPUT);
}

/// The expected output of both `control_flow/case_clause_bodies` variants.
const CASE_CLAUSE_BODIES_OUTPUT: &str = concat!(
    "\"ok\"\n",
    "\"created\"\n",
    "\"operator\"\n",
    "\"operator\"\n",
    "\"keyword\"\n",
    "\"other\"\n",
    "\"service is up\"\n",
    "\"service is down\"\n",
    "\"UNKNOWN\"\n",
);

#[test]
fn test_control_flow_case_clause_bodies_execution() {
    let output = run_example("control_flow/case_clause_bodies.rb");
    assert_eq!(output, CASE_CLAUSE_BODIES_OUTPUT);
}

#[test]
fn test_control_flow_case_clause_bodies_no_parens_execution() {
    let output = run_example("control_flow/case_clause_bodies_no_parens.rb");
    assert_eq!(output, CASE_CLAUSE_BODIES_OUTPUT);
}

/// The expected output of both `control_flow/break_inside_expression`
/// variants.
const BREAK_INSIDE_EXPRESSION_OUTPUT: &str = ":middle\n20\n:stopped\n[1, 2]\n";

#[test]
fn test_control_flow_break_inside_expression_execution() {
    let output = run_example("control_flow/break_inside_expression.rb");
    assert_eq!(output, BREAK_INSIDE_EXPRESSION_OUTPUT);
}

#[test]
fn test_control_flow_break_inside_expression_no_parens_execution() {
    let output = run_example("control_flow/break_inside_expression_no_parens.rb");
    assert_eq!(output, BREAK_INSIDE_EXPRESSION_OUTPUT);
}

const DO_WHILE_JUMPS_AND_CASE_CONSTANTS_OUTPUT: &str = concat!(
    "14\n",
    "19\n",
    "\"invoice 1042\"\n",
    "\"small\"\n",
    "\"limit\"\n",
    "\"other\"\n",
    ":whole\n",
    ":float\n",
    ":fraction\n",
);

#[test]
fn test_control_flow_do_while_jumps_and_case_constants_execution() {
    let output = run_example("control_flow/do_while_jumps_and_case_constants.rb");
    assert_eq!(output, DO_WHILE_JUMPS_AND_CASE_CONSTANTS_OUTPUT);
}

#[test]
fn test_control_flow_do_while_jumps_and_case_constants_no_parens_execution() {
    let output = run_example("control_flow/do_while_jumps_and_case_constants_no_parens.rb");
    assert_eq!(output, DO_WHILE_JUMPS_AND_CASE_CONSTANTS_OUTPUT);
}

/// The expected output of both `control_flow/jump_assignments` variants.
const JUMP_ASSIGNMENTS_OUTPUT: &str = "8\n[2, 4]\n4\n4\n";

#[test]
fn test_control_flow_jump_assignments_execution() {
    let output = run_example("control_flow/jump_assignments.rb");
    assert_eq!(output, JUMP_ASSIGNMENTS_OUTPUT);
}

#[test]
fn test_control_flow_jump_assignments_no_parens_execution() {
    let output = run_example("control_flow/jump_assignments_no_parens.rb");
    assert_eq!(output, JUMP_ASSIGNMENTS_OUTPUT);
}

#[test]
fn a_pattern_guard_may_hold_a_nested_pattern_match() {
    let output = run_example("control_flow/pattern_guard_with_a_nested_match.rb");
    assert_eq!(
        output,
        "string \"011\" coerces to 11\ninteger 7\nother hash 1\nother hash 2\ntrue\n\"7\"\n7\n"
    );
}

#[test]
fn a_break_in_a_nested_block_ends_only_the_call_it_was_given_to() {
    let output = run_example("control_flow/break_in_a_block_inside_map.rb");
    assert_eq!(
        output,
        concat!(
            "[[1, true], [2, false], [3, false]]\n",
            "[5, 10]\n",
            "[nil, :stop]\n",
            "true\n",
            "[1, 2]\n",
            "false\n",
            "[1, 2]\n",
            "false\n",
            "[1]\n",
            "false\n",
            "[1, 2, 3]\n",
        )
    );
}

#[test]
fn a_block_handed_to_a_proc_that_takes_none_is_dropped() {
    let output = run_example("control_flow/block_handed_to_a_proc_stays_with_it.rb");
    assert_eq!(
        output,
        concat!(
            "[:load, :no_block]\n[:none, :given]\n1\n",
            "[:save, :no_block]\n[:none, :given]\n2\n",
            "[[:run, :no_block], :inner]\n[:x, :no_block]\n",
        )
    );
}

#[test]
fn next_from_a_rescue_ends_the_block_run() {
    let output = run_example("control_flow/next_from_a_rescue_in_a_block.rb");
    assert_eq!(
        output,
        concat!(
            "[10, :skipped, 30]\n",
            "4\n",
            ":bad\n",
            "[[:ensure, 1], [:ensure, 2], 2]\n",
            ":from_rescue\n",
            ":from_rescue\n",
            ":plain\n",
        )
    );
}

#[test]
fn a_do_block_with_ensure_runs_its_body() {
    let output = run_example("control_flow/do_block_with_ensure_runs_its_body.rb");
    assert_eq!(output, "[:example, :ensured]\ntrue\n\"1\"\ntrue\n");
}

#[test]
fn return_inside_instance_eval_leaves_the_method() {
    let output = run_example("control_flow/return_inside_instance_eval_leaves_the_method.rb");
    assert_eq!(output, "false\n:from_eval\n");
}

#[test]
fn when_values_call_methods_on_literals() {
    let output = run_example("control_flow/when_values_call_methods_on_literals.rb");
    assert_eq!(output, ":integer\n:string\n:float\n:other\n");
}

#[test]
fn when_ranges_read_names_and_open_ends() {
    let output = run_example("control_flow/when_ranges_read_names_and_open_ends.rb");
    assert_eq!(output, ":within\n:past\n:far\n:other\n");
}

#[test]
fn class_bodies_as_command_arguments() {
    let output = run_example("control_flow/class_bodies_as_command_arguments.rb");
    assert_eq!(output, "#<Class:Ledger>\n#<Class:Ledger>\n[:tally]\n");
}

#[test]
fn names_read_before_their_assignment_call_methods() {
    let output = run_example("control_flow/names_read_before_their_assignment_call_methods.rb");
    assert_eq!(output, "[\"held\", :local]\nnil\n[:held, :held]\n");
}

#[test]
fn range_ends_may_assign() {
    let output = run_example("control_flow/range_ends_may_assign.rb");
    assert_eq!(output, "[1, 2]\n3\n[0, 1, 2, 3]\n[1, 2]\n");
}

#[test]
fn test_do_block_in_an_if_condition_belongs_to_the_call() {
    let output = run_example("control_flow/do_block_in_if_condition.rb");
    assert_eq!(output, ":small\n:big\n[2, 4]\n:none\n2\n0\n");
}

#[test]
fn a_case_written_with_literal_whens_matches_by_value_and_asks_a_redefined_case_equality() {
    let output = run_example("control_flow/case_when_literal_table.rb");
    assert_eq!(
        output,
        concat!(
            "[\"one\", \"two or three\", \"two or three\", \"ready\", \"four\", \"five to nine\", \"done\", nil, nil]\n",
            "[\"one\", \"two or three\", \"two or three\", nil, nil]\n",
            "[\"newline\", \"space\", \"comment\", \"other 46\", \"newline\", \"other :space\"]\n",
            "\"one\"\n",
            "\"other 1180591620717411303424\"\n",
            "{waiting: 67, busy: 67, idle: 66}\n",
        )
    );
}

#[test]
fn test_return_from_blocks_handed_on_to_a_native_iterator_leaves_the_method() {
    let output = run_example("control_flow/return_from_nested_blocks_inside_synchronize.rb");
    assert_eq!(
        output,
        concat!(":first\n", ":second\n", "nil\n", ":second\n",)
    );
}

#[test]
fn a_hash_pattern_reads_a_hash_subclass_through_its_own_key_and_index_methods() {
    let output = run_example("control_flow/deconstruct_keys_answers_a_hash_subclass.rb");
    assert_eq!(output, "[:b]\n[:a, :c]\n[:a, 3]\n[:a]\n[true, 1]\n");
}

#[test]
fn an_assignment_followed_by_a_pattern_test_assigns_the_value_and_tests_it() {
    let output = run_example("control_flow/assignment_tested_against_a_pattern.rb");
    assert_eq!(output, "5\n[[1, 2], 1]\n[{name: \"x\"}, \"x\"]\nfalse\n");
}

#[test]
fn test_control_flow_when_class_does_not_inspect_the_subject_execution() {
    let output = run_example("control_flow/when_class_does_not_inspect_the_subject.rb");
    assert_eq!(output, ":kept\n:wrapped\n:wrapped\nfalse\n");
}

#[test]
fn a_case_with_thousands_of_arms_assigning_the_same_locals_runs() {
    let output = run_example("control_flow/case_with_many_arms_assigning_the_same_locals.rb");
    assert_eq!(output, "[2999, 5998]\n[nil, nil]\n");
}

#[test]
fn a_when_clause_naming_an_undefined_constant_raises_name_error() {
    let output = run_example("control_flow/case_when_reads_each_constant_in_order.rb");
    assert_eq!(
        output,
        concat!(
            ":integer\n",
            "uninitialized constant Outer::Inner::Encoder::NotDefinedAnywhere\n",
            "uninitialized constant Outer::NotDefinedEither\n",
            ":string\n",
            ":string\n",
        )
    );
}
