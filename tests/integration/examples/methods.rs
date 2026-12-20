use super::run_example;

#[test]
fn test_methods_keyword_args_execution() {
    let expected = "Hello, Alice!\nHi, Bob!\nHey, Carol!\n";
    let output = run_example("methods/keyword_args/keyword_args.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_keyword_args_parens_execution() {
    let expected = "Hello, Alice!\nHi, Bob!\nHey, Carol!\n";
    let output = run_example("methods/keyword_args/keyword_args_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_keyword_args_class_execution() {
    let expected = "I'm Alice, age 0\nI'm Bob, age 30\n";
    let output = run_example("methods/keyword_args/class.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_keyword_args_class_parens_execution() {
    let expected = "I'm Alice, age 0\nI'm Bob, age 30\n";
    let output = run_example("methods/keyword_args/class_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_runtime_global_variables_execution() {
    let expected = "3\nhello\n";
    let output = run_example("runtime/global/variables.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_runtime_global_variables_parens_execution() {
    let expected = "3\nhello\n";
    let output = run_example("runtime/global/variables_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_default_params_method_execution() {
    let expected = "Hello, Alice\nHi, Bob\n";
    let output = run_example("methods/default_params/method.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_default_params_method_parens_execution() {
    let expected = "Hello, Alice\nHi, Bob\n";
    let output = run_example("methods/default_params/method_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn a_block_in_a_default_reads_the_parameters_as_bound() {
    let expected = "true\n[3, 3]\n:changed\n8\n";
    let output = run_example("methods/default_params/block_in_a_default.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_yield_qmark_call_execution() {
    let expected = "true\n";
    let output = run_example("methods/yield_qmark_call.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_splat_empty_call_execution() {
    let expected = "pong\n";
    let output = run_example("methods/splat_empty_call.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_callee_and_method_execution() {
    let expected = "[:plain, :plain]\n[:aliased, :plain]\n[:in_block, :in_block]\n:defined\n:from_send\nnil\nnil\nnil\nnil\nsuper-sub\n";
    let output = run_example("methods/callee_and_method.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_anonymous_block_parameter_execution() {
    let expected = "plain\nlabeled: value\n42\n";
    let output = run_example("methods/anonymous_block_parameter.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_singleton_keyword_method_names() {
    let expected = "Integer\nopened\nnot really\n42\nshoveled log\ntrue\nFloat\ntrue\n";
    let output = run_example("methods/singleton_keyword_method_names.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_singleton_keyword_method_names_no_parens() {
    let expected = "Integer\nopened\nnot really\n42\nshoveled log\ntrue\nFloat\ntrue\n";
    let output = run_example("methods/singleton_keyword_method_names_no_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_optional_before_required_binding_execution() {
    let expected = concat!(
        "<only\n",
        "[both\n",
        "(-)\n",
        "=-)\n",
        "{=}\n",
        "[1, 2, 3, 9]\n",
        "[1, 8, 3, 9]\n",
        "[1, 7, 8, 9]\n"
    );
    let output = run_example("methods/optional_before_required/binding.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_optional_before_required_binding_no_parens_execution() {
    let expected = concat!(
        "<only\n",
        "[both\n",
        "(-)\n",
        "=-)\n",
        "{=}\n",
        "[1, 2, 3, 9]\n",
        "[1, 8, 3, 9]\n",
        "[1, 7, 8, 9]\n"
    );
    let output = run_example("methods/optional_before_required/binding_no_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_scope_locals_stay_local_execution() {
    let expected = "inner\nouter\nouter\nouter\nclass body\nouter\n6\n";
    let output = run_example("methods/scope/locals_stay_local.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_scope_locals_stay_local_parens_execution() {
    let expected = "inner\nouter\nouter\nouter\nclass body\nouter\n6\n";
    let output = run_example("methods/scope/locals_stay_local_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_ruby2_keywords_flag_execution() {
    let expected = concat!(
        "2\n",
        "2\n",
        "undefined method 'missing' for class 'Forwarder'\n",
        "warned and carried on\n",
    );
    let output = run_example("methods/ruby2_keywords_flag.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_ruby2_keywords_flag_parens_execution() {
    let expected = concat!(
        "2\n",
        "2\n",
        "undefined method 'missing' for class 'Forwarder'\n",
        "warned and carried on\n",
    );
    let output = run_example("methods/ruby2_keywords_flag_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_argument_forwarding_execution() {
    let expected = "[1, 2, 3]\n[1, 2, 3]\n[1, 2]\n:done\n5\n";
    let output = run_example("methods/argument_forwarding.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_argument_forwarding_parens_execution() {
    let expected = "[1, 2, 3]\n[1, 2, 3]\n[1, 2]\n:done\n5\n";
    let output = run_example("methods/argument_forwarding_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_endless_definitions_execution() {
    let expected = "42\n0\n42\n3\n43\nnamed\n";
    let output = run_example("methods/endless_definitions.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_methods_endless_definitions_parens_execution() {
    let expected = "42\n0\n42\n3\n43\nnamed\n";
    let output = run_example("methods/endless_definitions_parens.rb");
    assert_eq!(output, expected);
}

/// The expected output of both `methods/argument_binding` variants, which
/// differ only in whether the calls are written with parentheses.
const ARGUMENT_BINDING_OUTPUT: &str = concat!(
    "[1, 9, [], 2]\n",
    "[1, 2, [], 3]\n",
    "[1, 2, [3], 4]\n",
    "[1, 2, [], 3, nil]\n",
    "[1, 2, [], 3, 4]\n",
    "[1, 2, [3], 4, 5]\n",
    "[1, 2, 3, 4]\n",
    "SyntaxError\n",
    "no implicit conversion of Object into Proc\n",
);

#[test]
fn test_methods_argument_binding_execution() {
    let output = run_example("methods/argument_binding.rb");
    assert_eq!(output, ARGUMENT_BINDING_OUTPUT);
}

#[test]
fn test_methods_argument_binding_no_parens_execution() {
    let output = run_example("methods/argument_binding_no_parens.rb");
    assert_eq!(output, ARGUMENT_BINDING_OUTPUT);
}

/// The expected output of both `methods/default_that_redefines` variants.
const DEFAULT_THAT_REDEFINES_OUTPUT: &str = "42\n1\n\"hello\"\n[true, true]\nfalse\n";

#[test]
fn test_methods_default_that_redefines_execution() {
    let output = run_example("methods/default_that_redefines.rb");
    assert_eq!(output, DEFAULT_THAT_REDEFINES_OUTPUT);
}

#[test]
fn test_methods_default_that_redefines_no_parens_execution() {
    let output = run_example("methods/default_that_redefines_no_parens.rb");
    assert_eq!(output, DEFAULT_THAT_REDEFINES_OUTPUT);
}

/// The expected output of both `methods/nested_definitions` variants.
const NESTED_DEFINITIONS_OUTPUT: &str = "true\ntrue\n:entry\ntrue\n:prepared\nfalse\n:configured\nfalse\n:labeled\nFrozenError\n\"wrong number of arguments (given 0, expected 1..2)\"\nnil\nSyntaxError\nfalse\n";

#[test]
fn test_methods_nested_definitions_execution() {
    let output = run_example("methods/nested_definitions.rb");
    assert_eq!(output, NESTED_DEFINITIONS_OUTPUT);
}

#[test]
fn test_methods_nested_definitions_no_parens_execution() {
    let output = run_example("methods/nested_definitions_no_parens.rb");
    assert_eq!(output, NESTED_DEFINITIONS_OUTPUT);
}

/// The expected output of both `methods/call_arguments` variants.
const CALL_ARGUMENTS_OUTPUT: &str = "\"can't convert Refuses to Array (Refuses#to_a gives Integer)\"\nDeclines\n{\"name\" => 1, size: 2}\n{a: 4, b: 2, c: 7}\n[1, {\"a\" => 1, b: 2}]\n{a: 1}\n\"no keywords accepted\"\n[nil]\n[1, 3]\nSyntaxError\n[1, 2]\n";

#[test]
fn test_methods_call_arguments_execution() {
    let output = run_example("methods/call_arguments.rb");
    assert_eq!(output, CALL_ARGUMENTS_OUTPUT);
}

#[test]
fn test_methods_call_arguments_no_parens_execution() {
    let output = run_example("methods/call_arguments_no_parens.rb");
    assert_eq!(output, CALL_ARGUMENTS_OUTPUT);
}

/// The expected output of both `methods/super_forms` variants.
const SUPER_FORMS_OUTPUT: &str = "[[10, 2, :added, 5], {flag: :off}]\n[[10, 3, 4, :added, 5], {flag: :on}]\n[:changed, :b]\n[[], {}]\n[3, 4]\n\"implicit argument passing of super from method defined by define_method() is not supported. Specify all arguments explicitly.\"\n[:missing, :frozen?]\n[:relabeled, :named]\n[:wrapped, :plain]\n42\n";

#[test]
fn test_methods_super_forms_execution() {
    let output = run_example("methods/super_forms.rb");
    assert_eq!(output, SUPER_FORMS_OUTPUT);
}

#[test]
fn test_methods_super_forms_no_parens_execution() {
    let output = run_example("methods/super_forms_no_parens.rb");
    assert_eq!(output, SUPER_FORMS_OUTPUT);
}

const BARE_NAMES_OVER_KERNEL: &str = concat!(
    "report \n",
    "\"report \"\n",
    "\"wrong number of arguments (given 0, expected 1)\"\n",
);

#[test]
fn test_methods_bare_names_over_kernel_execution() {
    let output = run_example("methods/bare_names_over_kernel.rb");
    assert_eq!(output, BARE_NAMES_OVER_KERNEL);
}

#[test]
fn test_methods_bare_names_over_kernel_no_parens_execution() {
    let output = run_example("methods/bare_names_over_kernel_no_parens.rb");
    assert_eq!(output, BARE_NAMES_OVER_KERNEL);
}

const PRIVATE_TOP_LEVEL_METHODS: &str = concat!(
    "\"private method 'helper' called for an instance of Object\"\n",
    "\"private method 'helper' called for an instance of String\"\n",
    "\"private method 'helper' called for an instance of Integer\"\n",
    "\"private method 'helper' called for an instance of Array\"\n",
    "\"private method 'helper' called for nil\"\n",
    "\"private method 'helper' called for true\"\n",
    "\"private method 'helper' called for an instance of Symbol\"\n",
    "\"private method 'helper' called for an instance of Float\"\n",
    "\"private method 'helper' called for an instance of Hash\"\n",
    ":top\n",
    "[false, true]\n",
    "NoMethodError\n",
    ":top_level_mkdir\n",
    "0\n",
    "0\n",
    "true\n",
);

#[test]
fn test_methods_private_top_level_methods_execution() {
    let output = run_example("methods/private_top_level_methods.rb");
    assert_eq!(output, PRIVATE_TOP_LEVEL_METHODS);
}

#[test]
fn test_methods_private_top_level_methods_no_parens_execution() {
    let output = run_example("methods/private_top_level_methods_no_parens.rb");
    assert_eq!(output, PRIVATE_TOP_LEVEL_METHODS);
}

const YIELD_IN_METHOD_CLAUSES: &str = concat!(
    "\"recovered from first try\"\n",
    "ran in ensure\n",
    ":body\n",
    "\"answered from else\"\n",
);

#[test]
fn test_methods_yield_in_method_clauses_execution() {
    let output = run_example("methods/yield_in_method_clauses.rb");
    assert_eq!(output, YIELD_IN_METHOD_CLAUSES);
}

#[test]
fn test_methods_yield_in_method_clauses_no_parens_execution() {
    let output = run_example("methods/yield_in_method_clauses_no_parens.rb");
    assert_eq!(output, YIELD_IN_METHOD_CLAUSES);
}

const KEYWORD_METHOD_NAMES_OUTPUT: &str = concat!(
    "[\"in\", \"then\", \"do\", \"redo\", \"retry\"]\n",
    "[\"and\", \"or\", \"not\", \"unless\"]\n",
    "true\n",
    "false\n",
    "false\n",
);

#[test]
fn test_methods_keyword_method_names_execution() {
    let output = run_example("methods/keyword_method_names.rb");
    assert_eq!(output, KEYWORD_METHOD_NAMES_OUTPUT);
}

#[test]
fn test_methods_keyword_method_names_no_parens_execution() {
    let output = run_example("methods/keyword_method_names_no_parens.rb");
    assert_eq!(output, KEYWORD_METHOD_NAMES_OUTPUT);
}

const ASSIGNMENT_AND_CONDITIONS_OUTPUT: &str = concat!(
    "{hits: 0}\n",
    "10\n",
    "\"ADA\"\n",
    "\"unknown\"\n",
    ":ok\n",
    "[42, true]\n",
    "[:small, :large]\n",
    ":second\n",
);

#[test]
fn test_methods_assignment_and_conditions_execution() {
    let output = run_example("methods/assignment_and_conditions.rb");
    assert_eq!(output, ASSIGNMENT_AND_CONDITIONS_OUTPUT);
}

#[test]
fn test_methods_assignment_and_conditions_no_parens_execution() {
    let output = run_example("methods/assignment_and_conditions_no_parens.rb");
    assert_eq!(output, ASSIGNMENT_AND_CONDITIONS_OUTPUT);
}

/// The expected output of both `methods/top_level_self_and_calls` variants.
const TOP_LEVEL_SELF_AND_CALLS_OUTPUT: &str = concat!(
    "main\n",
    "main\n",
    "main\n",
    "main\n",
    "Caller\n",
    "\"local\"\n",
    ":method\n",
    "undefined method 'count' for main\n",
    "\"007\"\n",
    "5\n",
);

#[test]
fn test_methods_top_level_self_and_calls_execution() {
    let output = run_example("methods/top_level_self_and_calls.rb");
    assert_eq!(output, TOP_LEVEL_SELF_AND_CALLS_OUTPUT);
}

#[test]
fn test_methods_top_level_self_and_calls_no_parens_execution() {
    let output = run_example("methods/top_level_self_and_calls_no_parens.rb");
    assert_eq!(output, TOP_LEVEL_SELF_AND_CALLS_OUTPUT);
}

/// The expected output of both `methods/main_private_methods` variants.
const MAIN_PRIVATE_METHODS: &str = concat!(
    "[:define_method, :include, :private, :public, :ruby2_keywords, :using]\n",
    "[:inspect, :to_s]\n",
    "[:define_method, :include, :private, :public, :ruby2_keywords, :using]\n",
    "[false, true]\n",
    ":hello\n",
    "false\n",
    "true\n",
    "[true, :loud]\n",
    "\"QUIET\"\n",
    "\"private method 'define_method' called for main\"\n",
);

#[test]
fn test_methods_main_private_methods_execution() {
    let output = run_example("methods/main_private_methods.rb");
    assert_eq!(output, MAIN_PRIVATE_METHODS);
}

#[test]
fn test_methods_main_private_methods_no_parens_execution() {
    let output = run_example("methods/main_private_methods_no_parens.rb");
    assert_eq!(output, MAIN_PRIVATE_METHODS);
}

/// The expected output of both `methods/alias_of_a_setter` variants.
const ALIAS_OF_A_SETTER: &str = concat!("\"02:00\"\n", "\"03:00\"\n", ":set_window\n",);

#[test]
fn test_methods_alias_of_a_setter_execution() {
    let output = run_example("methods/alias_of_a_setter.rb");
    assert_eq!(output, ALIAS_OF_A_SETTER);
}

#[test]
fn test_methods_alias_of_a_setter_no_parens_execution() {
    let output = run_example("methods/alias_of_a_setter_no_parens.rb");
    assert_eq!(output, ALIAS_OF_A_SETTER);
}

/// The expected output of both `methods/forms_gems_write` variants.
const FORMS_GEMS_WRITE: &str = concat!(
    "[\"sku\", \"sku: not found\"]\n",
    "\"4kg to north\"\n",
    "[OvernightShipment, ExpressShipment, 2]\n",
    "true\n",
    "[[1, 2], {}, :signed]\n",
    "[[3], {late: true}, nil]\n",
    "[5, 9]\n",
);

#[test]
fn test_methods_forms_gems_write_execution() {
    let output = run_example("methods/forms_gems_write.rb");
    assert_eq!(output, FORMS_GEMS_WRITE);
}

#[test]
fn test_methods_forms_gems_write_no_parens_execution() {
    let output = run_example("methods/forms_gems_write_no_parens.rb");
    assert_eq!(output, FORMS_GEMS_WRITE);
}

/// The expected output of both `methods/warn_parameters` variants.
const WARN_PARAMETERS_OUTPUT: &str = "[[:rest, :msgs], [:key, :uplevel], [:key, :category]]\n\"expected true or false as exception: nil\"\n\"expected true or false as exception: 0\"\n\"expected true or false as close_others: 1\"\n\"expected true or false as nochdir: \\\"true\\\"\"\n\"expected true or false as noclose: \\\"x\\\"\"\n";

#[test]
fn test_methods_warn_parameters_execution() {
    let output = run_example("methods/warn_parameters.rb");
    assert_eq!(output, WARN_PARAMETERS_OUTPUT);
}

#[test]
fn test_methods_warn_parameters_no_parens_execution() {
    let output = run_example("methods/warn_parameters_no_parens.rb");
    assert_eq!(output, WARN_PARAMETERS_OUTPUT);
}

#[test]
fn test_alias_accepts_keyword_method_names() {
    let expected = "ready and paid\nready or paid\nready unless paid\nready and paid\n";
    let output = run_example("methods/alias_keyword_names.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_bare_names_reach_method_missing() {
    let expected =
        "predicate valid\npredicate paid\npredicate within [3]\npredicate empty\nNameError\n";
    let output = run_example("methods/method_missing_for_bare_names.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_method_missing_frames_name_the_file_method_missing_is_written_in() {
    let expected = "method_missing_bare_runner.rb:5:in 'BarePredicates#method_missing'\n\
                    method_missing_bare_backtrace.rb:6:in 'Checker#check'\n\
                    method_missing_bare_backtrace.rb:10:in '<main>'\n\
                    method_missing_bare_runner.rb:5:in 'BarePredicates#method_missing'\n\
                    method_missing_bare_backtrace.rb:18:in 'ExplicitChecker#check'\n";
    let output = run_example("methods/method_missing_bare_backtrace.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_method_missing_super_words_the_receiver_as_ruby_does() {
    let expected = "undefined method 'shipped' for an instance of Forwarder\n\
                    undefined method 'shipped' for #<Forwarder:0x>\n";
    let output = run_example("methods/method_missing_super_wording.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_native_methods_report_the_signatures_mri_gives_them() {
    let expected = "[[:rest]]\n-1\n[[:rest]]\n-1\n[[:req]]\n1\n-1\n0\n2\n";
    let output = run_example("methods/native_method_signatures.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_a_method_object_a_statement_answers_is_not_called() {
    let expected = ":done\n:done\n:done\nhello\na Method held in a local is not called\n";
    let output = run_example("methods/discarded_method_object.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_a_bound_kernel_method_inside_a_rescue_finds_the_method() {
    let expected = "-2\n-2\nnil\n";
    let output = run_example("methods/bound_call_inside_rescue.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_a_default_value_reaches_the_block_the_method_was_called_with() {
    let expected = "[3, 5, 7]\n[1, 2, 3]\n:from_the_block\n:passed\ntrue\nfalse\n";
    let output = run_example("methods/yield_in_default_value.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_a_method_called_on_include_s_answer_reads_as_an_expression() {
    let output = run_example("methods/include_call_chain.rb");
    assert_eq!(output, "[:included, 2, 2]\n");
}

#[test]
fn test_a_trap_runs_for_a_signal_the_process_sends_itself() {
    let output = run_example("methods/trap_own_signal.rb");
    assert_eq!(output, "[:interrupted]\n");
}

#[test]
fn test_io_select_waits_for_a_pipe_another_process_writes() {
    let output = run_example("io/select_waits_for_another_process.rb");
    assert_eq!(output, "true\n[\"worker 1\", \"worker 0\"]\n");
}

#[test]
fn test_io_read_with_a_length_waits_for_every_byte_a_pipe_will_send() {
    let output = run_example("io/read_length_waits_for_every_byte.rb");
    assert_eq!(output, "[100000, 30000, 40000, nil]\n");
}

#[test]
fn test_undef_method_removes_every_method_a_class_inherits_from_object() {
    let output = run_example("methods/undef_inherited_core_methods.rb");
    assert_eq!(
        output,
        "[:__id__, :__send__, :class, :object_id, :respond_to?]\n"
    );
}

#[test]
fn test_a_module_answers_respond_to_without_its_own_instance_respond_to_missing() {
    let output = run_example("methods/module_respond_to_missing_is_for_instances.rb");
    assert_eq!(output, "false\nfalse\nfalse\ntrue\ntrue\nfalse\n");
}

#[test]
fn test_an_assignment_to_a_class_or_module_attribute_needs_a_class_level_writer() {
    let output = run_example("methods/setter_on_a_class_needs_a_class_method.rb");
    assert_eq!(
        output,
        "undefined method 'level=' for module Settings\n\
         undefined method 'size=' for class Widget\n\
         undefined method 'color=' for class Widget\n\
         []\n"
    );
}

#[test]
fn test_stderr_accepts_an_object_that_answers_write_through_method_missing() {
    let output = run_example("io/stderr_wrapper_answers_write_through_method_missing.rb");
    assert_eq!(
        output,
        "written through the wrapper\n$stderr must have write method, #<Class:0x> given\n"
    );
}

#[test]
fn test_a_class_hands_out_kernel_functions_as_methods() {
    let output = run_example("methods/kernel_function_method_on_a_class.rb");
    assert_eq!(
        output,
        "[:puts, Kernel]\ncalled through String\nKernel\nKernel\n:puts\nNameError\n"
    );
}

#[test]
fn test_a_call_of_an_undefined_name_reaches_method_missing() {
    let output = run_example("methods/undefined_names_reach_method_missing.rb");
    assert_eq!(
        output,
        "[:missing, :<=>, 1]\n[:missing, :==, 2]\n[:missing, :<=>, 3]\n[:missing, :<, 4]\n\
         \"custom match\"\nNoMethodError\n[:missing, :inspect]\n\
         \"undefined method 'hash' for an instance of Plain\"\n[:missing, :<, 5]\n"
    );
}

#[test]
fn test_a_binary_ampersand_at_the_end_of_a_line_continues_the_expression() {
    let output = run_example("parser/trailing_binary_ampersand.rb");
    assert_eq!(output, "2\n[2]\n7\n2\n");
}

#[test]
fn test_an_attribute_list_ends_at_the_newline_before_an_if() {
    let output = run_example("parser/attr_list_ends_at_newline.rb");
    assert_eq!(output, "[:backtrace, :cause, :cause=]\n");
}

#[test]
fn test_assignments_after_return_and_while_and_operands_after_end_and_lambda() {
    let output = run_example("parser/assignment_and_operand_positions.rb");
    assert_eq!(
        output,
        ":returned\n2\n[Proc, Proc]\n[:from_if, :from_or]\n:none\n"
    );
}

#[test]
fn test_class_new_taken_as_a_method_object_constructs_past_an_overriding_new() {
    let output = run_example("methods/class_new_as_a_method_object.rb");
    assert_eq!(output, "Guard\n0\nThread::Mutex\nPlain\n");
}

#[test]
fn test_a_rescue_naming_a_class_constant_asks_the_module_it_holds() {
    let output = run_example("rescue/module_case_equality_through_class_constant.rb");
    assert_eq!(output, "Catching\n[:caught, \"deep\"]\n");
}

#[test]
fn test_super_in_a_define_method_body_starts_past_the_class_it_was_defined_on() {
    let output = run_example("methods/define_method_super_from_a_subclass.rb");
    assert_eq!(
        output,
        "[:group, :from_module]\n[:group, :from_module]\nGroup\n"
    );
}

#[test]
fn test_super_in_a_block_starts_past_the_class_its_method_was_defined_on() {
    let output = run_example("methods/super_in_a_block_of_a_class_named_later.rb");
    assert_eq!(output, ":from_module\n");
}

#[test]
fn test_include_inside_an_instance_method_calls_the_object_s_own_include() {
    let output = run_example("methods/include_inside_an_instance_method.rb");
    assert_eq!(
        output,
        "[[Comparable, []], [Enumerable, [:tagged]]]\nfalse\n"
    );
}

#[test]
fn test_array_difference_matches_structs_by_eql() {
    let output = run_example("array_methods/difference_of_structs.rb");
    assert_eq!(output, "true\ntrue\ntrue\n0\n1\ntrue\n");
}

#[test]
fn test_object_eql_is_identity_and_array_difference_uses_it() {
    let output = run_example("methods/eql_and_array_difference.rb");
    assert_eq!(
        output,
        "true\nfalse\n[1, 3]\ntrue\n[#<struct Point x=3, y=4>]\ntrue\n"
    );
}

#[test]
fn test_a_def_in_a_block_instance_exec_runs_from_a_block_lands_on_the_receiver() {
    let output = run_example("methods/def_in_instance_exec_from_a_block.rb");
    assert_eq!(
        output,
        "[[:initialize], [:total], [], Group]\n[:initialize]\n"
    );
}

#[test]
fn test_a_keyword_value_may_stand_on_the_line_after_its_label() {
    let output = run_example("methods/keyword_args/value_on_the_next_line.rb");
    assert_eq!(
        output,
        "[:level, [:fatal, :warn], :info]\n[:mode, :plain, 1]\n[:short, :held, 2]\n{level: 2}\n{level: 1}\n"
    );
}

#[test]
fn test_an_evaluated_def_in_a_top_level_instance_exec_lands_on_the_receiver() {
    let output = run_example("methods/instance_exec_definee/top_level.rb");
    assert_eq!(output, "[:balance]\nfalse\n[:balance]\ntrue\n");
}

#[test]
fn test_parse_answers_a_node_for_each_kind_of_statement_and_expression() {
    let output = run_example("parser/node_shapes.rb");
    assert_eq!(
        output,
        concat!(
            "{\"type\" => \"InterpolatedString\"}\n",
            "{\"type\" => \"Unknown\"}\n",
            "{\"type\" => \"While\", \"condition\" => {\"type\" => \"Identifier\", \"name\" => \"x\"}, \"body\" => [{\"type\" => \"Identifier\", \"name\" => \"y\"}]}\n",
            "{\"type\" => \"For\", \"variable\" => \"i\", \"iterable\" => {\"type\" => \"Identifier\", \"name\" => \"list\"}, \"body\" => [{\"type\" => \"Identifier\", \"name\" => \"i\"}]}\n",
            "{\"type\" => \"Raise\", \"exception\" => {\"type\" => \"Identifier\", \"name\" => \"Error\"}}\n",
            "[{\"type\" => \"Continue\"}, {\"type\" => \"Break\"}]\n",
            "{\"type\" => \"Index\", \"array\" => {\"type\" => \"Identifier\", \"name\" => \"list\"}, \"index\" => {\"type\" => \"IntLiteral\", \"value\" => 0}}\n",
            "{\"type\" => \"UnaryOp\", \"op\" => \"-\", \"operand\" => {\"type\" => \"Identifier\", \"name\" => \"x\"}}\n",
            "{\"type\" => \"UnaryOp\", \"op\" => \"!\", \"operand\" => {\"type\" => \"Identifier\", \"name\" => \"x\"}}\n"
        )
    );
}

#[test]
fn test_kernel_methods_answer_bare_at_the_top_level() {
    let output = run_example("methods/bare_kernel_methods.rb");
    assert_eq!(
        output,
        "main\nfalse\ntrue\ntrue\n[]\ntrue\nmain1[1, :a]nil\n\"text\"\n"
    );
}

#[test]
fn an_equality_method_reaching_basic_object_through_super_compares_identity() {
    let expected = "true\ntrue\nfalse\ntrue\ntrue\n";
    let output = run_example("methods/equality_super_to_basic_object.rb");
    assert_eq!(output, expected);
}

#[test]
fn a_class_method_reaches_a_module_extended_by_a_call_through_super() {
    let output = run_example("methods/super_from_singleton_to_extended_module.rb");
    assert_eq!(output, "SHIPPING PALLET\nSHIPPING CRATE\n");
}

#[test]
fn ruby2_keywords_pass_through_new_and_send_with_a_block() {
    let output = run_example("methods/ruby2_keywords_through_new.rb");
    assert_eq!(output, "true\nfalse\nfalse\n");
}

#[test]
fn an_implicit_super_in_a_yielded_block_passes_its_own_methods_arguments() {
    let output = run_example("methods/zsuper_in_block_yielded_by_another_method.rb");
    assert_eq!(output, "fragile: crate\nrush: 3 fragile: crate\n");
}

#[test]
fn an_undefined_equality_operator_reaches_method_missing() {
    let output = run_example("methods/undef_equality_reaches_method_missing.rb");
    assert_eq!(output, "true\ntrue\nfalse\nfalse\ntrue\n");
}

#[test]
fn a_method_missing_mixed_into_object_leaves_kernel_methods_to_kernel() {
    let output = run_example("methods/native_methods_before_method_missing_on_object.rb");
    assert_eq!(
        output,
        "true\ntrue\ntrue\n\"fallback be_shipped\"\nundefined method 'unknown_label' for an instance of Object\n"
    );
}

#[test]
fn a_module_prepended_to_a_singleton_class_wraps_the_class_method() {
    let output = run_example("methods/prepend_to_singleton_class_wraps_class_method.rb");
    assert_eq!(
        output,
        "labeled shipment of 12\n[Labeled, #<Class:Shipment>]\n"
    );
}

#[test]
fn respond_to_missing_reaches_kernels_through_super_for_every_kind_of_object() {
    let output = run_example("methods/respond_to_missing_super_reaches_kernel.rb");
    assert_eq!(output, "true\nfalse\nfalse\nfalse\ntrue\n");
}

#[test]
fn super_in_an_initialize_a_module_subclass_mixes_in_reaches_the_next_one() {
    let output = run_example("methods/super_in_initialize_of_a_module_subclass.rb");
    assert_eq!(output, "double ledger\nComparable\ntrue\n");
}

#[test]
fn a_module_subclass_instance_is_a_kind_of_the_modules_its_class_includes() {
    let output = run_example("methods/module_subclass_instance_is_a_its_modules.rb");
    assert_eq!(output, "true\ntrue\ntrue\ntrue\n\"doubling\"\n");
}

#[test]
fn a_module_subclass_instance_calls_its_own_methods_by_bare_name() {
    let output = run_example("methods/module_subclass_instance_calls_its_own_methods.rb");
    assert_eq!(
        output,
        "module double, null false\nmodule double, null false\n"
    );
}

#[test]
fn super_from_a_module_subclass_method_reaches_kernels() {
    let output = run_example("methods/super_from_module_subclass_reaches_kernel.rb");
    assert_eq!(output, "true\ntrue\nfalse\n");
}

#[test]
fn def_on_a_method_name_defines_on_the_object_the_method_answers() {
    let output = run_example("methods/def_on_a_method_call_result.rb");
    assert_eq!(output, "crate\ntrue\nfalse\n");
}

#[test]
fn def_on_a_parenthesized_constant_path_defines_on_that_module() {
    let output = run_example("methods/def_on_a_parenthesized_constant_path.rb");
    assert_eq!(output, "\"host\"\n[:label]\nfalse\n");
}

#[test]
fn a_basic_object_subclass_forwards_with_send_to_methods_a_module_defined() {
    let output = run_example("methods/send_from_basic_object_method_missing.rb");
    assert_eq!(output, "[\"and_return [:result]\"]\n");
}

#[test]
fn super_from_method_missing_in_a_module_subclass_instance_reaches_the_module_before_it() {
    let output = run_example("methods/method_missing_super_in_a_module_subclass_instance.rb");
    assert_eq!(
        output,
        "12\nundefined method 'crate_count' for module #<ModuleDouble:0x>\n"
    );
}

#[test]
fn a_module_subclass_instance_with_a_singleton_method_still_finds_its_modules_first() {
    let output =
        run_example("methods/module_subclass_instance_with_singleton_method_keeps_its_modules.rb");
    assert_eq!(
        output,
        ":tracking\n12\n:tracking\nTracking\nModuleDouble\n[ModuleDouble, Tracking]\n"
    );
}

#[test]
fn an_anonymous_module_from_a_module_subclass_is_inspected_with_that_subclass() {
    let output = run_example("methods/module_subclass_instance_inspect.rb");
    assert_eq!(
        output,
        "#<ModuleDouble:0x>\nundefined method 'crate_count' for module #<ModuleDouble:0x>\n"
    );
}

#[test]
fn super_from_a_module_prepended_to_an_objects_singleton_class_reaches_its_singleton_method() {
    let output =
        run_example("methods/super_from_module_prepended_to_an_objects_singleton_class.rb");
    assert_eq!(
        output,
        ":original_prepended\n[\"Suffixing\", \"#<Class:#<Object:0x>>\"]\n"
    );
}

#[test]
fn a_module_subclass_instance_compares_with_the_equality_its_module_writes() {
    let output = run_example("methods/module_subclass_instance_equality_from_a_module.rb");
    assert_eq!(output, "true\ntrue\nfalse\ntrue\n");
}

#[test]
fn public_on_a_singleton_class_names_a_method_the_core_class_writes() {
    let output = run_example("methods/public_on_a_singleton_class_for_a_native_method.rb");
    assert_eq!(output, "3\ntrue\n\"CRATE\"\n");
}

#[test]
fn inspect_asks_a_respond_to_the_program_wrote_about_instance_variables_to_inspect() {
    let output = run_example("methods/inspect_asks_a_program_respond_to.rb");
    assert_eq!(
        output,
        "asked :instance_variables_to_inspect, true\n#<Crate:0x @label=\"fragile\", @weight=12>\n"
    );
}

#[test]
fn undef_on_the_singleton_class_of_a_module_copy_removes_the_method_from_the_copy() {
    let output = run_example("methods/undef_on_the_singleton_class_of_a_module_copy.rb");
    assert_eq!(
        output,
        concat!(
            ":configured\nfalse\n:configured\n\"#<Class:#<Module:0x>>\"\n",
            "\"#<Module:0x>\"\nfalse\n:ledger\n",
            "\"#<Class:#<Module:0x>>\"\nfalse\n:journal\n"
        )
    );
}

#[test]
fn a_singleton_class_hands_back_kernels_methods_from_instance_method() {
    let output = run_example("methods/instance_method_of_kernel_on_a_singleton_class.rb");
    assert_eq!(output, "Kernel\nKernel\nKernel\nKernel\n");
}

#[test]
fn visibility_given_to_a_method_kernel_answers_natively_holds_for_calls_and_respond_to() {
    let output = run_example("methods/private_on_a_singleton_class_for_a_kernel_method.rb");
    assert_eq!(
        output,
        concat!(
            "false\nprivate method 'frozen?' called for #<Object:0x>\nfalse\n",
            "true\nprotected method 'hash' called for an instance of Ledger\nfalse\n"
        )
    );
}

#[test]
fn a_class_has_kernels_functions_as_private_methods() {
    let output = run_example("methods/kernel_private_methods_on_a_class.rb");
    assert_eq!(
        output,
        "at_exit false true true\ntrap false true true\nexit! false true true\n"
    );
}

#[test]
fn a_protected_class_method_is_callable_from_a_class_method_of_a_subclass() {
    let output = run_example("methods/protected_singleton_method_between_subclasses.rb");
    assert_eq!(
        output,
        "\"Reports handles invoices\"\n\"protected method 'describe' called for class Reports\"\n"
    );
}

#[test]
fn public_send_reaches_a_module_function_on_its_module() {
    let output = run_example("methods/public_send_module_function.rb");
    assert_eq!(output, "true\nfalse\ntrue\n");
}

#[test]
fn public_send_of_a_private_method_reaches_method_missing() {
    let output = run_example("methods/public_send_of_a_private_method_reaches_method_missing.rb");
    assert_eq!(
        output,
        "test answered by method_missing with [1]\nputs answered by method_missing with [\"hello\"]\n3 items\nprivate method 'secret' called for an instance of Plain\n"
    );
}

#[test]
fn a_string_io_in_utf16_reads_lines_and_positions_in_bytes() {
    let output = run_example("io/string_io_utf16_lines.rb");
    assert_eq!(
        output,
        "3\n#<Encoding:BINARY (ASCII-8BIT)>\n9\n#<Encoding:UTF-16BE>\n\"<\\x00?\\x00x\\x00?\\x00>\"\n10\n#<Encoding:UTF-16BE>\ntrue\n\"<?x?>\"\n"
    );
}

#[test]
fn a_unary_operator_opens_an_argument_written_without_parentheses() {
    let output = run_example("parser/unary_operator_starts_a_bare_argument.rb");
    assert_eq!(output, "false\n-6\n-5\n:negated\n-6\n");
}

#[test]
fn adjacent_literals_holding_bytes_join_across_a_line_continuation() {
    let output = run_example("parser/adjacent_strings_across_a_line_continuation.rb");
    assert_eq!(
        output,
        "6\nfalse\n\"plain\"\n[\"first second\", 3]\n[\"ab\", \"cd\"]\n[195, 169, 255, 195, 188]\n#<Encoding:UTF-8>\ntrue\n#<Encoding:UTF-8>\n[88, 194, 170, 206, 176]\n3\n\"Xaΰ\"\n"
    );
}

#[test]
fn not_reads_everything_before_an_and_or_an_or() {
    let output = run_example("parser/elsif_with_not_and_or.rb");
    assert_eq!(
        output,
        ":not_a_string_or_flagged\n:plain\n:not_a_string_or_flagged\ntrue\nfalse\nfalse\ntrue\nfalse\nfalse\n\"false\"\n"
    );
}

#[test]
fn a_forked_child_runs_the_at_exit_handlers_it_inherited() {
    let output = run_example("io/forked_child_runs_the_at_exit_handlers.rb");
    assert_eq!(output, "0\n0\n");
}

#[test]
fn a_call_written_through_self_reaches_private_methods_and_kernel_functions() {
    let output = run_example("methods/private_methods_called_through_self.rb");
    assert_eq!(
        output,
        concat!(
            "class body\n",
            "module body\n",
            "inside 007\n",
            "[:route]\n",
            "[:deliver]\n",
            "private method 'new' called for class Courier\n",
            "private method 'puts' called for an instance of Object\n",
        )
    );
}

#[test]
fn an_empty_method_reopened_onto_a_core_class_replaces_the_native_one() {
    let output = run_example("methods/empty_redefinition_of_core_method.rb");
    assert_eq!(output, "nil\nnil\nnil\n");
}

#[test]
fn def_self_inside_a_block_in_an_instance_method_defines_on_that_instance() {
    let output = run_example("methods/singleton_def_inside_a_block_in_a_method.rb");
    assert_eq!(output, "[:helper, 1]\ntrue\n[:helper]\nfalse\n");
}

#[test]
fn public_on_a_singleton_class_reaches_a_private_method_from_a_class_or_its_module() {
    let output =
        run_example("methods/public_on_a_singleton_class_for_an_inherited_private_method.rb");
    assert_eq!(output, "\"https\"\nNoMethodError\n\"ws\"\n");
}

#[test]
fn super_from_an_extended_module_reaches_a_singleton_method_of_the_superclass() {
    let output =
        run_example("methods/super_from_an_extended_module_reaches_the_superclass_singleton.rb");
    assert_eq!(
        output,
        "wrapped named 1\nwrapped self 2\nwrapped opened 3\nwrapped named 4\n"
    );
}

#[test]
fn a_class_including_a_module_with_its_own_new_still_instantiates_with_class_new() {
    let output =
        run_example("methods/class_including_a_module_with_its_own_new_still_instantiates.rb");
    assert_eq!(
        output,
        "\"NumberPart(1)\"\n\"TextPart(one)\"\n\"NumberPart(2)\"\ntrue\n"
    );
}

#[test]
fn an_alias_in_a_class_with_a_prepended_module_names_the_class_method_and_recurses_through_the_module()
 {
    let output = run_example("methods/alias_in_a_class_with_a_prepended_module.rb");
    assert_eq!(output, "Request\nSystemStackError\n");
}

#[test]
fn a_method_object_matches_in_a_case_by_calling_itself() {
    let output = run_example("methods/method_case_equality.rb");
    assert_eq!(
        output,
        "true\nfalse\n:matched\n:missed\ntrue\nArgumentError\n"
    );
}

#[test]
fn a_class_calls_a_protected_class_method_on_a_subclass() {
    let output = run_example("methods/protected_singleton_method_called_on_a_subclass.rb");
    assert_eq!(
        output,
        "[:load]\n[:load]\n\"protected method 'store_hook' called for class Child\"\n"
    );
}

#[test]
fn singleton_method_super_reaches_the_class_method() {
    let output = run_example("methods/singleton_method_super_reaches_the_class_method.rb");
    assert_eq!(output, "3\n5\n5\n");
}

#[test]
fn super_in_a_block_of_an_extended_class_method() {
    let output = run_example("methods/super_in_a_block_of_an_extended_class_method.rb");
    assert_eq!(output, "\"base [1, 2] block\"\n\"base [3] nested\"\n");
}

#[test]
fn super_without_a_block_from_a_subclass_extended_method() {
    let output = run_example("methods/super_without_a_block_from_a_subclass_extended_method.rb");
    assert_eq!(output, "\"base [3]\"\n");
}

#[test]
fn methods_from_blocks_bind_keyword_defaults() {
    let output = run_example("methods/methods_from_blocks_bind_keyword_defaults.rb");
    assert_eq!(
        output,
        concat!(
            ":replaced\n",
            "1\n",
            "4\n",
            ":done\n",
            ":deprecated\n",
            "[1, :second, nil]\n",
            "[1, 2, 3]\n",
            "[1, 2, nil]\n",
            "[0, [], 9, \"default\", {}]\n",
            "[1, [2], 3, \"default\", {other: 4}]\n",
        )
    );
}

#[test]
fn test_methods_alias_unary_operators_execution() {
    let output = run_example("methods/alias_unary_operators.rb");
    assert_eq!(output, "\"-120\"\n\"45\"\n:flipped\n:flipped\n:-@\n:~\n");
}

#[test]
fn test_methods_super_then_a_call_execution() {
    let output = run_example("methods/super_then_a_call.rb");
    assert_eq!(output, "{paid: 1}\n{paid: 1}\nnil\nnil\n");
}

#[test]
fn test_methods_anonymous_parameters_ending_a_line_execution() {
    let output = run_example("methods/anonymous_parameters_ending_a_line.rb");
    assert_eq!(
        output,
        "[\"users\", true]\n:id\n:id\n:name\n[[:req, :name], [:key, :temporary], [:keyrest, :**]]\n"
    );
}

#[test]
fn test_methods_extend_after_a_singleton_prepend_execution() {
    let output = run_example("methods/extend_after_a_singleton_prepend.rb");
    assert_eq!(
        output,
        "Tracking#inherited User\nNaming#inherited User\nTracking\n"
    );
}

#[test]
fn test_methods_keyword_values_before_the_block_argument_execution() {
    let output = run_example("methods/keyword_values_before_the_block_argument.rb");
    assert_eq!(
        output,
        "{sql: \"SELECT 1\", month: \"2026-11\"}\n\"2026-11\"\n:no_block\n"
    );
}

#[test]
fn test_methods_method_named_like_a_constant_execution() {
    let output = run_example("methods/method_named_like_a_constant.rb");
    assert_eq!(
        output,
        "true\n\"parsed entry\"\nNameError\n\"parsed line\"\n:journal\n:journal\n[:method, [1]]\n"
    );
}

#[test]
fn test_methods_pseudo_variable_method_names_execution() {
    let output = run_example("methods/pseudo_variable_method_names.rb");
    assert_eq!(
        output,
        concat!(
            "[:line, 3]\n[:file, \"a.rb\"]\n[:encoding, \"UTF-8\"]\n",
            "[:__ENCODING__, :__FILE__, :__LINE__]\n21\n{__LINE__: 1, __FILE__: 2}\n:__ENCODING__\n",
        )
    );
}

#[test]
fn test_singleton_index_method_answers_a_subscript() {
    let output = run_example("methods/singleton_index_method.rb");
    assert_eq!(output, "{\"stub\" => \"a\"}\n{\"stub\" => \"a\"}\n{}\n");
}

#[test]
fn test_public_new_on_a_singleton_class_records_nothing() {
    let output = run_example("methods/public_new_on_singleton_records_nothing.rb");
    assert_eq!(output, "#<Class:Ver>\ntrue\ntrue\nfalse\n[]\n");
}

#[test]
fn test_singleton_methods_on_collections_answer_before_natives() {
    let output = run_example("methods/singleton_methods_on_collections.rb");
    assert_eq!(
        output,
        ":stubbed\n:stubbed_reject\n:stubbed\n:argv_stub\n1\ntrue\n2\n"
    );
}

#[test]
fn test_file_write_does_not_call_file_open() {
    let output = run_example("io/write_does_not_call_file_open.rb");
    assert_eq!(output, "3\n\"abc\"\n");
}

#[test]
fn test_methods_locals_named_like_kernel_functions_execution() {
    let output = run_example("methods/locals_named_like_kernel_functions.rb");
    assert_eq!(
        output,
        "[[20, 1, \"bcd\", \"ef\"], 7, \"x\"]\n[:written, :out]\n"
    );
}

#[test]
fn a_forked_child_knows_its_own_process_id() {
    let output = run_example("io/forked_child_knows_its_own_process_id.rb");
    assert_eq!(output, "[true, true]\n0\ntrue\ntrue\n");
}

#[test]
fn io_select_answers_when_another_thread_writes_to_the_pipe() {
    let output = run_example("io/select_wakes_when_another_thread_writes.rb");
    assert_eq!(output, "true\n\"x\"\nnil\n");
}

#[test]
fn io_select_runs_a_signal_handler_and_keeps_waiting() {
    let output = run_example("io/select_runs_a_signal_handler_while_it_waits.rb");
    assert_eq!(output, "[:usr1]\n1\n\"done\"\n");
}

#[test]
fn io_select_on_a_descriptor_that_is_not_open_raises_ebadf() {
    let output = run_example("io/select_on_a_closed_descriptor.rb");
    assert_eq!(output, "Errno::EBADF\n\"Bad file descriptor\"\n");
}

#[test]
fn io_select_with_an_infinite_timeout_sleeps_until_the_thread_is_killed() {
    let output = run_example("io/select_with_an_infinite_timeout_sleeps.rb");
    assert_eq!(output, "\"sleep\"\nfalse\n");
}

#[test]
fn test_methods_super_from_module_methods_execution() {
    let output = run_example("methods/super_from_module_methods.rb");
    assert_eq!(output, "[:module, :object]\n[:module, :object]\n");
}

#[test]
fn test_methods_filtered_class_subclasses_execution() {
    let output = run_example("methods/filtered_class_subclasses.rb");
    assert_eq!(output, "true\ntrue\nfalse\n1\n");
}

#[test]
fn test_methods_prepended_class_methods_execution() {
    let output = run_example("methods/prepended_class_methods.rb");
    assert_eq!(output, "[:mine, []]\n\"named\"\n[Mine, Class, Module]\n");
}

#[test]
fn test_methods_prepend_on_parent_singleton_execution() {
    let output = run_example("methods/prepend_on_parent_singleton.rb");
    assert_eq!(
        output,
        "[:counted, :plain]\n[:counted, :plain]\n[Class, :Counting, Class]\n"
    );
}

#[test]
fn test_methods_super_from_prepended_range_execution() {
    let output = run_example("methods/super_from_prepended_range.rb");
    assert_eq!(output, "true\ntrue\ntrue\ntrue\ntrue\n");
}

#[test]
fn test_methods_extend_answers_the_module_execution() {
    let output = run_example("methods/extend_answers_the_module.rb");
    assert_eq!(
        output,
        "Module\nModule\nModule\nModule\nModule\n[:included, :class, :prepended]\n"
    );
}

#[test]
fn test_methods_super_from_prepend_features_execution() {
    let output = run_example("methods/super_from_prepend_features.rb");
    assert_eq!(output, "[:included, :class, :prepended]\n[1, 2, 0]\n");
}

#[test]
fn test_methods_undef_on_immediate_classes_execution() {
    let output = run_example("methods/undef_on_immediate_classes.rb");
    assert_eq!(
        output,
        "false\n\"undefined method 'with_marker' for nil\"\nfalse\ntrue\n"
    );
}

#[test]
fn test_methods_array_subclass_bang_methods_and_public_aliases_execution() {
    let output = run_example("methods/array_subclass_bang_methods_and_public_aliases.rb");
    assert_eq!(
        output,
        "Listing\nListing\nListing\nListing\nListing\n[4, 5, 6]\n{b: 2}\ntrue\n"
    );
}

#[test]
fn test_methods_modules_do_not_answer_new_execution() {
    let output = run_example("methods/modules_do_not_answer_new.rb");
    assert_eq!(
        output,
        "forwarding new\n[0, 0]\n\"undefined method 'new' for module #<Module:0x>\"\n\"undefined method 'new' for module Named\"\n"
    );
}

#[test]
fn test_methods_module_subclass_proxy_execution() {
    let output = run_example("methods/module_subclass_proxy.rb");
    assert_eq!(
        output,
        "forwarding ==\ntrue\nconst_missing BAR\n\"foo bar\"\nextended\ntrue\n:rescued\n"
    );
}

#[test]
fn test_methods_module_subclass_proxy_equality_execution() {
    let output = run_example("methods/module_subclass_proxy_equality.rb");
    assert_eq!(
        output,
        "forwarding ==\ntrue\ntrue\nforwarding ==\ntrue\nforwarding ==\ntrue\n"
    );
}

#[test]
fn test_methods_operators_reach_method_missing_execution() {
    let output = run_example("methods/operators_reach_method_missing.rb");
    assert_eq!(
        output,
        "\"abcd\"\n\"ab\"\n\"ab\"\n\"abx\"\n\"abab\"\nfalse\n"
    );
}

#[test]
fn test_methods_basic_object_forwarders_execution() {
    let output = run_example("methods/basic_object_forwarders.rb");
    assert_eq!(
        output,
        "true\ntrue\ntrue\ntrue\ntrue\n[true, true]\n[true, true]\n"
    );
}

#[test]
fn test_methods_comparable_operators_beside_method_missing_execution() {
    let output = run_example("methods/comparable_operators_beside_method_missing.rb");
    assert_eq!(output, "[true, true, true, false]\ntrue\n13\n-12\n");
}

#[test]
fn test_methods_attribute_accessors_from_a_private_section_execution() {
    let output = run_example("methods/attribute_accessors_from_a_private_section.rb");
    assert_eq!(
        output,
        "[:title_confirmation=]\n\"ok\"\ntrue\nfalse\ntrue\n\"unknown attribute 'height' for Record.\"\n[:\"namespaced/email\", :if]\nfalse\ntrue\n:fallback\n"
    );
}

#[test]
fn test_methods_module_subclass_equality_in_included_modules_execution() {
    let output = run_example("methods/module_subclass_equality_in_included_modules.rb");
    assert_eq!(output, "1\ntrue\ntrue\n0\n");
}

#[test]
fn test_methods_subclass_redefines_a_private_class_method_execution() {
    let output = run_example("methods/subclass_redefines_a_private_class_method.rb");
    assert_eq!(
        output,
        "\"collection Post, then parent Post\"\n\"collection Tag, then parent Tag\"\n\"private method 'define_callbacks' called for class Association\"\n\"private method 'define_extensions' called for class HasMany\"\n"
    );
}

#[test]
fn test_methods_inherited_through_a_module_extended_twice_execution() {
    let output = run_example("methods/inherited_through_a_module_extended_twice.rb");
    assert_eq!(
        output,
        "[#<Class:Base>, Translation, Schema, Naming]\nSchema\n[true, true]\n[true, true]\n"
    );
}

#[test]
fn test_methods_method_missing_super_names_a_private_method_execution() {
    let output = run_example("methods/method_missing_super_names_a_private_method.rb");
    assert_eq!(
        output,
        "\"private method 'title' called for an instance of Topic\"\n\"protected method 'summary' called for an instance of Topic\"\n\"undefined method 'missing' for an instance of Topic\"\n\"hidden\"\n:value\n\"undefined method 'subject' for an instance of Topic\"\n"
    );
}

#[test]
fn test_methods_instance_method_owners_of_equality_execution() {
    let output = run_example("methods/instance_method_owners_of_equality.rb");
    assert_eq!(
        output,
        "[Node, Node, Node, Node]\nKernel\n[Quoted, Node, Node, Node]\nKernel\nnil\n"
    );
}

#[test]
fn test_rescue_return_with_a_rescue_modifier_execution() {
    let output = run_example("rescue/return_with_a_rescue_modifier.rb");
    assert_eq!(
        output,
        "\"Nested::Child\"\n\"Nested::Parent\"\n\"ok\"\n:rescued\n"
    );
}

#[test]
fn a_safe_navigation_call_refuses_a_private_method_as_a_dotted_call_does() {
    let output = run_example("methods/safe_navigation_respects_visibility.rb");
    assert_eq!(
        output,
        concat!(
            "missing warn: safe\n",
            "missing warn: bare\n",
            "10\n",
            ":hidden\n",
            "1\n",
            "2\n",
            "private method 'secret' called for an instance of Account\n",
            "nil\n",
            "[1, 2, nil, 3]\n",
        )
    );
}

#[test]
fn zsuper_with_anonymous_rest_in_a_later_block() {
    let output = run_example("methods/zsuper_with_anonymous_rest_in_a_later_block.rb");
    assert_eq!(
        output,
        concat!(
            "[]\n",
            "subscribed\n",
            "[[\"news\", :reader]]\n",
            "[[\"sports\", :viewer]]\n",
        )
    );
}

#[test]
fn a_method_defined_from_a_block_handed_on_stands_where_the_block_opened() {
    let output = run_example("methods/define_method_source_location_is_the_block_start.rb");
    assert_eq!(output, "6\n12\n14\n");
}

#[test]
fn test_methods_capitalized_method_called_through_a_module_execution() {
    let output = run_example("methods/capitalized_method_called_through_a_module.rb");
    assert_eq!(
        output,
        "[:values, :outer]\n[:name, :size]\n[:keys]\nOuter::Inner::Builder\n"
    );
}

#[test]
fn test_methods_super_new_reached_from_a_block_another_method_yields_execution() {
    let output = run_example("methods/super_new_reached_from_a_block_another_method_yields.rb");
    assert_eq!(
        output,
        "Templated\n\"/items/:id\"\n{decode: true}\ntrue\nPattern\n"
    );
}

#[test]
fn test_methods_class_method_collects_up_the_superclasses_execution() {
    let output = run_example("methods/class_method_collects_up_the_superclasses.rb");
    assert_eq!(
        output,
        "[:decode]\n[:cache, :decode]\n[:capture, :cache, :decode]\ntrue\nfalse\n"
    );
}

#[test]
fn test_methods_name_assigned_later_in_a_loop_stays_a_call_execution() {
    let output = run_example("methods/name_assigned_later_in_a_loop_stays_a_call.rb");
    assert_eq!(
        output,
        "[:field, \"nested\", :field, \"nested\"]\n[:field, \"nested\", :field, \"nested\"]\n"
    );
}

#[test]
fn test_methods_operator_method_called_after_a_dot_execution() {
    let output = run_example("methods/operator_method_called_after_a_dot.rb");
    assert_eq!(
        output,
        "[:divide, 6, 3]\n[:multiply, 2, 3]\n[:add, 1, 2]\n[:subtract, 5, 1]\n[:modulo, 7, 4]\n[:power, 2, 8]\n[:shift, 1, 4]\n[[:divide, 1, 2], [:divide, 2, 2]]\n2\n15\n"
    );
}

#[test]
fn test_methods_index_methods_of_a_module_subclass_execution() {
    let output = run_example("methods/index_methods_of_a_module_subclass.rb");
    assert_eq!(output, ":first\n2\n3\ntrue\n");
}

#[test]
fn test_methods_super_to_the_equality_of_a_string_or_array_subclass_execution() {
    let output = run_example("methods/super_to_the_equality_of_a_string_or_array_subclass.rb");
    assert_eq!(output, "true\ntrue\nfalse\ntrue\ntrue\nfalse\n");
}

#[test]
fn respond_to_answers_kept_by_a_class_change_when_its_methods_or_markings_change() {
    let output = run_example("methods/respond_to_kept_answers.rb");
    assert_eq!(
        output,
        "[false, false, false]\n[true, true, true]\n[true, true, true]\n[false, true, false]\n\
         [false, true]\n[true, true]\n[true, false]\n[false, false]\nfalse\n[true, true]\n\
         [true, true]\n[false, false]\n[true, false]\nfalse\n[true, false]\nfalse\n[true, true]\n\
         [true, false, true]\n[false, false, false]\n[true, true]\n[:respond_to?]\n[true, true, true]\n\
         [[true, false, true], [true, true, true], [true, true]]\n[true]\nRactor::MovedError\n[true]\n"
    );
}

#[test]
fn a_trace_switched_on_inside_a_method_body_hears_that_method_return() {
    let output = run_example("methods/trace_enabled_inside_a_body.rb");
    assert_eq!(
        output,
        "[[:start, :started, :started]]\nrefused start\ndone\n"
    );
}

#[test]
fn a_method_body_reads_its_locals_receiver_and_block_through_what_asks_for_its_scope() {
    let output = run_example("methods/scope_made_on_request.rb");
    assert_eq!(
        output,
        "[[:first, :second, :third, :total], 7, 10]\n\
         [[:first, :second, :third, :total], 18, 50]\n\
         104\n[true, 14]\nfalse\n[true, \"label\"]\n42\n[\"local-variable\", nil]\n"
    );
}

#[test]
fn a_def_on_a_number_or_symbol_run_in_a_method_raises_type_error_its_caller_rescues() {
    let output = run_example("methods/singleton_def_on_a_number_in_a_method.rb");
    assert_eq!(output, "can't define singleton\n".repeat(5) + "1\n");
}
