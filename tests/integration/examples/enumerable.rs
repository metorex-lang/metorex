use super::run_example;

/// The expected output of both `enumerable/walking_a_collection` variants,
/// which differ only in whether the calls are written with parentheses.
const WALKING_A_COLLECTION_OUTPUT: &str = "[4, 1, 3, 2]\n[8, 2, 6, 4]\n[1, 3]\n[4, 2]\n[[4, 3], [1, 2]]\n{false => [4, 2], true => [1, 3]}\n[1, 2, 3, 4]\n[4, 3, 2, 1]\n1\n4\n[1, 2]\n[4, 3]\n4\n1\n[1, 4]\ntrue\n[4, 1]\n4\n[[4, 0], [1, 1], [3, 2], [2, 3]]\n[2, 3, 1, 4]\n10\n4\n4\n\"none\"\n4\n[[1, 2], [3, 4]]\n[1, 3]\n[[3, 4]]\n[5, 6, 7]\n[:hello, \"world\"]\n2\n";

#[test]
fn test_enumerable_walking_a_collection_execution() {
    let output = run_example("enumerable/walking_a_collection.rb");
    assert_eq!(output, WALKING_A_COLLECTION_OUTPUT);
}

#[test]
fn test_enumerable_walking_a_collection_no_parens_execution() {
    let output = run_example("enumerable/walking_a_collection_no_parens.rb");
    assert_eq!(output, WALKING_A_COLLECTION_OUTPUT);
}

/// The expected output of both `enumerable/predicates_and_slices` variants,
/// which differ only in whether the calls are written with parentheses.
const PREDICATES_AND_SLICES_OUTPUT: &str = "true\ntrue\ntrue\ntrue\ntrue\nfalse\ntrue\n1\n3\n3\ntrue\ntrue\n[[1, 2], [3, 4], [5]]\n[[1, 2], [2, 3], [3, 4], [4, 5]]\n3\n4\n1\n[1, 2]\n[1, 2]\n[3, 4, 5]\n[3, 4, 5]\n[1, 2]\n\"attempt to take negative size\"\n\"no implicit conversion into Integer\"\n{\"a\" => 2, \"b\" => 1}\n{\"a\" => 3, \"b\" => 1}\n[[1, 10], [2, 20], [3, 30], [4, 40], [5, 50]]\n[1, -1, 2, -2, 3, -3, 4, -4, 5, -5]\n15\n50.0\n:stopped\n[:unnamed, []]\n[:given, [1, 2]]\n";

#[test]
fn test_enumerable_predicates_and_slices_execution() {
    let output = run_example("enumerable/predicates_and_slices.rb");
    assert_eq!(output, PREDICATES_AND_SLICES_OUTPUT);
}

#[test]
fn test_enumerable_predicates_and_slices_no_parens_execution() {
    let output = run_example("enumerable/predicates_and_slices_no_parens.rb");
    assert_eq!(output, PREDICATES_AND_SLICES_OUTPUT);
}

/// The expected output of both `enumerable/folding_and_matching` variants,
/// which differ only in whether the calls are written with parentheses.
const FOLDING_AND_MATCHING_OUTPUT: &str = "10\n20\n10\n10\n0\n24\n10\n0\n0\ntrue\n\"wrong number of arguments (given 0, expected 1)\"\n[1, 2, 3, 11, 12, 13]\n[\"banana\"]\n[\"apple\", \"cherry\"]\n[\"CHERRY\"]\n[1, 4]\n[1, 3]\n[2, 4]\n";

#[test]
fn test_enumerable_folding_and_matching_execution() {
    let output = run_example("enumerable/folding_and_matching.rb");
    assert_eq!(output, FOLDING_AND_MATCHING_OUTPUT);
}

#[test]
fn test_enumerable_folding_and_matching_no_parens_execution() {
    let output = run_example("enumerable/folding_and_matching_no_parens.rb");
    assert_eq!(output, FOLDING_AND_MATCHING_OUTPUT);
}

