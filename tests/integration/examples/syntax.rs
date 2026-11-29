// Examples covering the forms the parser reads

use super::run_example;

/// The expected output of both `syntax/reading_forms` variants, which differ
/// only in whether the calls are written with parentheses.
const READING_FORMS_OUTPUT: &str = "\"matched\"\n\"kept\"\n\"nil\"\n[0, nil, 2]\n{nil => nil}\n3\n[\"a\", \"3\", \"c\"]\n[:a, :b3]\n[\"x\", \"y\"]\n[:x, :y]\n\"a\\#{1}b\"\n\"a(b\"\n[4, 6]\nnil\n5\nnil\n[2, 3]\n";

#[test]
fn test_syntax_reading_forms_execution() {
    let output = run_example("syntax/reading_forms.rb");
    assert_eq!(output, READING_FORMS_OUTPUT);
}

#[test]
fn test_syntax_reading_forms_no_parens_execution() {
    let output = run_example("syntax/reading_forms_no_parens.rb");
    assert_eq!(output, READING_FORMS_OUTPUT);
}

/// The expected output of both `syntax/splat_assignment` variants.
const SPLAT_ASSIGNMENT_OUTPUT: &str = "1\n[2, 3]\n1\n[]\n[1, 2]\n3\n1\n[2, 3, 4]\n5\n1\n[]\n2\n[1, 2]\n9\n[]\n1\n[2, 3]\n\"first\"\n[\"second\", \"third\"]\n";

#[test]
fn test_syntax_splat_assignment_execution() {
    let output = run_example("syntax/splat_assignment.rb");
    assert_eq!(output, SPLAT_ASSIGNMENT_OUTPUT);
}

#[test]
fn test_syntax_splat_assignment_no_parens_execution() {
    let output = run_example("syntax/splat_assignment_no_parens.rb");
    assert_eq!(output, SPLAT_ASSIGNMENT_OUTPUT);
}

/// The expected output of both `syntax/escape_runs/bytes` variants.
const ESCAPE_RUNS_OUTPUT: &str =
    "\"ロ\"\n\"ロ\"\n[227, 131, 173]\n[0]\n\"aAb\"\n5\n\"tab\\there\"\n\"ロ\"\n[27, 91, 49, 109]\n";

#[test]
fn test_syntax_escape_runs_bytes_execution() {
    let output = run_example("syntax/escape_runs/bytes.rb");
    assert_eq!(output, ESCAPE_RUNS_OUTPUT);
}

#[test]
fn test_syntax_escape_runs_bytes_parens_execution() {
    let output = run_example("syntax/escape_runs/bytes_parens.rb");
    assert_eq!(output, ESCAPE_RUNS_OUTPUT);
}

/// The expected output of both `syntax/binary_source/bytes` variants.
const BINARY_SOURCE_OUTPUT: &str = "3\n3\n3\n";

#[test]
fn test_syntax_binary_source_bytes_execution() {
    let output = run_example("syntax/binary_source/bytes.rb");
    assert_eq!(output, BINARY_SOURCE_OUTPUT);
}

#[test]
fn test_syntax_binary_source_bytes_parens_execution() {
    let output = run_example("syntax/binary_source/bytes_parens.rb");
    assert_eq!(output, BINARY_SOURCE_OUTPUT);
}

/// The expected output of both `syntax/grouped_assignment` variants, which
/// differ only in whether the calls are written with parentheses.
const GROUPED_ASSIGNMENT_OUTPUT: &str = "[1, 2]\n[1, 2]\n1\n[1, nil, nil]\n\"assignment\"\n\"assignment\"\n\"assignment\"\n\"assignment\"\n\"method\"\n[]\n";

#[test]
fn test_syntax_grouped_assignment_execution() {
    let output = run_example("syntax/grouped_assignment.rb");
    assert_eq!(output, GROUPED_ASSIGNMENT_OUTPUT);
}

#[test]
fn test_syntax_grouped_assignment_no_parens_execution() {
    let output = run_example("syntax/grouped_assignment_no_parens.rb");
    assert_eq!(output, GROUPED_ASSIGNMENT_OUTPUT);
}

/// The expected output of both `syntax/retry_and_rescue` variants.
const RETRY_AND_RESCUE_OUTPUT: &str = "[4, :done]\n[2, 4]\nrefused outside a rescue\n";

#[test]
fn test_syntax_retry_and_rescue_execution() {
    let output = run_example("syntax/retry_and_rescue.rb");
    assert_eq!(output, RETRY_AND_RESCUE_OUTPUT);
}

#[test]
fn test_syntax_retry_and_rescue_parens_execution() {
    let output = run_example("syntax/retry_and_rescue_parens.rb");
    assert_eq!(output, RETRY_AND_RESCUE_OUTPUT);
}

