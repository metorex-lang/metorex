use super::run_example;

#[test]
fn test_blocks_yield_arguments_before_the_block_check_execution() {
    let output = run_example("blocks/yield_arguments_before_the_block_check.rb");
    assert_eq!(
        output,
        "ArgumentError\n\"no block given (yield)\"\n"
    );
}

#[test]
fn test_blocks_block_writes_a_local_from_a_branch_not_taken_execution() {
    let output = run_example("blocks/block_writes_a_local_from_a_branch_not_taken.rb");
    assert_eq!(
        output,
        "[1, :loaded]\n[3, :queried]\nnil\n[2, 3]\n[4, 4]\n"
    );
}

#[test]
fn test_blocks_yield_then_shift_operator_execution() {
    let output = run_example("blocks/yield_then_shift_operator.rb");
    assert_eq!(output, "\"<form>body</form>\"\n5\n");
}

#[test]
fn a_block_keyword_default_that_raises_passes_the_error_on() {
    let output = run_example("blocks/keyword_default_that_raises.rb");
    assert_eq!(
        output,
        concat!(
            "#<ArgumentError: missing>\n",
            "#<ArgumentError: missing>\n",
            "[1, 2]\n",
            "#<ArgumentError: missing>\n",
            "#<ArgumentError: missing>\n",
            "#<ArgumentError: missing>\n",
        )
    );
}

#[test]
fn eval_refuses_a_yield_in_a_block_written_outside_every_method() {
    let output = run_example("blocks/eval_yield_in_a_block_outside_a_method.rb");
    assert_eq!(
        output,
        "\"Invalid yield\"\n\"Invalid yield\"\n\"Invalid yield\"\n:given\n"
    );
}

#[test]
fn a_block_lists_the_locals_of_its_method_on_every_call() {
    let output = run_example("blocks/block_locals_listed_again_each_call.rb");
    assert_eq!(
        output,
        concat!(
            "[:first, :kind, :later, :names]\n",
            "[:first, :kind, :later, :names]\n",
            "[:first, :kind, :later, :names]\n",
            "[:first, :held]\n",
            "[:first, :held]\n",
            "[:first]\n",
            "[:first]\n"
        )
    );
}

#[test]
fn a_block_body_reads_its_parameters_and_closed_over_locals_through_what_asks_for_its_scope() {
    let output = run_example("blocks/block_scope_made_on_request.rb");
    assert_eq!(
        output,
        concat!(
            "306\n",
            "[[:doubled, :inner, :outer, :seen], 4, 3]\n",
            "[10, 20]\n",
            "[[1, :none, []], [1, 2, [3]]]\n",
            ":outer\n",
            "\"Tally\"\n",
            "false\n",
            "true\n",
            "[6]\n",
            "3\n",
            "[7, Object]\n",
            "[2, 4]\n",
            "7\n",
            "8\n",
            "[false, nil]\n",
            "[false, :called]\n",
            "[[:count, :doubled, :first, :second], 10]\n",
            "[[:count, :doubled, :first, :second], 15]\n"
        )
    );
}

#[test]
fn a_block_literal_runs_again_after_locals_are_first_assigned_below_it() {
    let output = run_example("blocks/block_literal_after_new_locals.rb");
    assert_eq!(output, "[[0, 1, 2], 2, 2]\n");
}

#[test]
fn a_block_reads_and_writes_its_parameters_and_closed_over_locals_alike_on_every_call() {
    let output = run_example("blocks/closed_over_and_parameters.rb");
    assert_eq!(
        output,
        concat!(
            "6\n:outer\n38\n6\n8\n7\n[10, 1, 20, 2]\nnil\n1\n5\n:called\n",
            "[[:a, 1], [:b, 2]]\n[1, 0, 9]\n3\n3\n5\n3\n[1, 2]\n6\n"
        )
    );
}

#[test]
fn a_block_with_a_call_of_300_arguments_reads_its_parameter_and_closed_over_local() {
    let output = run_example("blocks/block_with_a_wide_call.rb");
    assert_eq!(output, "90303\n");
}