/// The expected output of both `enumerable/lazy_walks` variants, which differ
/// only in whether the calls are written with parentheses.
const LAZY_WALKS_OUTPUT: &str = "[2, 4, 6, 8]\n[2, 4, 6]\n[1, 3, 5]\n[3, 9, 15]\n[1, 2, 3, 4]\n[1, 2, 3, 4]\n[4, 5, 6]\n[4, 5, 6]\n[[1, 10], [2, 11], [3, 12]]\n[[1, :a], [2, :b], [3, :c]]\n[1, 2]\n[1, 2, 3]\n[2, 3]\n[1, 4]\n[1, 2, 3]\n[[1, 2], [4, 5]]\n[[1, 2], [4, 5]]\n[[1, 2], [3, 4]]\n[[1, 2], [3, 4]]\n10\n10\n4\n6\nnil\nEnumerator\ntrue\n[1, 2, 3, 4, 5]\n5\n\"#<Enumerator::Chain: [[1, 2], [3], 4..5]>\"\n[1, 2]\n";

#[test]
fn test_enumerable_lazy_walks_execution() {
    let output = run_example("enumerable/lazy_walks.rb");
    assert_eq!(output, LAZY_WALKS_OUTPUT);
}

#[test]
fn test_enumerable_lazy_walks_no_parens_execution() {
    let output = run_example("enumerable/lazy_walks_no_parens.rb");
    assert_eq!(output, LAZY_WALKS_OUTPUT);
}

#[test]
fn test_enumerable_lazy_inspect_and_each_with_index_execution() {
    let output = run_example("enumerable/lazy_inspect_and_each_with_index.rb");
    assert_eq!(
        output,
        "#<Enumerator::Lazy: 1..3>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:map>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:collect>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:select>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:filter>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:find_all>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:collect_concat>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:take(2)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:take(0)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:drop(1)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:with_index(0)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:with_index(1)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:each_with_index(0)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:zip([4])>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:zip>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:each_slice(2)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:each_cons(2)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:with_object(1)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:compact>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:uniq>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:grep(Integer)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:grep_v(1)>\n#<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:each>\n#<Enumerator::Lazy: #<Enumerator::Lazy: #<Enumerator::Lazy: #<Enumerator::Lazy: 1..3>:map>:take_while>:flat_map>\n3\n[[1, 0], [2, 1], [3, 2]]\n[0, 2, 6]\n[[1, 0], [2, 1]]\n[1, 3, 5]\n[[[1, 0], 0], [[2, 1], 1], [[3, 2], 2]]\n[3, 8]\n[[1, 0], [2, 1], [3, 2]]\nEnumerator::Lazy\ntrue\n1..3\nnil\n1..3\nnil\nnil\n#<Enumerator::Lazy: [1]>\nnil\n"
    );
}

/// The expected output of both `enumerable/stepping_and_products` variants.
const STEPPING_AND_PRODUCTS_OUTPUT: &str = "Enumerator::ArithmeticSequence\n[1, 4, 7, 10]\n[1, 10, 3, false]\n\"(1.step(10, 3))\"\n4\n[1, 5, 9]\n[1, 4, 7, 10]\n9\n9\n\"((1..10).step(3))\"\ntrue\nInfinity\n[1, 3, 5, 7, 9]\n\"((1..10).%(2))\"\ntrue\n[[1, :a], [1, :b], [2, :a], [2, :b]]\n4\n\"#<Enumerator::Product: [[1, 2], [:a, :b]]>\"\n4\n[[:a, 1], [:b, 1], [:a, 2], [:b, 2]]\n\"done\"\n[[1, 2], [3]]\nProc\n[1, [2, 3], [4]]\nNoMethodError\n\"undefined method 'each_entry' for an instance of Object\"\n";

#[test]
fn test_enumerable_stepping_and_products_execution() {
    let output = run_example("enumerable/stepping_and_products.rb");
    assert_eq!(output, STEPPING_AND_PRODUCTS_OUTPUT);
}