/// The expected output of both `syntax/grouped_targets` variants, which differ only in whether
/// the calls are written with parentheses.
const GROUPED_TARGETS_OUTPUT: &str = "[1, 2, 3]\n[1, nil, nil, nil, nil, nil, nil, nil]\n[4, [5, 6]]\n[nil]\n[7, 8, 9]\n[3, 4, 1, 2]\n[:a, :b]\n[:one, :two]\nnil\n2\n";

#[test]
fn test_syntax_grouped_targets_execution() {
    let output = run_example("syntax/grouped_targets.rb");
    assert_eq!(output, GROUPED_TARGETS_OUTPUT);
}

#[test]
fn test_syntax_grouped_targets_parens_execution() {
    let output = run_example("syntax/grouped_targets_parens.rb");
    assert_eq!(output, GROUPED_TARGETS_OUTPUT);
}

/// The expected output of both `syntax/numbered_and_shorthand` variants, which show
/// a block that names its arguments `_1`, and a call that passes a keyword by name alone and differ only in whether the calls are
/// written with parentheses.
const NUMBERED_AND_SHORTHAND_OUTPUT: &str =
    "[2, 4, 6]\n[[1, 10], [2, 20]]\n[4, 6, 10]\n[1, 6, 7]\n{first: 4, second: 6}\n";

#[test]
fn test_syntax_numbered_and_shorthand_execution() {
    let output = run_example("syntax/numbered_and_shorthand.rb");
    assert_eq!(output, NUMBERED_AND_SHORTHAND_OUTPUT);
}

#[test]
fn test_syntax_numbered_and_shorthand_no_parens_execution() {
    let output = run_example("syntax/numbered_and_shorthand_no_parens.rb");
    assert_eq!(output, NUMBERED_AND_SHORTHAND_OUTPUT);
}

/// The expected output of both `syntax/do_block_binding` variants, which
/// differ only in whether the calls are written with parentheses.
const DO_BLOCK_BINDING_OUTPUT: &str =
    concat!("\"outer got the block\"\n", "\"outer got the block\"\n",);

#[test]
fn test_syntax_do_block_binding_execution() {
    let output = run_example("syntax/do_block_binding.rb");
    assert_eq!(output, DO_BLOCK_BINDING_OUTPUT);
}

#[test]
fn test_syntax_do_block_binding_no_parens_execution() {
    let output = run_example("syntax/do_block_binding_no_parens.rb");
    assert_eq!(output, DO_BLOCK_BINDING_OUTPUT);
}

/// The expected output of both `syntax/operator_binding` variants, which
/// differ only in whether the calls are written with parentheses.
const OPERATOR_BINDING_OUTPUT: &str = concat!(
    "1..10\n1...10\n",
    "a range takes no range\n",
    "a relation takes no relation\n",
    "a comparison takes no comparison\n",
    "10\n[4]\n"
);

#[test]
fn test_syntax_operator_binding_execution() {
    let output = run_example("syntax/operator_binding.rb");
    assert_eq!(output, OPERATOR_BINDING_OUTPUT);
}

#[test]
fn test_syntax_operator_binding_parens_execution() {
    let output = run_example("syntax/operator_binding_parens.rb");
    assert_eq!(output, OPERATOR_BINDING_OUTPUT);
}

/// The expected output of both `syntax/keyword_symbols_in_when` variants.
const KEYWORD_SYMBOLS_IN_WHEN_OUTPUT: &str =
    concat!("method\n", "keyword\n", "other\n", "pattern\n");

#[test]
fn test_syntax_keyword_symbols_in_when_execution() {
    let output = run_example("syntax/keyword_symbols_in_when.rb");
    assert_eq!(output, KEYWORD_SYMBOLS_IN_WHEN_OUTPUT);
}

#[test]
fn test_syntax_keyword_symbols_in_when_no_parens_execution() {
    let output = run_example("syntax/keyword_symbols_in_when_no_parens.rb");
    assert_eq!(output, KEYWORD_SYMBOLS_IN_WHEN_OUTPUT);
}

/// The expected output of both `syntax/assignment_order` variants.
const ASSIGNMENT_ORDER_OUTPUT: &str = "[:receiver, :value]\n[:receiver, :key, :value]\n[:namespace, :value]\n80\n[:a, :b, :c, :d]\n[:a, :b]\n5\n[:receiver]\n3\n[:receiver, :key]\n15\n[:namespace]\n2\n7\n9\n[1, 2]\n4\nnil\nnil\nsingle x 1\n\":not_a_module is not a class/module\"\n1\nNoMethodError\ntrue\ntrue\n2\nnil\nSyntaxError\n";

#[test]
fn test_syntax_assignment_order_execution() {
    let output = run_example("syntax/assignment_order.rb");
    assert_eq!(output, ASSIGNMENT_ORDER_OUTPUT);
}

