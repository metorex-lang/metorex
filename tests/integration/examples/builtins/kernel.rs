// The Kernel functions every object reaches.

use super::super::run_example;
use super::*;
// 10.4.12 — Builtins

#[test]
fn test_builtins_type_introspection() {
    let expected = "true\nfalse\ntrue\ntrue\ntrue\ntrue\ntrue\nNumeric\nBasicObject\n6\ntrue\ntrue\nAnimal\n2\nRex\n3\n4\n";
    let output = run_example("builtins/type_introspection.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_defined_keyword_execution() {
    let expected = "local-variable\n\nmethod\nconstant\n\nglobal-variable\n\nexpression\nexpression\nnil\ntrue\nlocal-variable\n";
    let output = run_example("builtins/defined_keyword.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_defined_keyword_parens_execution() {
    let expected = "local-variable\n\nmethod\nconstant\nexpression\n";
    let output = run_example("builtins/defined_keyword_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_kernel_conversion_execution() {
    let expected = "42\n3\n42\n\n1\n2\nhi\ncan't convert TrueClass into Integer\ncan't convert nil into Integer\n";
    let output = run_example("builtins/kernel_conversion.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_kernel_conversion_parens_execution() {
    let expected = "42\n3\n42\n\n1\n2\nhi\ncan't convert TrueClass into Integer\ncan't convert nil into Integer\n";
    let output = run_example("builtins/kernel_conversion_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_or_assign_execution() {
    let expected = "42\n42\nfalse\nfalse\nworld\n";
    let output = run_example("builtins/or_assign.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_or_assign_parens_execution() {
    let expected = "42\n42\nfalse\nfalse\nworld\n";
    let output = run_example("builtins/or_assign_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_defined_extended_execution() {
    let expected = "local-variable\nmethod\nconstant\n\nglobal-variable\n\ninstance-variable\n\nexpression\nexpression\nnil\ntrue\nyield\n\n\n";
    let output = run_example("builtins/defined_extended.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_kernel_hash_execution() {
    let expected = "0\n0\n0\n1\nfast\nfast\ncan't convert Broken to Hash (Broken#to_hash gives String)\ncan't convert Object into Hash\ntrue\ntrue\ntrue\ntrue\nfalse\n";
    let output = run_example("builtins/kernel_hash.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_kernel_integer_execution() {
    let expected = "42\n3\n-3\n42\n42\n1000\n7\n-7\n31\n10\n15\n15\n99\n255\n5\n14929\n4\nnil\nnil\nnil\n12\n5\ninvalid value for Integer(): \"1__2\"\ncan't convert nil into Integer\nbase specified for non string value\nNaN\n10\ntrue\n";
    let output = run_example("builtins/kernel_integer.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_kernel_string_execution() {
    let expected = "\"already\"\n\"\"\n\"1.12\"\n\"true\"\n\"false\"\n\"42\"\n\"Object\"\nsymbol\ntag\ncan't convert Silent into String\ncan't convert Wrong to String (Wrong#to_s gives Integer)\ntrue\nmetorex\n7\nMETOREX\ntrue\ntrue\n7\ntrue\n";
    let output = run_example("builtins/kernel_string.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_kernel_array_execution() {
    let expected = concat!(
        "[]\n",
        "[1, 2]\n",
        "[3]\n",
        "[[:a, 1]]\n",
        "[1, 2]\n",
        "[3, 4]\n",
        "[5, 6]\n",
        "[7, 8]\n",
        "can't convert BadAry to Array (BadAry#to_ary gives String)\n",
        "can't convert BadToA to Array (BadToA#to_a gives String)\n",
        "true\n",
    );
    let output = run_example("builtins/kernel_array.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_kernel_array_parens_execution() {
    let expected = concat!(
        "[]\n",
        "[1, 2]\n",
        "[3]\n",
        "[[:a, 1]]\n",
        "[1, 2]\n",
        "[3, 4]\n",
        "[5, 6]\n",
        "[7, 8]\n",
        "can't convert BadAry to Array (BadAry#to_ary gives String)\n",
        "can't convert BadToA to Array (BadToA#to_a gives String)\n",
        "true\n",
    );
    let output = run_example("builtins/kernel_array_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_kernel_complex_execution() {
    let expected = concat!(
        "3\n",
        "4\n",
        "3+4i\n",
        "(3+4i)\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "invalid value for convert(): \"ruby\"\n",
        "can't convert nil into Complex\n",
        "nil\n",
        "true\n"
    );
    let output = run_example("builtins/kernel_complex.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_kernel_complex_parens_execution() {
    let expected = concat!(
        "3\n",
        "4\n",
        "3+4i\n",
        "(3+4i)\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "true\n",
        "invalid value for convert(): \"ruby\"\n",
        "can't convert nil into Complex\n",
        "nil\n",
        "true\n"
    );
    let output = run_example("builtins/kernel_complex_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_kernel_float_execution() {
    let expected = concat!(
        "1.0\n",
        "1.5\n",
        "10.0\n",
        "10.0\n",
        "10.0\n",
        "-10.0\n",
        "1000.0\n",
        "1.0\n",
        "2000.0\n",
        "0.002\n",
        "16.0\n",
        "-123.0\n",
        "0.5\n",
        "1024.0\n",
        "1.0\n",
        "Infinity\n",
        "0.0\n",
        "true\n",
        "true\n",
        "1\n",
        "true\n",
        "1.25\n",
        "invalid value for Float(): \"float\"\n",
        "invalid value for Float(): \"10.0.0\"\n",
        "invalid value for Float(): \"10D\"\n",
        "invalid value for Float(): \"1+1\"\n",
        "invalid value for Float(): \"_1\"\n",
        "invalid value for Float(): \"10_\"\n",
        "invalid value for Float(): \" \"\n",
        "invalid value for Float(): \"1 2\"\n",
        "invalid value for Float(): \"2e\"\n",
        "invalid value for Float(): \"e2\"\n",
        "invalid value for Float(): \"0x_10\"\n",
        "can't convert nil into Float\n",
        "can't convert 2+3i into Float\n",
        "nil\n",
        "nil\n",
        "true\n"
    );
    let output = run_example("builtins/kernel_float.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_kernel_float_parens_execution() {
    let expected = concat!(
        "1.0\n",
        "1.5\n",
        "10.0\n",
        "10.0\n",
        "10.0\n",
        "-10.0\n",
        "1000.0\n",
        "1.0\n",
        "2000.0\n",
        "0.002\n",
        "16.0\n",
        "-123.0\n",
        "0.5\n",
        "1024.0\n",
        "1.0\n",
        "Infinity\n",
        "0.0\n",
        "true\n",
        "true\n",
        "1\n",
        "true\n",
        "1.25\n",
        "invalid value for Float(): \"float\"\n",
        "invalid value for Float(): \"10.0.0\"\n",
        "invalid value for Float(): \"10D\"\n",
        "invalid value for Float(): \"1+1\"\n",
        "invalid value for Float(): \"_1\"\n",
        "invalid value for Float(): \"10_\"\n",
        "invalid value for Float(): \" \"\n",
        "invalid value for Float(): \"1 2\"\n",
        "invalid value for Float(): \"2e\"\n",
        "invalid value for Float(): \"e2\"\n",
        "invalid value for Float(): \"0x_10\"\n",
        "can't convert nil into Float\n",
        "can't convert 2+3i into Float\n",
        "nil\n",
        "nil\n",
        "true\n"
    );
    let output = run_example("builtins/kernel_float_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_loop_enumerator_execution() {
    let expected = concat!(
        "3\n",
        "1\n",
        "2\n",
        "finished\n",
        "nil\n",
        "true\n",
        "Infinity\n",
        "4\n",
        "[[1, 2], [3, 4]]\n",
    );
    let output = run_example("builtins/loop_enumerator.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_loop_enumerator_parens_execution() {
    let expected = concat!(
        "3\n",
        "1\n",
        "2\n",
        "finished\n",
        "nil\n",
        "true\n",
        "Infinity\n",
        "4\n",
        "[[1, 2], [3, 4]]\n",
    );
    let output = run_example("builtins/loop_enumerator_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_kernel_open_execution() {
    let expected = concat!(
        "File\n",
        "first line\n",
        "second line\n",
        "nil\n",
        "first line\n",
        "first line\n",
        "[1, 2, 3]\n",
        "[]\n",
        "wrong number of arguments (given 0, expected 1..3)\n",
        "wrong number of arguments (given 4, expected 1..3)\n",
        "true\n",
        "true\n"
    );
    let output = run_example("builtins/kernel_open.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_kernel_open_parens_execution() {
    let expected = concat!(
        "File\n",
        "first line\n",
        "second line\n",
        "nil\n",
        "first line\n",
        "first line\n",
        "[1, 2, 3]\n",
        "[]\n",
        "wrong number of arguments (given 0, expected 1..3)\n",
        "wrong number of arguments (given 4, expected 1..3)\n",
        "true\n",
        "true\n"
    );
    let output = run_example("builtins/kernel_open_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_kernel_pp_execution() {
    let expected = concat!(
        "[1, 2, 3]\n",
        "{a: 1, \"b\" => 2}\n",
        "\"text\"\n",
        ":symbol\n",
        ":symbol\n",
        "1\n",
        "2\n",
        "[1, 2]\n",
        "nil\n",
        "true\n",
    );
    let output = run_example("builtins/kernel_pp.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_kernel_pp_parens_execution() {
    let expected = concat!(
        "[1, 2, 3]\n",
        "{a: 1, \"b\" => 2}\n",
        "\"text\"\n",
        ":symbol\n",
        ":symbol\n",
        "1\n",
        "2\n",
        "[1, 2]\n",
        "nil\n",
        "true\n",
    );
    let output = run_example("builtins/kernel_pp_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_argf_stream_execution() {
    let expected = concat!(
        "\"ARGF\"\n",
        "true\n",
        "[\"/tmp/metorex_argf_plain_two.txt\"]\n",
        "\"alpha\\n\"\n",
        "1\n",
        "false\n",
        "\"beta\\n\"\n",
        "true\n",
        "\"gamma\\n\"\n",
        "true\n",
        "[\"delta\\n\"]\n",
        "\"closed stream\"\n",
        "\"al\"\n",
        "2\n",
        "0\n",
        "\"a\"\n",
        "\"lpha\\nbeta\\n\"\n",
    );
    let output = run_example("builtins/argf_stream.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_argf_stream_parens_execution() {
    let expected = concat!(
        "\"ARGF\"\n",
        "true\n",
        "[\"/tmp/metorex_argf_parens_two.txt\"]\n",
        "\"alpha\\n\"\n",
        "1\n",
        "false\n",
        "\"beta\\n\"\n",
        "true\n",
        "\"gamma\\n\"\n",
        "true\n",
        "[\"delta\\n\"]\n",
        "\"closed stream\"\n",
        "\"al\"\n",
        "2\n",
        "0\n",
        "\"a\"\n",
        "\"lpha\\nbeta\\n\"\n",
    );
    let output = run_example("builtins/argf_stream_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_builtins_environment_lookup_coercion_execution() {
    let output = run_example("builtins/environment_lookup/coercion.rb");
    assert_eq!(output, ENVIRONMENT_LOOKUP_OUTPUT);
}

#[test]
fn test_builtins_environment_lookup_coercion_parens_execution() {
    let output = run_example("builtins/environment_lookup/coercion_parens.rb");
    assert_eq!(output, ENVIRONMENT_LOOKUP_OUTPUT);
}

#[test]
fn test_builtins_frozen_answers_execution() {
    let output = run_example("builtins/frozen_answers.rb");
    assert_eq!(output, FROZEN_ANSWERS_OUTPUT);
}

#[test]
fn test_builtins_frozen_answers_no_parens_execution() {
    let output = run_example("builtins/frozen_answers_no_parens.rb");
    assert_eq!(output, FROZEN_ANSWERS_OUTPUT);
}

/// The expected output of both `builtins/hash_literal_rules` variants.
const HASH_LITERAL_RULES_OUTPUT: &str = concat!(
    "\"region\"\n",
    "true\n",
    "\"REGION\"\n",
    "1\n",
    "{timeout: 5}\n",
    "{timeout: 5, retries: 2}\n",
    "{verbose: true, timeout: 5}\n",
    "can't convert BadOverrides to Hash (BadOverrides#to_hash gives Symbol)\n",
    "no implicit conversion of Integer into Hash\n",
    "key :a is duplicated\n",
    "{a: 2, b: 3}\n",
    "[:job, {}]\n",
    "true\n",
    "syntax error: {:a ==> 1}\n",
    "syntax error: {:a!=> 1}\n",
    "syntax error: {\"\\xC3\": 1}\n",
    "syntax error: {name!:}\n",
);

#[test]
fn test_builtins_hash_literal_rules_execution() {
    let output = run_example("builtins/hash_literal_rules.rb");
    assert_eq!(output, HASH_LITERAL_RULES_OUTPUT);
}

#[test]
fn test_builtins_hash_literal_rules_no_parens_execution() {
    let output = run_example("builtins/hash_literal_rules_no_parens.rb");
    assert_eq!(output, HASH_LITERAL_RULES_OUTPUT);
}

/// The expected output of both `builtins/defined_forms` variants.
const DEFINED_FORMS_OUTPUT: &str = "[\"self\", \"nil\", \"true\", \"false\"]\ntrue\n[\"expression\", nil]\n\"method\"\n\"expression\"\n\"expression\"\n[:note]\n[\"method\", \"method\", \"method\", nil]\n[\"assignment\", \"assignment\", \"assignment\"]\n[\"global-variable\", nil, \"global-variable\"]\n[\"global-variable\", \"global-variable\", nil]\n[[\"super\"], nil]\n[\"method\", nil]\n[\"expression\", \"expression\", \"method\"]\n";

#[test]
fn test_defined_super_in_an_extended_module_execution() {
    let output = run_example("builtins/defined_super_in_an_extended_module.rb");
    assert_eq!(output, "none\nnone\nabove\nabove\nabove\n");
}

#[test]
fn test_defined_forms_execution() {
    let output = run_example("builtins/defined_forms.rb");
    assert_eq!(output, DEFINED_FORMS_OUTPUT);
}

#[test]
fn test_defined_forms_no_parens_execution() {
    let output = run_example("builtins/defined_forms_no_parens.rb");
    assert_eq!(output, DEFINED_FORMS_OUTPUT);
}

/// The expected output of both `builtins/process_hash_seed` variants.
const PROCESS_HASH_SEED_OUTPUT: &str = "[\"14\", Integer, true, true]\n[\"10**30\", Integer, true, true]\n[\"3.14\", Integer, true, true]\n[\"Rational(1, 2)\", Integer, true, true]\n[\"Complex(1, 2)\", Integer, true, true]\n[\"'abc'\", Integer, true, true]\n[\":a\", Integer, true, true]\n[\"[1, 2]\", Integer, true, true]\n[\"{a: 1}\", Integer, true, true]\n";

#[test]
fn test_builtins_process_hash_seed_execution() {
    let output = run_example("builtins/process_hash_seed.rb");
    assert_eq!(output, PROCESS_HASH_SEED_OUTPUT);
}

#[test]
fn test_builtins_process_hash_seed_no_parens_execution() {
    let output = run_example("builtins/process_hash_seed_no_parens.rb");
    assert_eq!(output, PROCESS_HASH_SEED_OUTPUT);
}

/// The expected output of both `builtins/kernel_argument_checks` variants.
const KERNEL_ARGUMENT_CHECKS_OUTPUT: &str = "\"expected true or false as exception: 1\"\n\"expected true or false as exception: nil\"\n\"expected true or false as exception: :no\"\n\"expected true or false as exception: \\\"yes\\\"\"\nnil\n42\n\"base specified for non string value\"\n\"negative level (-1)\"\n\"negative size (-1)\"\n1\n1\n1\n1\nnil\nnil\n\"incomplete format specifier; use %% (double %) instead\"\n\"malformed format string\"\n\"malformed format string\"\nwarned: too many arguments for format string\n\"1\"\n";

#[test]
fn test_builtins_kernel_argument_checks_execution() {
    let output = run_example("builtins/kernel_argument_checks.rb");
    assert_eq!(output, KERNEL_ARGUMENT_CHECKS_OUTPUT);
}

#[test]
fn test_builtins_kernel_argument_checks_no_parens_execution() {
    let output = run_example("builtins/kernel_argument_checks_no_parens.rb");
    assert_eq!(output, KERNEL_ARGUMENT_CHECKS_OUTPUT);
}

#[test]
fn core_classes_made_from_literals_answer_no_new() {
    let output = run_example("builtins/core_classes_without_new.rb");
    assert_eq!(
        output,
        concat!(
            "Float false\nInteger false\nSymbol false\nNilClass false\n",
            "TrueClass false\nFalseClass false\nRational false\nComplex false\n",
            "Method false\nUnboundMethod false\nBinding false\nEncoding false\n",
            "false\nfalse\ntrue\n",
            "undefined method 'new' for class Encoding\n",
            "undefined method 'allocate' for class Complex\n",
            "true\n",
        )
    );
}

#[test]
fn not_match_answers_the_opposite_of_match_for_nil_and_any_receiver_with_one() {
    let output = run_example("builtins/not_match_operator_on_any_receiver.rb");
    assert_eq!(
        output,
        "true\ntrue\nfalse\nfalse\nNoMethodError\nfalse\ntrue\n"
    );
}

#[test]
fn a_ractor_reads_constants_holding_objects_made_shareable() {
    let output = run_example("builtins/ractor_reads_a_shareable_parser_constant.rb");
    assert_eq!(
        output,
        "true\ntrue\n\"example.com\"\ntrue\n[\"a\", \"b\"]\n"
    );
}

#[test]
fn a_frozen_string_constant_in_a_singleton_class_body_is_read_by_a_ractor() {
    let output =
        run_example("builtins/frozen_string_literal_constant_in_a_singleton_class_body.rb");
    assert_eq!(output, "true\n\".+-\"\n");
}

#[test]
fn the_frozen_string_literal_comment_of_a_required_file_freezes_its_literals() {
    let output = run_example("builtins/frozen_string_literal_in_a_required_file.rb");
    assert_eq!(output, "true\ntrue\ntrue\n");
}

#[test]
fn env_is_shareable_and_a_ractor_reads_it() {
    let output = run_example("builtins/ractor_reads_env.rb");
    assert_eq!(output, "true\n[\"set\", false]\ntrue\nfalse\n");
}

#[test]
fn marshal_round_trips_sets_and_their_members() {
    let output = run_example("builtins/marshal_round_trips_sets.rb");
    assert_eq!(
        output,
        concat!(
            "[\"text/html\", \"text/plain\"]\n",
            "Set\n",
            "2\n",
            "[\"htm\", \"html\"]\n",
            "Set[]\n",
            "true\n",
            "[\"shared\", \"shared\"]\n",
            "true\n",
            "true\n",
        )
    );
}

#[test]
fn marshal_round_trips_set_subclasses_and_variables() {
    let output = run_example("builtins/marshal_round_trips_set_subclasses.rb");
    assert_eq!(
        output,
        concat!(
            "Tags\n",
            "[3, 4]\n",
            "true\n",
            "\"\\x04\\bo:\\tTags\\x06:\\n@hash}\\ai\\bTi\\tTF\"\n",
            "Tags\n",
            "[3, 4]\n",
            "\"\\x04\\bIo:\\bSet\\x06:\\n@hash}\\x06i\\x06TF\\x06:\\n@noteI\\\"\\tkept\\x06:\\x06ET\"\n",
            "\"kept\"\n",
            "[1]\n",
            "true\n",
        )
    );
}

#[test]
fn pp_of_a_set_holding_itself_stops_at_the_cycle() {
    let output = run_example("builtins/pp_of_a_set_holding_itself.rb");
    assert_eq!(output, "Set[1, Set[...]]\nSet[]\n");
}

#[test]
fn set_inspect_renders_members_and_names_subclasses() {
    let output = run_example("builtins/set_inspect_with_members_and_subclasses.rb");
    assert_eq!(
        output,
        concat!(
            "Set[Ledger!, \"x\", :y, 1.5, nil, [1]]\n",
            "#<Tags: {1, 2}>\n",
            "\"#<Tags: {3}>\"\n",
            "\"#<Tags: {}>\"\n",
            "Set[#<Tags: {1}>]\n",
            "[#<Tags: {2}>]\n",
            "#<Tags: {1, #<Tags: {...}>}>\n",
            "Set[1, Set[...]]\n",
        )
    );
}

#[test]
fn test_builtins_instance_of_after_mixing_into_core_classes_execution() {
    let output = run_example("builtins/instance_of_after_mixing_into_core_classes.rb");
    assert_eq!(output, "true\ntrue\ntrue\ntrue\ntrue\ntrue\n");
}