#[test]
fn test_enumerable_stepping_and_products_no_parens_execution() {
    let output = run_example("enumerable/stepping_and_products_no_parens.rb");
    assert_eq!(output, STEPPING_AND_PRODUCTS_OUTPUT);
}

/// The expected output of both `enumerable/products_and_ends` variants, which show
/// every combination of several walks, and the two ends of a range and differ only in whether the calls are
/// written with parentheses.
const PRODUCTS_AND_ENDS_OUTPUT: &str = "Enumerator::Product\n[[1, \"a\"], [1, \"b\"], [2, \"a\"], [2, \"b\"]]\n4\n[[1, \"x\"], [2, \"x\"], [3, \"x\"]]\n[3, 9]\n[nil, nil]\n[4, 1]\n[[1, 10], [2, 11]]\n[10, 11, 12]\n{a: 1, b: 2}\n\"wrong element type Symbol at 0 (expected array)\"\n[[7], [6, 5], [4]]\n[[\"a\", 1], [\"b\", 2], [\"c\", 3]]\n";

#[test]
fn test_enumerable_products_and_ends_execution() {
    let output = run_example("enumerable/products_and_ends.rb");
    assert_eq!(output, PRODUCTS_AND_ENDS_OUTPUT);
}

#[test]
fn test_enumerable_products_and_ends_no_parens_execution() {
    let output = run_example("enumerable/products_and_ends_no_parens.rb");
    assert_eq!(output, PRODUCTS_AND_ENDS_OUTPUT);
}

/// The expected output of both `enumerable/walking_over_again` variants, which differ only in whether the
/// calls are written with parentheses.
const WALKING_OVER_AGAIN_OUTPUT: &str = concat!(
    "[1, 2, 3, 1, 2, 3]\n",
    "[10, 20]\n",
    "8\n",
    "Infinity\n",
    "nil\n",
);

#[test]
fn test_enumerable_walking_over_again_execution() {
    let output = run_example("enumerable/walking_over_again.rb");
    assert_eq!(output, WALKING_OVER_AGAIN_OUTPUT);
}

#[test]
fn test_enumerable_walking_over_again_no_parens_execution() {
    let output = run_example("enumerable/walking_over_again_no_parens.rb");
    assert_eq!(output, WALKING_OVER_AGAIN_OUTPUT);
}

/// The expected output of both `enumerable/lazy_enum_for` variants, which
/// differ only in whether the calls are written with parentheses.
const LAZY_ENUM_FOR_OUTPUT: &str = "true\ntrue\nfalse\nnil\n30\n[[0, 10], [1, 11], [2, 12]]\n[0, 6, 20, 42]\neach_with_index true\nwith_index true\ncycle true\neach_with_object true\nwith_object true\neach_slice true\neach_entry true\neach_cons true\n[[0, 0], [1, 1], [2, 2], [3, 3], [4, 4]]\n[[0, 0], [1, 1], [2, 2], [3, 3], [4, 4]]\n";

#[test]
fn test_enumerable_lazy_enum_for_execution() {
    let output = run_example("enumerable/lazy_enum_for.rb");
    assert_eq!(output, LAZY_ENUM_FOR_OUTPUT);
}

#[test]
fn test_enumerable_lazy_enum_for_no_parens_execution() {
    let output = run_example("enumerable/lazy_enum_for_no_parens.rb");
    assert_eq!(output, LAZY_ENUM_FOR_OUTPUT);
}

/// The expected output of both `enumerable/lazy_enum_for_dispatch` variants,
/// which differ only in whether the calls are written with parentheses.
const LAZY_ENUM_FOR_DISPATCH_OUTPUT: &str = "Enumerator::Lazy\n[[2, 7], [4, 7], [6, 7]]\n[9, 11]\nEnumerator::Lazy\n[[1, 0], [2, 1]]\n[[1, 0], [3, 2]]\n99\n[[1, 2, 3], [4, 5, 6]]\n[1, 2, 3]\n[4, 5, 6]\n[7]\n[1, 0]\n[2, 1]\n[3, 2]\n";