#[test]
fn test_syntax_assignment_order_no_parens_execution() {
    let output = run_example("syntax/assignment_order_no_parens.rb");
    assert_eq!(output, ASSIGNMENT_ORDER_OUTPUT);
}

/// The expected output of both `syntax/block_parameters` variants.
const BLOCK_PARAMETERS_OUTPUT: &str = "[1, [], 2, nil]\n[5, 1, 2, nil]\n[1, 2, 6, 3, 4]\n[1, 2, 3, 4, 5]\n[1, 2, 6, [], 3, 4]\n[:left, :right, nil]\n[:left, nil, :right]\n[true, nil]\nasked to_ary true\n3\n12\n\"can't convert Wrong to Array (Wrong#to_ary gives Integer)\"\n1\nnil\n:outer\n[1, nil]\nrefused: [1].each { |x, x| }\nrefused: -> (x, x) {}\nrefused: [1].each { |a; a| }\nrefused: [1].each { |a; b; c| }\nrefused: def lone; hand(1, &); end\n\"10 and 20\"\n";

#[test]
fn test_syntax_block_parameters_execution() {
    let output = run_example("syntax/block_parameters.rb");
    assert_eq!(output, BLOCK_PARAMETERS_OUTPUT);
}

#[test]
fn test_syntax_block_parameters_no_parens_execution() {
    let output = run_example("syntax/block_parameters_no_parens.rb");
    assert_eq!(output, BLOCK_PARAMETERS_OUTPUT);
}

/// The expected output of both `syntax/constant_names` variants.
const CONSTANT_NAMES_OUTPUT: &str = "1\n1\n2\nModule\n3\n";

#[test]
fn test_syntax_constant_names_execution() {
    let output = run_example("syntax/constant_names.rb");
    assert_eq!(output, CONSTANT_NAMES_OUTPUT);
}

#[test]
fn test_syntax_constant_names_no_parens_execution() {
    let output = run_example("syntax/constant_names_no_parens.rb");
    assert_eq!(output, CONSTANT_NAMES_OUTPUT);
}

/// The expected output of both `syntax/special_globals` variants.
const SPECIAL_GLOBALS_OUTPUT: &str = "[TypeError, \"wrong argument type Object (expected MatchData)\"]\n[TypeError, \"$stdout must have write method, NilClass given\"]\n[NameError, \"$! is a read-only variable\"]\n[NameError, \"$FILENAME is a read-only variable\"]\n[TypeError, \"value of $/ must be String\"]\n[TypeError, \"value of $-0 must be String\"]\n[TypeError, \"no implicit conversion of nil into String\"]\n[TypeError, \"no implicit conversion from nil to integer\"]\n[ArgumentError, \"$! not set\"]\n[String, true, true]\ntrue\n12\n7\ntrue\n[true, true, true, true]\n[\"here:1\"]\n\"Can't assign to nil\"\n\"Can't assign to true\"\n\"Can't assign to false\"\n\"Can't change the value of self\"\n\"Can't set variable $&\"\n\"Can't set variable $1\"\n[NameError, \"$matched_text is a read-only variable\"]\n[#<Encoding:ISO-8859-1>, #<Encoding:ISO-8859-1>, #<Encoding:ISO-8859-1>, #<Encoding:ISO-8859-1>]\n[\"inner\", \"inner\"]\n\"main line\"\n[:rb, \"pp.rb\"]\nnil\n[true, false]\n[\"variable $= is no longer effective\\n\", \"variable $= is no longer effective; ignored\\n\", \"non-nil '$,' is deprecated\\n\"]\n";

#[test]
fn test_syntax_special_globals_execution() {
    let output = run_example("syntax/special_globals.rb");
    assert_eq!(output, SPECIAL_GLOBALS_OUTPUT);
}

#[test]
fn test_syntax_special_globals_no_parens_execution() {
    let output = run_example("syntax/special_globals_no_parens.rb");
    assert_eq!(output, SPECIAL_GLOBALS_OUTPUT);
}

/// The expected output of both `syntax/multiple_assignment_conversions` variants.
const MULTIPLE_ASSIGNMENT_CONVERSIONS_OUTPUT: &str = "[1, 2, nil]\n[1, [2]]\n[3, 4]\n[true, nil]\n[true, nil]\n\"can't convert Object to Array (Object#to_ary gives Integer)\"\n[5, 6]\n[1, 7]\n[[7, 8], false]\nfalse\n\"can't convert Object to Array (Object#to_a gives Integer)\"\n[1, 1, 2, 4]\n[\"local-variable\", nil]\n[]\n[\"global variable '$never_assigned_global' not initialized\\n\"]\n\"-\"\n";

#[test]
fn test_syntax_multiple_assignment_conversions_execution() {
    let output = run_example("syntax/multiple_assignment_conversions.rb");
    assert_eq!(output, MULTIPLE_ASSIGNMENT_CONVERSIONS_OUTPUT);
}

