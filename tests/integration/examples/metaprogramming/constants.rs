// Reading and writing the constants a module holds.

use super::super::run_example;
#[test]
fn test_metaprogramming_const_added_hook_execution() {
    let expected = "[:TEST]\n[:TEST, :SECOND]\n[:TEST, :SECOND, :Autoload]\n[:TEST, :SECOND, :Autoload, :Child]\n[:TEST, :SECOND, :Autoload, :Child, :DIRECT]\n";
    let output = run_example("metaprogramming/const_added_hook.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_added_hook_parens_execution() {
    let expected = "[:TEST]\n[:TEST, :SECOND]\n[:TEST, :SECOND, :Autoload]\n[:TEST, :SECOND, :Autoload, :Child]\n[:TEST, :SECOND, :Autoload, :Child, :DIRECT]\n";
    let output = run_example("metaprogramming/const_added_hook_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_defined_execution() {
    let expected = "true\ntrue\ntrue\nfalse\nfalse\ntrue\ntrue\nfalse\ntrue\nfalse\nfalse\nNameError\nNameError\n";
    let output = run_example("metaprogramming/const_defined.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_defined_parens_execution() {
    let expected = "true\ntrue\ntrue\nfalse\nfalse\ntrue\ntrue\nfalse\ntrue\nfalse\nfalse\nNameError\nNameError\n";
    let output = run_example("metaprogramming/const_defined_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_get_execution() {
    let expected = ":from_parent\n:from_module\n:top\n:from_parent\n:top\n[:missing, :ANYTHING]\n:FROM_PARENT\nNameError\n";
    let output = run_example("metaprogramming/const_get.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_get_parens_execution() {
    let expected = ":from_parent\n:from_module\n:top\n:from_parent\n:top\n[:missing, :ANYTHING]\n:FROM_PARENT\nNameError\n";
    let output = run_example("metaprogramming/const_get_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_missing_execution() {
    let expected = "handled Anything\nhandled Direct\nuninitialized constant Bare::Nope\n:Nope\nuninitialized constant Bare::AlsoMissing\n";
    let output = run_example("metaprogramming/const_missing.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_missing_parens_execution() {
    let expected = "handled Anything\nhandled Direct\nuninitialized constant Bare::Nope\n:Nope\nuninitialized constant Bare::AlsoMissing\n";
    let output = run_example("metaprogramming/const_missing_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_set_execution() {
    let expected =
        "nil\nNamedRoot\nNamedRoot::B\nNamedRoot::B::C\ntrue\n41\nNameError\nFrozenError\n";
    let output = run_example("metaprogramming/const_set.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_set_parens_execution() {
    let expected =
        "nil\nNamedRoot\nNamedRoot::B\nNamedRoot::B::C\ntrue\n41\nNameError\nFrozenError\n";
    let output = run_example("metaprogramming/const_set_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_source_location_execution() {
    let expected = "true\ntrue\ntrue\n[\"virtual.rb\", 100]\n[]\nnil\ntrue\nnil\n";
    let output = run_example("metaprogramming/const_source_location.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_source_location_parens_execution() {
    let expected = "true\ntrue\ntrue\n[\"virtual.rb\", 100]\n[]\nnil\ntrue\nnil\n";
    let output = run_example("metaprogramming/const_source_location_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_deprecate_constant_execution() {
    let expected = concat!(
        "true\n",
        "false\n",
        ":old\n",
        ":kept\n",
        ":old\n",
        "true\n",
        ":old\n",
        "NameError\n",
        "private\n",
        ":hidden\n"
    );
    let output = run_example("metaprogramming/deprecate_constant.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_deprecate_constant_no_parens_execution() {
    let expected = "2\n1\nprivate\n";
    let output = run_example("metaprogramming/deprecate_constant_no_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_added_top_level_execution() {
    let expected = concat!(
        "added TopLevelModule to Object\n",
        "added TopLevelClass to Object\n",
        "added TopLevelConstant to Object\n",
        "added Outer to Object\n",
        "added Inner to Outer\n",
        "added Nested to Outer\n",
        "added AnonymousBound to Object\n",
        "AnonymousBound\n",
    );
    let output = run_example("metaprogramming/const_added_top_level.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_metaprogramming_const_added_top_level_parens_execution() {
    let expected = concat!(
        "added TopLevelModule to Object\n",
        "added TopLevelClass to Object\n",
        "added TopLevelConstant to Object\n",
        "added Outer to Object\n",
        "added Inner to Outer\n",
        "added Nested to Outer\n",
        "added AnonymousBound to Object\n",
        "AnonymousBound\n",
    );
    let output = run_example("metaprogramming/const_added_top_level_parens.rb");
    assert_eq!(output, expected);
}

/// The expected output of both `metaprogramming/constant_lookup` variants.
const CONSTANT_LOOKUP_OUTPUT: &str = "3\n3\n:from_base\n:missing_UNDEFINED_HERE\n\"uninitialized constant #<Settings module>::ABSENT\"\n:hidden\n\"constant\"\nnil\n[\"private constant Vault::SECRET referenced\", :SECRET, Vault]\n\"private constant Vault::Inner referenced\"\ntrue\n:top\n:top\n";

#[test]
fn test_metaprogramming_constant_lookup_execution() {
    let output = run_example("metaprogramming/constant_lookup.rb");
    assert_eq!(output, CONSTANT_LOOKUP_OUTPUT);
}

#[test]
fn test_metaprogramming_constant_lookup_no_parens_execution() {
    let output = run_example("metaprogramming/constant_lookup_no_parens.rb");
    assert_eq!(output, CONSTANT_LOOKUP_OUTPUT);
}

/// The expected output of both `metaprogramming/method_added_chain` variants.
const METHOD_ADDED_CHAIN_OUTPUT: &str = concat!(
    "[[:region=, :currency, :currency=, :load_rates, :store_rates], 5, :store_rates]\n",
    "[:method_added, :seen, :count, :last, :singletons, :refresh]\n",
);

#[test]
fn test_metaprogramming_method_added_chain_execution() {
    let output = run_example("metaprogramming/method_added_chain.rb");
    assert_eq!(output, METHOD_ADDED_CHAIN_OUTPUT);
}

#[test]
fn test_metaprogramming_method_added_chain_no_parens_execution() {
    let output = run_example("metaprogramming/method_added_chain_no_parens.rb");
    assert_eq!(output, METHOD_ADDED_CHAIN_OUTPUT);
}

/// The expected output of both `metaprogramming/extend_sees_later_methods` variants.
const EXTEND_SEES_LATER_METHODS_OUTPUT: &str = concat!(":second_version\n", ":second_version\n",);

#[test]
fn test_metaprogramming_extend_sees_later_methods_execution() {
    let output = run_example("metaprogramming/extend_sees_later_methods.rb");
    assert_eq!(output, EXTEND_SEES_LATER_METHODS_OUTPUT);
}

#[test]
fn test_metaprogramming_extend_sees_later_methods_no_parens_execution() {
    let output = run_example("metaprogramming/extend_sees_later_methods_no_parens.rb");
    assert_eq!(output, EXTEND_SEES_LATER_METHODS_OUTPUT);
}

#[test]
fn test_a_method_defined_from_a_block_reads_constants_where_the_block_was_written() {
    let expected = "[:feature, \"from Helper\", 1]\n[:feature, \"from Helper\", 2]\n\"found\"\n\"found\"\n\"found\"\n\"found\"\n\"found\"\n";
    let output = run_example("constants/define_singleton_method_block_cref.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_a_block_run_by_class_exec_reads_constants_where_it_was_written() {
    let expected = "\"top-level Diff::LCS\"\n\"top-level Diff::LCS\"\n\"top-level Diff::LCS\"\n";
    let output = run_example("constants/class_exec_block_lexical_lookup.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_a_when_constant_in_a_called_method_reads_where_the_method_was_written() {
    let output = run_example("constants/when_constant_in_called_method.rb");
    assert_eq!(output, ":array\n");
}

#[test]
fn test_module_reopens_the_module_a_top_level_alias_names() {
    let output = run_example("constants/reopen_module_through_alias.rb");
    assert_eq!(output, "[true, :added, :configured]\n[false, true]\n");
}

#[test]
fn test_include_and_extend_of_a_top_level_constant_skip_the_nested_one() {
    let output = run_example("constants/mixin_top_level_constant.rb");
    assert_eq!(output, "[:top_level, :top_level]\n");
}

#[test]
fn test_basic_object_class_exec_reads_constants_where_the_block_was_written() {
    let output = run_example("constants/basic_object_class_exec_reads_lexical_constants.rb");
    assert_eq!(output, "Class\n:outer_local\n");
}

#[test]
fn test_def_on_a_constant_in_a_class_body_opened_in_a_block_reaches_the_constant() {
    let output = run_example("constants/def_on_constant_in_block_class_body.rb");
    assert_eq!(
        output,
        "[:class_singleton, []]\n[:class_own, []]\n[:receiver_singleton, []]\n[:other_method]\n"
    );
}

#[test]
fn a_constant_of_an_inner_module_comes_ahead_of_an_autoload_registered_further_out() {
    let output = run_example("constants/inner_constant_shadows_outer_one_in_a_method.rb");
    assert_eq!(output, "inner\nfalse\n");
}

#[test]
fn a_def_in_a_class_exec_block_reads_constants_where_the_block_was_written() {
    let output = run_example("constants/def_in_class_exec_reads_constants_where_written.rb");
    assert_eq!(
        output,
        "the Freight matcher\nthe Freight matcher\nthe Freight matcher\nfreight size\nfreight weight\n"
    );
}

#[test]
fn a_constant_in_nested_module_exec_blocks_lands_where_the_outer_block_was_written() {
    let output = run_example("constants/constant_in_nested_module_exec_blocks.rb");
    assert_eq!(output, "true\n3\n");
}

#[test]
fn super_from_const_missing_raises_the_name_error_module_raises() {
    let output = run_example("constants/const_missing_super.rb");
    assert_eq!(
        output,
        ":found\nuninitialized constant Inventory::Gadget\n:Gadget\nuninitialized constant Inventory::Sprocket\n"
    );
}

#[test]
fn anonymous_classes_take_the_names_they_are_bound_to() {
    let output = run_example("constants/anonymous_classes_take_their_constant_names.rb");
    assert_eq!(
        output,
        "\"Top\"\n\"M::InModule\"\n\"C::InClass\"\n\"C::Plain\"\n\"N::Deep::Inner\"\n"
    );
}

#[test]
fn a_method_called_from_a_basic_object_class_body_reads_top_level_constants() {
    let output =
        run_example("constants/top_level_constant_from_a_method_called_in_a_basic_object_body.rb");
    assert_eq!(output, "Float\nInteger\n1\n1\n");
}

#[test]
fn a_replaced_top_level_constant_is_read_back() {
    let output = run_example("constants/replaced_top_level_constant_is_read_back.rb");
    assert_eq!(output, ":first\n:second\nfalse\n\"1\"\ntrue\n");
}

#[test]
fn test_define_method_top_level_block_reads_object_constants() {
    let output = run_example("constants/define_method_top_level_constant.rb");
    assert_eq!(output, "File\nFile\nFile\n");
}

#[test]
fn test_a_name_that_is_no_constant_raises_name_error_naming_it() {
    let output = run_example("constants/wrong_constant_names_raise_name_error_with_the_name.rb");
    assert_eq!(
        output,
        concat!(
            "[NameError, :\"Foo-bar\", \"wrong constant name Foo-bar\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, :\"Foo-bar\", \"wrong constant name Foo-bar\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, :\"Foo-bar\", \"wrong constant name Foo-bar\"]\n",
            "[NameError, \"foo\", \"wrong constant name foo\"]\n",
            "[NameError, \"Foo bar\", \"wrong constant name Foo bar\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, \"Foo bar\", \"wrong constant name Foo bar\"]\n",
            "[NameError, \"Foo bar\", \"wrong constant name Foo bar\"]\n",
            "[NameError, \"Foo bar\", \"wrong constant name Foo bar\"]\n",
            "[NameError, :\"String::Comparable\", \"wrong constant name String::Comparable\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, :foo, \"wrong constant name foo\"]\n",
            "[NameError, :foo, \"'foo' is not allowed as a constant variable name\"]\n",
            "[NameError, :foo, \"'foo' is not allowed as a class variable name\"]\n",
            "[NameError, \"foo\", \"'foo' is not allowed as an instance variable name\"]\n",
            "[NameError, nil, \"autoload must be constant name: Foo-bar\"]\n",
        )
    );
}

#[test]
fn test_a_name_starting_with_an_uppercase_letter_outside_ascii_is_a_constant() {
    let output =
        run_example("constants/constants_that_start_with_an_uppercase_letter_outside_ascii.rb");
    assert_eq!(
        output,
        concat!(
            ":omega\n",
            ":anger\n",
            ":sigma\n",
            ":sigma\n",
            "true\n",
            "\"constant\"\n",
            ":lower\n",
            "\"local-variable\"\n",
            "\"nothing_here.rb\"\n",
        )
    );
}

#[test]
fn test_a_constant_set_in_a_defined_method_records_the_file_the_block_was_written_in() {
    let output =
        run_example("constants/source_location_of_a_constant_set_in_a_defined_method/main.rb");
    assert_eq!(
        output,
        concat!(
            "[:SET_IN_BLOCK, \"definitions.rb\", 5]\n",
            "[:SET_IN_MACRO, \"definitions.rb\", 9]\n",
        )
    );
}

#[test]
fn test_include_reads_a_module_path_through_the_ancestors_of_each_namespace() {
    let output = run_example("constants/include_names_a_module_through_an_included_namespace.rb");
    assert_eq!(
        output,
        "[Markup::Parsers::Markup, Markup::Parsers::Helpers, Markup]\n"
    );
}

#[test]
fn deprecated_constants_warn_through_subclasses_bare_names_and_the_top_level() {
    let output =
        run_example("constants/deprecated_constants_warn_through_subclasses_and_bare_names.rb");
    assert_eq!(
        output,
        concat!(
            "[1, 1, 1, 1, 2, 1, 1]\n",
            "line 20: warning: constant Base::OLD is deprecated\n",
            "line 20: warning: constant Base::OLD is deprecated\n",
            "line 14: warning: constant Base::OLD is deprecated\n",
            "line 20: warning: constant ::TOP is deprecated\n",
            "line 22: warning: constant Base::OLD is deprecated\n",
            "line 22: warning: constant Base::OLD is deprecated\n",
        )
    );
}

#[test]
fn const_get_names_the_segment_it_could_not_resolve() {
    let output = run_example("constants/const_get_error_names.rb");
    assert_eq!(
        output,
        concat!(
            "[\"\", \"\", \"wrong constant name \"]\n",
            "[\"::\", \"::\", \"wrong constant name ::\"]\n",
            "[\"UnknownClass\", \"UnknownClass\", \"uninitialized constant UnknownClass\"]\n",
            "[\"UnknownClass::Ace\", \"UnknownClass\", \"uninitialized constant UnknownClass\"]\n",
            "[\"An invalid string\", \"An invalid string\", \"wrong constant name An invalid string\"]\n",
            "[\"InvalidClass\\n\", \"InvalidClass\\n\", \"wrong constant name InvalidClass\\n\"]\n",
            "[\"blargle\", \"blargle\", \"wrong constant name blargle\"]\n",
            "[\"Ace::gas\", \"Ace\", \"uninitialized constant Ace\"]\n",
            "[\"Object::Nope\", :Nope, \"uninitialized constant Nope\"]\n",
            "[\"::Nope\", :Nope, \"uninitialized constant Nope\"]\n",
            "[:Nope, :Nope, \"uninitialized constant Nope\"]\n",
            "[\"Object::gas\", \"gas\", \"wrong constant name gas\"]\n",
            "[\"Comparable::Nope\", :Nope, \"uninitialized constant Comparable::Nope\"]\n",
            "[\"Object::\", \"Object::\", \"wrong constant name Object::\"]\n",
            "[\"Object::::Comparable\", \"Object::::Comparable\", \"wrong constant name Object::::Comparable\"]\n",
            "[\"Comparable::Missing::gas\", \"Missing\", \"uninitialized constant Comparable::Missing\"]\n",
        )
    );
}

#[test]
fn test_constants_const_missing_from_extensions_and_rescue_execution() {
    let output = run_example("constants/const_missing_from_extensions_and_rescue.rb");
    assert_eq!(
        output,
        "ArgumentError\n:rescued\nArgumentError\n\"uninitialized constant #<Module:0x>::Other\"\n\"uninitialized constant #<Module:0x>::Other\"\n\"uninitialized constant #<Module:0x>::Other\"\n"
    );
}

#[test]
fn test_constants_module_keyword_ignores_inherited_constants_execution() {
    let output = run_example("constants/module_keyword_ignores_inherited_constants.rb");
    assert_eq!(
        output,
        "Module\n[:invert_transaction]\nfalse\nClass\n[:V5_1, :V5_2, :V6_0]\n"
    );
}

#[test]
fn test_constants_singleton_def_in_a_method_reads_lexical_constants_execution() {
    let output = run_example("constants/singleton_def_in_a_method_reads_lexical_constants.rb");
    assert_eq!(output, "[:title, :string]\n:string\n");
}

#[test]
fn a_class_body_finds_the_enclosing_modules_constant_before_a_superclass_autoload() {
    let output = run_example("constants/lexical_scope_before_superclass_constant.rb");
    assert_eq!(
        output,
        "[Shop::Command, Shop::Actions, Launcher]\n:from_the_enclosing_module\nfalse\nShop::Actions\n"
    );
}

#[test]
fn code_evaluated_in_a_block_binding_finds_the_constants_of_the_blocks_modules() {
    let output = run_example("constants/eval_in_a_block_binding_reads_the_blocks_modules.rb");
    assert_eq!(output, "[3, 3]\n");
}

#[test]
fn an_included_block_reads_its_own_modules_in_a_class_of_the_same_name() {
    let output = run_example(
        "constants/included_block_reads_its_own_modules_in_a_class_of_the_same_name.rb",
    );
    assert_eq!(output, "named by ActiveModel::Naming\n");
}

#[test]
fn a_class_opened_under_object_is_named_without_it() {
    let output = run_example("constants/class_opened_under_object_is_named_without_it.rb");
    assert_eq!(output, "\"Person\"\n\"Helpers\"\n\"Visitor\"\ntrue\n");
}

#[test]
fn rspec_is_undefined_until_it_is_required() {
    let output = run_example("constants/rspec_is_undefined_until_required.rb");
    assert_eq!(output, "nil\nnil\nnil\n");
}

#[test]
fn a_scoped_constant_read_is_kept_until_the_constant_its_privacy_or_the_ancestry_changes() {
    let output = run_example("constants/scoped_constant_reads_kept.rb");
    assert_eq!(
        output,
        concat!(
            "1\n1\n0\n10\n10\n",
            "2\n",
            "private constant Limits::HIDDEN referenced\n",
            "2\n",
            "3\n",
            "warning: constant Limits::OLD is deprecated\n",
            "3\n",
            "uninitialized constant Limits::ADDED\n",
            "4\n4\n",
            "5\n5\n5\n"
        )
    );
}