#[test]
fn test_enumerable_lazy_enum_for_dispatch_execution() {
    let output = run_example("enumerable/lazy_enum_for_dispatch.rb");
    assert_eq!(output, LAZY_ENUM_FOR_DISPATCH_OUTPUT);
}

#[test]
fn test_enumerable_lazy_enum_for_dispatch_no_parens_execution() {
    let output = run_example("enumerable/lazy_enum_for_dispatch_no_parens.rb");
    assert_eq!(output, LAZY_ENUM_FOR_DISPATCH_OUTPUT);
}

/// The expected output of both `enumerable/pairs_through_enumerators` variants.
const PAIRS_THROUGH_ENUMERATORS: &str = concat!(
    "[[1, 0], [2, 1]]\n",
    "[1, 2]\n",
    "[0, 2]\n",
    "[[1, 0], [2, 1]]\n",
    "[[2, 1]]\n",
    "[1, 0]\n",
    "[2, 1]\n",
    "[[1, []], [2, []]]\n",
    "[[1, 0], [2, 1]]\n",
    "[[1, 0]]\n",
    "\"invalid radix 0\"\n",
);

#[test]
fn test_enumerable_pairs_through_enumerators_execution() {
    let output = run_example("enumerable/pairs_through_enumerators.rb");
    assert_eq!(output, PAIRS_THROUGH_ENUMERATORS);
}

#[test]
fn test_enumerable_pairs_through_enumerators_no_parens_execution() {
    let output = run_example("enumerable/pairs_through_enumerators_no_parens.rb");
    assert_eq!(output, PAIRS_THROUGH_ENUMERATORS);
}

/// The expected output of both `enumerable/lazy_value_packing` variants.
const LAZY_VALUE_PACKING_OUTPUT: &str = "[:select, [[[1, 2]]]]\n[:reject, [[[1, 2]]]]\n[:take_while, [[[1, 2]]]]\n[:uniq, [[[1, 2]]]]\n[[nil]]\n[[[[1, 2], 0]]]\n[[0, 2], [1, 3]]\n[[0, 2], [1, 3]]\nInfinity\n25\n[0, 1]\n\"unknown keywords: :width, :depth\"\n";

#[test]
fn test_enumerable_lazy_value_packing_execution() {
    let output = run_example("enumerable/lazy_value_packing.rb");
    assert_eq!(output, LAZY_VALUE_PACKING_OUTPUT);
}

#[test]
fn test_enumerable_lazy_value_packing_no_parens_execution() {
    let output = run_example("enumerable/lazy_value_packing_no_parens.rb");
    assert_eq!(output, LAZY_VALUE_PACKING_OUTPUT);
}

/// The expected output of both `enumerable/empty_cycles` variants.
const EMPTY_CYCLES_OUTPUT: &str = "0\n0\nInfinity\n[nil, [1, 2]]\n[1, 2]\n";

#[test]
fn test_enumerable_empty_cycles_execution() {
    let output = run_example("enumerable/empty_cycles.rb");
    assert_eq!(output, EMPTY_CYCLES_OUTPUT);
}

#[test]
fn test_enumerable_empty_cycles_no_parens_execution() {
    let output = run_example("enumerable/empty_cycles_no_parens.rb");
    assert_eq!(output, EMPTY_CYCLES_OUTPUT);
}

#[test]
fn collect_without_a_block_hands_back_an_enumerator_with_index_maps() {
    let output = run_example("enumerable/collect_with_index_through_an_enumerator.rb");
    assert_eq!(
        output,
        "[[\"mailto:a@b.c\", 1], [\"first\", 2]]\n[\"1:mailto:a@b.c\", \"2:first\"]\n[0, 4]\n"
    );
}