#[test]
fn test_syntax_multiple_assignment_conversions_no_parens_execution() {
    let output = run_example("syntax/multiple_assignment_conversions_no_parens.rb");
    assert_eq!(output, MULTIPLE_ASSIGNMENT_CONVERSIONS_OUTPUT);
}

/// The expected output of both `syntax/interpolated_statements` variants.
const INTERPOLATED_STATEMENTS_OUTPUT: &str =
    "\"keyword\"\n\"20\"\n\"total: 5\"\n\"inner 2\"\n\"rescued\"\n:symbol1\n";

#[test]
fn test_syntax_interpolated_statements_execution() {
    let output = run_example("syntax/interpolated_statements.rb");
    assert_eq!(output, INTERPOLATED_STATEMENTS_OUTPUT);
}

#[test]
fn test_syntax_interpolated_statements_no_parens_execution() {
    let output = run_example("syntax/interpolated_statements_no_parens.rb");
    assert_eq!(output, INTERPOLATED_STATEMENTS_OUTPUT);
}

/// The expected output of both `syntax/statement_conditionals` variants.
const STATEMENT_CONDITIONALS_OUTPUT: &str =
    "[\"zero\", \"small\", \"large\"]\nLibrary::NameError\n";

#[test]
fn test_syntax_statement_conditionals_execution() {
    let output = run_example("syntax/statement_conditionals.rb");
    assert_eq!(output, STATEMENT_CONDITIONALS_OUTPUT);
}

#[test]
fn test_syntax_statement_conditionals_no_parens_execution() {
    let output = run_example("syntax/statement_conditionals_no_parens.rb");
    assert_eq!(output, STATEMENT_CONDITIONALS_OUTPUT);
}

/// The expected output of both `syntax/keyword_labels` variants.
const KEYWORD_LABELS_OUTPUT: &str = concat!(
    "{if: :ready, next: 2, class: \"primary\", end: 10, self: true, not: false}\n",
    "12\n",
    "[true, 5, \"UTC\"]\n",
    "[true, 9, \"CET\"]\n",
    "[:not, :and, :or, :in, :__FILE__, :__LINE__, :__dir__, :__ENCODING__, :defined?]\n",
    "0\n",
    "20\n",
    "12\n",
);

#[test]
fn test_syntax_keyword_labels_execution() {
    let output = run_example("syntax/keyword_labels.rb");
    assert_eq!(output, KEYWORD_LABELS_OUTPUT);
}

#[test]
fn test_syntax_keyword_labels_no_parens_execution() {
    let output = run_example("syntax/keyword_labels_no_parens.rb");
    assert_eq!(output, KEYWORD_LABELS_OUTPUT);
}

/// The expected output of both `syntax/locals_by_scope` variants.
const LOCALS_BY_SCOPE_OUTPUT: &str = concat!(
    "20\n",
    "[:called, [[1]]]\n",
    "[:class_bar, [[2]]]\n",
    "[:method_baz, [[3]]]\n",
    "\"e\"\n",
    "0\n",
    "[:grault, [[4]]]\n",
    "7\n",
);

#[test]
fn test_syntax_locals_by_scope_execution() {
    let output = run_example("syntax/locals_by_scope.rb");
    assert_eq!(output, LOCALS_BY_SCOPE_OUTPUT);
}

#[test]
fn test_syntax_locals_by_scope_no_parens_execution() {
    let output = run_example("syntax/locals_by_scope_no_parens.rb");
    assert_eq!(output, LOCALS_BY_SCOPE_OUTPUT);
}

/// The expected output of both `syntax/lambda_parameter` variants.
const LAMBDA_PARAMETER_OUTPUT: &str = "[:lambda, 1]\n[:proc, 2]\n";

#[test]
fn test_syntax_lambda_parameter_execution() {
    let output = run_example("syntax/lambda_parameter.rb");
    assert_eq!(output, LAMBDA_PARAMETER_OUTPUT);
}

#[test]
fn test_syntax_lambda_parameter_no_parens_execution() {
    let output = run_example("syntax/lambda_parameter_no_parens.rb");
    assert_eq!(output, LAMBDA_PARAMETER_OUTPUT);
}

/// The expected output of both `syntax/safe_navigation_operators` variants.
const SAFE_NAVIGATION_OPERATORS_OUTPUT: &str = concat!(
    "3\n",
    "4\n",
    "{tea: 3, coffee: 4}\n",
    "10\n",
    "nil\n",
    "nil\n",
    "nil\n",
    ":none\n",
);

#[test]
fn test_syntax_safe_navigation_operators_execution() {
    let output = run_example("syntax/safe_navigation_operators.rb");
    assert_eq!(output, SAFE_NAVIGATION_OPERATORS_OUTPUT);
}

