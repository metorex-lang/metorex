// Building classes and modules while the program runs.

use super::super::run_example;
use super::*;
#[test]
fn test_metaprogramming_top_level_define_method_execution() {
    let expected = "true\nboing\nfalse\nfalse\n";
    let output = run_example("metaprogramming/top_level_define_method.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_anonymous_class_execution() {
    let expected = "foo\nfoo\nbaz\nModule\n";
    let output = run_example("metaprogramming/anonymous_class.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_eval_execution() {
    let expected = "true\na widget\n42\n2\ntrue\nA WIDGET\n[\"custom.rb\", 102]\n:ok\n";
    let output = run_example("metaprogramming/class_eval.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_eval_parens_execution() {
    let expected = "true\na widget\n42\n2\ntrue\nA WIDGET\n[\"custom.rb\", 102]\n:ok\n";
    let output = run_example("metaprogramming/class_eval_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_exec_execution() {
    let expected = "gadget\n42\n2\ntag\n42\n";
    let output = run_example("metaprogramming/class_exec.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_exec_parens_execution() {
    let expected = "gadget\n42\n2\ntag\n42\n";
    let output = run_example("metaprogramming/class_exec_parens.rb");
    assert_eq!(output, expected);
}

// 14.3 — Runtime Class Modification

#[test]
fn test_metaprogramming_class_modification_execution() {
    let expected = r#"=== alias_method ===
Hello, Alice!
Hello, Bob!

=== remove_method ===
moving
no method: speak

=== undef_method ===
Base farewell
undefined: greet

=== multiple aliases ===
HELLO
HELLO
HELLO

=== module_function ===
14
12

=== remove_method with inheritance ===
Parent greet
"#;
    let output = run_example("metaprogramming/class_modification/class_modification.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_modification_no_parens_execution() {
    let expected = r#"=== alias_method ===
Hello, Alice!
Hello, Bob!

=== remove_method ===
moving
no method: speak

=== undef_method ===
Base farewell
undefined: greet

=== multiple aliases ===
HELLO
HELLO
HELLO

=== module_function ===
14
12

=== remove_method with inheritance ===
Parent greet
"#;
    let output = run_example("metaprogramming/class_modification/class_modification_no_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_variable_defined_execution() {
    let expected = "true\ntrue\nfalse\ntrue\ntrue\ntrue\ntrue\ntrue\nfalse\n";
    let output = run_example("metaprogramming/class_variable_defined.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_variable_defined_parens_execution() {
    let expected = "true\ntrue\nfalse\ntrue\ntrue\ntrue\ntrue\ntrue\nfalse\n";
    let output = run_example("metaprogramming/class_variable_defined_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_variable_get_execution() {
    let expected = "7\n7\nyes\n7\nhere\nmissing raises NameError\n";
    let output = run_example("metaprogramming/class_variable_get.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_variable_get_parens_execution() {
    let expected = "7\n7\nyes\n7\nhere\nmissing raises NameError\n";
    let output = run_example("metaprogramming/class_variable_get_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_variable_set_execution() {
    let expected =
        "on\non\n3\n3\nfrozen Class raises FrozenError\nfrozen Module raises FrozenError\n";
    let output = run_example("metaprogramming/class_variable_set.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_variable_set_parens_execution() {
    let expected =
        "on\non\n3\n3\nfrozen Class raises FrozenError\nfrozen Module raises FrozenError\n";
    let output = run_example("metaprogramming/class_variable_set_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_variables_execution() {
    let expected =
        "[:@@base, :@@shared]\n[:@@derived, :@@base, :@@shared]\n[:@@derived]\n[:@@flag]\n";
    let output = run_example("metaprogramming/class_variables.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_class_variables_parens_execution() {
    let expected =
        "[:@@base, :@@shared]\n[:@@derived, :@@base, :@@shared]\n[:@@derived]\n[:@@flag]\n";
    let output = run_example("metaprogramming/class_variables_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_module_constants_execution() {
    let expected = "[:DEEP_CONST, :OWN_CONST, :SHALLOW_CONST]\n[:OWN_CONST]\n[:OWN_CONST]\n[:DEEP_CONST, :SHALLOW_CONST]\nW\ntrue\ntrue\ntrue\n";
    let output = run_example("metaprogramming/module_constants.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_module_constants_parens_execution() {
    let expected = "[:DEEP_CONST, :OWN_CONST, :SHALLOW_CONST]\n[:OWN_CONST]\n[:OWN_CONST]\n[:DEEP_CONST, :SHALLOW_CONST]\nW\ntrue\ntrue\ntrue\n";
    let output = run_example("metaprogramming/module_constants_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_inside_a_singleton_class_execution() {
    let output = run_example("metaprogramming/inside_a_singleton_class.rb");
    assert_eq!(output, INSIDE_A_SINGLETON_CLASS_OUTPUT);
}

#[test]
fn test_metaprogramming_inside_a_singleton_class_no_parens_execution() {
    let output = run_example("metaprogramming/inside_a_singleton_class_no_parens.rb");
    assert_eq!(output, INSIDE_A_SINGLETON_CLASS_OUTPUT);
}

const EXTEND_WITH_SEVERAL_MODULES: &str = concat!(
    ":loud\n",
    "[#<Class:Speaker>, Loud, Quiet]\n",
    ":quiet\n",
    "[TypeError, \"wrong argument type Integer (expected Module)\"]\n",
    "[ArgumentError, \"wrong number of arguments (given 0, expected 1+)\"]\n",
    "[TypeError, \"wrong argument type Class (expected Module)\"]\n",
);

#[test]
fn test_metaprogramming_extend_with_several_modules_execution() {
    let output = run_example("metaprogramming/extend_with_several_modules.rb");
    assert_eq!(output, EXTEND_WITH_SEVERAL_MODULES);
}

#[test]
fn test_metaprogramming_extend_with_several_modules_no_parens_execution() {
    let output = run_example("metaprogramming/extend_with_several_modules_no_parens.rb");
    assert_eq!(output, EXTEND_WITH_SEVERAL_MODULES);
}

const ALIAS_IN_CORE_SUBCLASSES: &str = concat!(
    ":a\n", ":b\n", "2\n", "6\n", ":none\n", "5\n", "6\n", "\"HI\"\n",
);

#[test]
fn test_metaprogramming_alias_in_core_subclasses_execution() {
    let output = run_example("metaprogramming/alias_in_core_subclasses.rb");
    assert_eq!(output, ALIAS_IN_CORE_SUBCLASSES);
}

#[test]
fn test_metaprogramming_alias_in_core_subclasses_no_parens_execution() {
    let output = run_example("metaprogramming/alias_in_core_subclasses_no_parens.rb");
    assert_eq!(output, ALIAS_IN_CORE_SUBCLASSES);
}

const PUBLIC_THROUGH_EXTEND_SELF: &str = concat!(
    "true\n",
    "nil\n",
    "true\n",
    "false\n",
    "[true, false]\n",
    "[false, true]\n",
);

#[test]
fn test_metaprogramming_public_through_extend_self_execution() {
    let output = run_example("metaprogramming/public_through_extend_self.rb");
    assert_eq!(output, PUBLIC_THROUGH_EXTEND_SELF);
}

#[test]
fn test_metaprogramming_public_through_extend_self_no_parens_execution() {
    let output = run_example("metaprogramming/public_through_extend_self_no_parens.rb");
    assert_eq!(output, PUBLIC_THROUGH_EXTEND_SELF);
}

#[test]
fn test_class_exec_binds_a_splat_parameter_with_and_without_arguments() {
    let output = run_example("metaprogramming/class_exec_splat_parameter.rb");
    assert_eq!(output, "{}\n{skip: true}\n");
}

#[test]
fn test_class_exec_reads_a_captured_local_named_like_a_kernel_function() {
    let output = run_example("metaprogramming/class_exec_captured_local_named_like_a_function.rb");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines[1], ":be_a");
    assert_eq!(lines[3], ":be_an");
    assert!(lines[0].starts_with("#<NoMethodError: undefined method 'be_a' for an instance of"));
}

#[test]
fn test_class_exec_reads_its_captures_over_a_caller_local_of_the_same_name() {
    let output = run_example("metaprogramming/class_exec_block_named_like_a_caller_local.rb");
    assert_eq!(output, "[:ran, Object]\n:argument\n:caller_local\n");
}

#[test]
fn a_module_keeps_its_place_when_an_ancestor_includes_it_later() {
    let output = run_example("metaprogramming/include_into_a_module_a_class_already_includes.rb");
    assert_eq!(
        output,
        concat!(
            "[Derived, Shared, Earlier, Mixed, Base, Shared]\n",
            "\"Shared\"\n",
            "Shared\n",
            "[Array, Shared, Enumerable]\n",
            "\"Shared\"\n",
        )
    );
}

#[test]
fn a_class_method_set_aside_on_the_singleton_class_comes_back_in_place() {
    let output = run_example("metaprogramming/stub_a_class_method_through_its_singleton_class.rb");
    assert_eq!(
        output,
        concat!(
            "\"stubbed\"\n",
            "String\n",
            "String\n",
            "false\n",
            "\"stubbed\"\n",
            "Time\n",
            "Time\n",
            "false\n",
            "\"real CET\"\n",
            "\"inner\"\n",
            "\"outer\"\n",
            "Time\n",
        )
    );
}

#[test]
fn a_public_class_method_from_an_extended_module_hides_a_private_one_above_it() {
    let output = run_example("metaprogramming/public_inherited_from_an_extended_module.rb");
    assert_eq!(
        output,
        concat!(
            "inherited PostsController\n",
            "inherited PostsController\n",
            "false\n",
            "true\n",
            "Wrapping\n",
        )
    );
}

#[test]
fn a_public_method_from_an_included_module_hides_a_private_one_in_the_superclass() {
    let output =
        run_example("metaprogramming/public_method_from_an_included_module_over_a_private_one.rb");
    assert_eq!(
        output,
        concat!(
            "\"checked private req\"\n",
            "true\n",
            "private method 'load_session' called for an instance of Persisted\n",
        )
    );
}

#[test]
fn an_instance_of_a_module_subclass_mixes_in_what_its_block_defines() {
    let output = run_example("metaprogramming/include_an_instance_of_a_module_subclass.rb");
    assert_eq!(
        output,
        "\"welcome\"\n\"WELCOME\"\nDelegator\ntrue\n\"HELLO\"\n"
    );
}

#[test]
fn test_metaprogramming_included_hook_stays_with_its_module_execution() {
    let output = run_example("metaprogramming/included_hook_stays_with_its_module.rb");
    assert_eq!(
        output,
        "Helpers included in Bundle\nHooked included in Wrapper\nWrapper included in View\n[]\n[Page, Bundle, Helpers]\n"
    );
}

#[test]
fn test_metaprogramming_module_dup_keeps_its_state_execution() {
    let output = run_example("metaprogramming/module_dup_keeps_its_state.rb");
    assert_eq!(
        output,
        ":the_proxy\n:the_proxy\nfalse\n:the_proxy\n:helped\n"
    );
}