#[test]
fn times_without_a_block_answers_an_enumerator() {
    let output = run_example("enumerable/times_without_a_block.rb");
    assert_eq!(
        output,
        "#<Enumerator: 3:times>\nEnumerator\n3\n[0, 1, 2]\n[1, 2, 3]\n0\n[]\n[3, 4]\n[[0, 1], [2]]\n"
    );
}

#[test]
fn with_index_on_an_arrays_own_walk_matches_the_method_a_call_would_reach() {
    let output = run_example("enumerable/array_walks_with_index_answered_natively.rb");
    assert_eq!(
        output,
        concat!(
            "[\"b\", 1]\n",
            "[1, 2, 3]\n",
            "[4611686018427387903, 4611686018427387903, 4611686018427387903]\n",
            "[[:x, 1], [:y, 2]]\n",
            "true\n",
            "[:own_map, [\"c\", 0]]\n",
            "[\"e\", \"f\"]\n",
            ":map\n",
            "[18446744073709551616]\n",
            "[[[:a, 1], 0]]\n",
            "[\"a\", \"bb\"]\n",
        )
    );
}

#[test]
fn with_index_on_an_array_walk_counts_each_element() {
    let output = run_example("enumerable/array_walks_with_index.rb");
    assert_eq!(
        output,
        concat!(
            "[[[1, 2], 0], [[3, 4], 1]]\n",
            "[3, 8]\n",
            "[\"1a\", \"2b\", \"3c\"]\n",
            "[[\"a\", 2], [\"b\", 3], [\"c\", 4]]\n",
            "[\"a\", \"b\", \"c\"]\n",
            "[1, 3, 5]\n",
            "[]\n",
            "[1, 3, 5]\n",
            "[1, 0, 2, 1]\n",
            "[60, 70]\n",
            "[\"a\", \"b\"]\n",
            "[\"a\", \"b\"]\n",
            "#<Enumerator: #<Enumerator: [\"x\", \"y\"]:map>:with_index>\n",
            "[\"x\", \"yy\"]\n",
            "#<Enumerator: #<Enumerator: [\"x\", \"y\"]:map>:with_index(3)>\n",
            "[[\"x\", 1], [\"y\", 2]]\n",
        )
    );
}

#[test]
fn with_index_over_an_array_walk_yields_without_calling_a_programs_proc_call() {
    let output = run_example("enumerable/with_index_yields_without_proc_call.rb");
    assert_eq!(
        output,
        "[\"a\", \"bb\"]\n[\"a\", \"b\"]\n[\"aa\", \"bbb\"]\n"
    );
}

#[test]
fn test_enumerable_float_sum_compensation_execution() {
    let output = run_example("enumerable/float_sum_compensation.rb");
    assert_eq!(
        output,
        "50.0\n1.0\n6.5\n3.0\nInfinity\ntrue\n3.0\n1.0\n1.3\n1.3\n1.6\n1.8446744073709552e+19\n1.8446744073709552e+19\ntrue\nInfinity\ntrue\n65\n3\n8.0\n0.6000000000000001\n[1, 2, 3]\n\"ab\"\n13\n9223372036854775809\n\"wrong number of arguments (given 2, expected 0..1)\"\n\"String can't be coerced into Integer\"\n\"String can't be coerced into Float\"\n(0.9999999999999999+1i)\ntrue\n1.1805916207174113e+21\n1.1805916207174113e+21\n18446744073709551619\n1.3\n"
    );
}

#[test]
fn test_enumerable_sum_with_float_plus_replaced_execution() {
    let output = run_example("enumerable/sum_with_float_plus_replaced.rb");
    assert_eq!(output, "7.5\n3.5\n");
}

#[test]
fn test_enumerable_sum_with_integer_plus_replaced_execution() {
    let output = run_example("enumerable/sum_with_integer_plus_replaced.rb");
    assert_eq!(output, "6\n");
}

#[test]
fn test_enumerable_sum_block_in_a_loop_execution() {
    let output = run_example("enumerable/sum_block_in_a_loop.rb");
    assert_eq!(output, "[4016000.0, 8000]\n");
}