#[test]
fn test_syntax_safe_navigation_operators_no_parens_execution() {
    let output = run_example("syntax/safe_navigation_operators_no_parens.rb");
    assert_eq!(output, SAFE_NAVIGATION_OPERATORS_OUTPUT);
}

const ADJACENT_STRING_LITERALS: &str = concat!(
    "\"ab\"\n",
    "\"a3\"\n",
    "\"3b\"\n",
    "3\n",
    "\"a3c\"\n",
    "3\n",
    "\"x6y3\"\n",
    "\"first part, second part 3\"\n",
);

#[test]
fn test_syntax_adjacent_string_literals_execution() {
    let output = run_example("syntax/adjacent_string_literals.rb");
    assert_eq!(output, ADJACENT_STRING_LITERALS);
}

#[test]
fn test_syntax_adjacent_string_literals_no_parens_execution() {
    let output = run_example("syntax/adjacent_string_literals_no_parens.rb");
    assert_eq!(output, ADJACENT_STRING_LITERALS);
}

const EMBEDDED_DOCUMENTS_OUTPUT: &str = concat!("\"after the first document\"\n", "7\n",);

#[test]
fn test_basics_embedded_documents_execution() {
    let output = run_example("basics/embedded_documents.rb");
    assert_eq!(output, EMBEDDED_DOCUMENTS_OUTPUT);
}

#[test]
fn test_basics_embedded_documents_parens_execution() {
    let output = run_example("basics/embedded_documents_parens.rb");
    assert_eq!(output, EMBEDDED_DOCUMENTS_OUTPUT);
}

const KEYWORD_LOGIC_AND_MODIFIERS_OUTPUT: &str = concat!(
    "7\n",
    "5\n",
    "[5, 4]\n",
    "[9, nil]\n",
    "[\"constant\", nil, \"constant\", nil]\n",
    ":audited\n",
    "\"maintenance window moves to 02:00\\n\"\n",
    "\"first line\\n\"\n",
    "2\n",
);

#[test]
fn test_basics_keyword_logic_and_modifiers_execution() {
    let output = run_example("basics/keyword_logic_and_modifiers.rb");
    assert_eq!(output, KEYWORD_LOGIC_AND_MODIFIERS_OUTPUT);
}

#[test]
fn test_basics_keyword_logic_and_modifiers_parens_execution() {
    let output = run_example("basics/keyword_logic_and_modifiers_parens.rb");
    assert_eq!(output, KEYWORD_LOGIC_AND_MODIFIERS_OUTPUT);
}

/// The expected output of both `syntax/local_binding_forms` variants.
const LOCAL_BINDING_FORMS_OUTPUT: &str = concat!(
    "[:method, [[1]]]\n",
    "\"a\"\n",
    "\"b\"\n",
    "\"d\"\n",
    "\"b\"\n",
    "8\n",
    "5\n",
    "[:method, [[0]]]\n",
    "4\n",
    "1\n",
    "\"w\"\n",
    "9\n",
    "[1, 2]\n",
    "1\n",
);

#[test]
fn test_syntax_local_binding_forms_execution() {
    let output = run_example("syntax/local_binding_forms.rb");
    assert_eq!(output, LOCAL_BINDING_FORMS_OUTPUT);
}

#[test]
fn test_syntax_local_binding_forms_no_parens_execution() {
    let output = run_example("syntax/local_binding_forms_no_parens.rb");
    assert_eq!(output, LOCAL_BINDING_FORMS_OUTPUT);
}

/// The expected output of both `syntax/refused_forms` variants.
const REFUSED_FORMS_OUTPUT: &str = concat!(
    "refused  \"->(x) x + 1\"\n",
    "refused  \"-> 42\"\n",
    "refused  \"add_ten = x -> x + 10\"\n",
    "refused  \"add = (x, y) -> x + y\"\n",
    "refused  \"def skipped *\\nend\"\n",
    "refused  \"def skipped **\\nend\"\n",
    "refused  \"def skipped &\\nend\"\n",
    "refused  \"match 1\\nwhen 1\\nend\"\n",
    "refused  \"-> { |x| x }\"\n",
    "refused  \"-> do |x| x end\"\n",
    "read     \"->(x) { x + 1 }\"\n",
    "read     \"def kept *; end\"\n",
    "read     \"def kept *\\nrest\\nend\"\n",
    "1..2\n",
    "3..\n",
);

#[test]
fn test_syntax_refused_forms_execution() {
    let output = run_example("syntax/refused_forms.rb");
    assert_eq!(output, REFUSED_FORMS_OUTPUT);
}

#[test]
fn test_syntax_refused_forms_no_parens_execution() {
    let output = run_example("syntax/refused_forms_no_parens.rb");
    assert_eq!(output, REFUSED_FORMS_OUTPUT);
}

/// The expected output of both `syntax/literal_condition_warnings` variants.
const LITERAL_CONDITION_WARNINGS_OUTPUT: &str = concat!(
    "literal_conditions_fixture.rb:1: warning: integer literal in flip-flop\n",
    "literal_conditions_fixture.rb:1: warning: integer literal in flip-flop\n",
    "literal_conditions_fixture.rb:2: warning: regex literal in condition\n",
    "literal_conditions_fixture.rb:3: warning: string literal in condition\n",
    "literal_conditions_fixture.rb:4: warning: regex literal in condition\n",
    "literal_conditions_fixture.rb:6: warning: found '= literal' in conditional, should be ==\n",
    "literal_conditions_fixture.rb:7: warning: found '= literal' in conditional, should be ==\n",
    "literal_conditions_fixture.rb:8: warning: found '= literal' in conditional, should be ==\n",
    "nil\n",
    "1\n",
    "evaluated.rb:7: warning: regex literal in condition\n",
    "(none):2: warning: integer literal in flip-flop\n",
    "(none):2: warning: integer literal in flip-flop\n",
    "(none):3: warning: regex literal in condition\n",
    "nil\n",
    "1\n",
);

#[test]
fn test_syntax_literal_condition_warnings_execution() {
    let output = run_example("syntax/literal_condition_warnings.rb");
    assert_eq!(output, LITERAL_CONDITION_WARNINGS_OUTPUT);
}

#[test]
fn test_syntax_literal_condition_warnings_no_parens_execution() {
    let output = run_example("syntax/literal_condition_warnings_no_parens.rb");
    assert_eq!(output, LITERAL_CONDITION_WARNINGS_OUTPUT);
}

/// The expected output of both `syntax/assignments_as_values` variants.
const ASSIGNMENTS_AS_VALUES_OUTPUT: &str = concat!(
    "8\n",
    "5\n",
    "[2, [1, 2]]\n",
    "1.2\n",
    "[[1], :west, nil]\n",
    "[[], nil, :reloaded]\n",
    "[[5, 6], nil, nil]\n",
    "[7]\n",
    "[\"shipped\", \"none\"]\n",
    "[8, 9, {rates: [8, 9]}]\n",
);

#[test]
fn test_syntax_assignments_as_values_execution() {
    let output = run_example("syntax/assignments_as_values.rb");
    assert_eq!(output, ASSIGNMENTS_AS_VALUES_OUTPUT);
}

#[test]
fn test_syntax_assignments_as_values_no_parens_execution() {
    let output = run_example("syntax/assignments_as_values_no_parens.rb");
    assert_eq!(output, ASSIGNMENTS_AS_VALUES_OUTPUT);
}

/// The expected output of both `syntax/clause_bodies` variants.
const CLAUSE_BODIES_OUTPUT: &str = concat!(
    "[nil, 1]\n",
    "\"Rates\"\n",
    "[1, 2]\n",
    "\"2 warehouse 2\"\n",
    "[1]\n",
    "[1, 3, \"rates\"]\n",
    "[false, :marker]\n",
    "{globals: [\"globals\", \"global_variables\"], ivars: [\"ivars\"]}\n",
    "{\"a\" => :nil, \"b\" => :nil}\n",
    "[2]\n",
);

#[test]
fn test_syntax_clause_bodies_execution() {
    let output = run_example("syntax/clause_bodies.rb");
    assert_eq!(output, CLAUSE_BODIES_OUTPUT);
}

#[test]
fn test_syntax_clause_bodies_no_parens_execution() {
    let output = run_example("syntax/clause_bodies_no_parens.rb");
    assert_eq!(output, CLAUSE_BODIES_OUTPUT);
}

/// The expected output of both `syntax/definition_errors` variants.
const DEFINITION_ERRORS_OUTPUT: &str = "[2, 3]\n[:a, 1, 9]\nfalse\n\"17\"\n\"LedgerRate is not a class\"\ntrue\n\"LedgerBook is not a module\"\n\"superclass mismatch for class LedgerEntry\"\n\"superclass must be an instance of Class (given an instance of Integer)\"\n\"nil is not a class/module\"\n\"can't define singleton\"\nTypeError\n\"numbered parameter '_1' is not a local variable\"\n";

#[test]
fn test_syntax_definition_errors_execution() {
    let output = run_example("syntax/definition_errors.rb");
    assert_eq!(output, DEFINITION_ERRORS_OUTPUT);
}

#[test]
fn test_syntax_definition_errors_no_parens_execution() {
    let output = run_example("syntax/definition_errors_no_parens.rb");
    assert_eq!(output, DEFINITION_ERRORS_OUTPUT);
}

/// The expected output of both `syntax/subscript_block` variants.
const SUBSCRIPT_BLOCK_OUTPUT: &str = "6\n4\n6\n3\n4\n2\n2\n";

#[test]
fn test_syntax_subscript_block_execution() {
    let output = run_example("syntax/subscript_block.rb");
    assert_eq!(output, SUBSCRIPT_BLOCK_OUTPUT);
}

#[test]
fn test_syntax_subscript_block_no_parens_execution() {
    let output = run_example("syntax/subscript_block_no_parens.rb");
    assert_eq!(output, SUBSCRIPT_BLOCK_OUTPUT);
}

#[test]
fn test_syntax_forms_aruba_and_its_dependencies_use() {
    let output = run_example("syntax/gem_syntax_forms.rb");
    assert_eq!(
        output,
        "1\n3\n\"bad size\"\n12\n8\n2\n[2, 4]\n[3]\n{line: 1}\n{total: 3, \"key\" => 9}\n:callable\nObject\n"
    );
}

#[test]
fn defined_without_parentheses_stops_at_and_and_or() {
    let output = run_example("syntax/defined_before_and.rb");
    assert_eq!(
        output,
        "nil\n\"instance-variable\"\nnil\n\"expression\"\n:reached\n"
    );
}

#[test]
fn a_when_list_may_open_with_an_index_of_a_scoped_constant() {
    let output = run_example("syntax/when_scoped_constant_index_list.rb");
    assert_eq!(output, ":installed\n:elsewhere\n");
}

#[test]
fn a_capitalized_scoped_name_followed_by_a_value_is_a_call() {
    let output = run_example("syntax/scoped_capitalized_call_without_parentheses.rb");
    assert_eq!(
        output,
        "\"made from 1042\"\n\"made from 1043\"\nLedger::Entry\n"
    );
}

#[test]
fn a_heredoc_terminator_may_be_written_in_lowercase() {
    let output = run_example("syntax/heredoc_lowercase_terminator.rb");
    assert_eq!(output, "\"# line 11\\np :run\\n\"\n[1, 2]\n:singleton\n");
}

#[test]
fn a_bare_yield_is_one_side_of_a_ternary() {
    let output = run_example("syntax/yield_in_a_ternary.rb");
    assert_eq!(
        output,
        "\"<rss>empty</rss>\"\n\"<rss>items</rss>\"\n:none\n:total\n"
    );
}

#[test]
fn an_index_call_takes_keywords_inside_its_brackets() {
    let output = run_example("syntax/index_with_keywords.rb");
    assert_eq!(output, "[[1, 2, 3], 1234]\n[[5, 8], 99]\n[[13], nil]\n");
}

#[test]
fn defined_joins_a_modifier_condition_across_lines() {
    let output = run_example("syntax/defined_in_a_modifier_condition_across_lines.rb");
    assert_eq!(output, "1\n");
}

#[test]
fn multiple_assignment_to_a_scoped_constant_setter() {
    let output = run_example("syntax/multiple_assignment_to_a_scoped_constant_setter.rb");
    assert_eq!(output, "[nil, \"UTC\"]\n[1, \"EST\"]\n[\"CST\", 2]\n");
}

#[test]
fn escaped_interpolation_openers_inside_interpolation() {
    let output = run_example("syntax/escaped_interpolation_openers_inside_interpolation.rb");
    assert_eq!(
        output,
        r##""A"
"\#{} a"
"x\#$yz"
"\#{} a"
"A"
"B"
"\"\#{abac}\""
"\#{"
"BEFORE-|-AFTER"
"##
    );
}

#[test]
fn test_syntax_include_as_a_local_execution() {
    let output = run_example("syntax/include_as_a_local.rb");
    assert_eq!(output, "[\"1\"]\n[\"btree\", \"id\", nil]\n2\n");
}

#[test]
fn test_syntax_raise_an_assignment_execution() {
    let output = run_example("syntax/raise_an_assignment.rb");
    assert_eq!(
        output,
        "\"found UTF-8\"\nEncodingFound\n[\"bad ledger\", true]\n"
    );
}

#[test]
fn test_syntax_operator_after_end_execution() {
    let output = run_example("syntax/operator_after_end.rb");
    assert_eq!(output, "6\nnil\n11\n\"aa\"\n4\n");
}

#[test]
fn test_syntax_singleton_class_assigned_to_a_constant_execution() {
    let output = run_example("syntax/singleton_class_assigned_to_a_constant.rb");
    assert_eq!(
        output,
        concat!(
            "{id: 1, class: \"entry\"}\ntrue\n",
            "\"private constant Parser::AttributeMerger referenced\"\n465\n[:Totals]\n",
        )
    );
}

#[test]
fn test_syntax_regexp_with_a_quote_in_interpolation_execution() {
    let output = run_example("syntax/regexp_with_a_quote_in_interpolation.rb");
    assert_eq!(output, "'it\\'s'\n<__x_} 2 1>\n");
}

#[test]
fn test_syntax_attr_names_as_locals_execution() {
    let output = run_example("syntax/attr_names_as_locals.rb");
    assert_eq!(
        output,
        concat!(
            "\"attr_accessor :id, :name\\n\"\n3\n",
            "[:draft, :draft=]\n[:count, :total]\n[:note=, :summary]\n",
            "\"attr_reader id, name\\n\"\n",
        )
    );
}

#[test]
fn test_syntax_defined_label_execution() {
    let output = run_example("syntax/defined_label.rb");
    assert_eq!(
        output,
        "{defined?: :DefinedNode, def: :DefNode}\n{defined?: 1}\n{defined?: 2}\n\"local-variable\"\n"
    );
}

#[test]
fn test_syntax_when_array_values_execution() {
    let output = run_example("syntax/when_array_values.rb");
    assert_eq!(output, "\"*\"\n\"?\"\n\"{3}\"\n\"pair or five\"\n");
}

#[test]
fn test_syntax_do_block_in_parenthesized_argument_execution() {
    let output = run_example("syntax/do_block_in_parenthesized_argument.rb");
    assert_eq!(
        output,
        "[\"example0.rb\", \"example1.rb\"]\n[\"A\", \"B\"]\n"
    );
}

#[test]
fn test_syntax_do_block_in_parenthesized_condition_execution() {
    let output = run_example("syntax/do_block_in_parenthesized_condition.rb");
    assert_eq!(output, ":large_entry\n:stopped\n:done\n");
}

#[test]
fn a_brace_after_a_semicolon_opens_a_hash() {
    let output = run_example("syntax/brace_after_a_semicolon.rb");
    assert_eq!(output, "[\"retries\", 3]\n[\"ready\", true]\n[0, 1]\n");
}

#[test]
fn test_a_heredoc_may_be_named_with_digits() {
    let output = run_example("syntax/heredoc_named_with_digits.rb");
    assert_eq!(
        output,
        concat!("[\"first line\", \"second line\\n\"]\n", "\"  THIRD\\n\"\n",)
    );
}

#[test]
fn test_character_literals_take_unicode_escapes() {
    let output = run_example("syntax/character_literals_with_unicode_escapes.rb");
    assert_eq!(
        output,
        "[\"\\u0018\", \"\\u007F\", \"A\", \"\\t\", \"a\"]\n"
    );
}

#[test]
fn test_a_binary_operator_continues_onto_an_indexed_constant() {
    let output = run_example("syntax/binary_operator_continued_onto_an_indexed_constant.rb");
    assert_eq!(output, "28\n70\n");
}

#[test]
fn test_a_condition_assigns_the_value_of_an_or_assignment() {
    let output = run_example("syntax/condition_assigns_the_value_of_an_or_assignment.rb");
    assert_eq!(
        output,
        concat!(
            "store objects\n",
            "\"object stream\"\n",
            "\"object stream\"\n",
            "[2, 2, 3]\n",
        )
    );
}

#[test]
fn test_assignments_inside_modifier_conditions_and_value_lists() {
    let output = run_example("syntax/assignments_inside_conditions_and_value_lists.rb");
    assert_eq!(
        output,
        concat!(
            ":none\n",
            "[:read, :value]\n",
            "[:given, :value]\n",
            ":stored\n",
            "{entry: nil}\n",
            "1\n",
            "2\n",
            "[[\"script.js\"], [\"hello\", \"console\"]]\n",
            "[\"hello\", \"console\"]\n",
            "[1, 2, 3]\n",
            "2\n",
        )
    );
}

#[test]
fn test_syntax_yield_without_parens_execution() {
    let output = run_example("syntax/yield_without_parens.rb");
    assert_eq!(
        output,
        "[1, 3]\n[1, {two: 3}]\n[4, 5]\n[6, 7, true]\n{\"a\" => 1}\n"
    );
}

#[test]
fn test_syntax_quoted_labels_without_parens_execution() {
    let output = run_example("syntax/quoted_labels_without_parens.rb");
    assert_eq!(
        output,
        "[:karma, {\"namespaced/email\": true}]\n[:karma, {\"namespaced/email\": true}]\n[:karma, {\"a b\": 1, c: 2}]\n[{x: 1, b: 2, \"c\" => 3, \"d e\": 4}]\n"
    );
}

#[test]
fn test_syntax_keyword_named_methods_on_one_line_execution() {
    let output = run_example("syntax/keyword_named_methods_on_one_line.rb");
    assert_eq!(
        output,
        "false\n\"Rex\"\n\"Rex\"\ntrue\n:begun\n[\"circle\", 9]\n"
    );
}

#[test]
fn test_basics_parenthesized_targets_across_lines_execution() {
    let output = run_example("basics/parenthesized_targets_across_lines.rb");
    assert_eq!(output, "[2024, 5, 17, 9, 30]\n[:a, :b]\n[1, [2, 3]]\n");
}
