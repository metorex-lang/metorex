use super::run_example;

/// The expected output of both `hash_methods/lookup_and_transform` variants,
/// which differ only in whether the calls are written with parentheses.
const LOOKUP_AND_TRANSFORM_OUTPUT: &str = "0\n0\n5\n5\nfalse\ntrue\n[:alice, :bob, :carol]\n[10, nil, 30]\n3\ntrue\nfalse\n:carol\n{10 => :alice, nil => :bob, 30 => :carol}\n{alice: 10, carol: 30}\n{alice: 10, carol: 30}\n{alice: 10, carol: 30}\n[10, nil]\n[10, 30]\n[:alice, 10]\n[:carol, 30]\n[:alice, 10, :bob, nil, :carol, 30]\n[[:alice, 10], [:bob, nil], [:carol, 30]]\ntrue\ntrue\n[[:alice, 10], [:bob, nil], [:carol, 30]]\n[:alice, :bob, :carol]\n[10, nil, 30]\n{alice: 10, carol: 30}\n{bob: nil}\n{alice: \"10\", bob: \"\", carol: \"30\"}\n{\"alice\" => 10, \"bob\" => nil, \"carol\" => 30}\n{b: 2}\n{b: 2, c: 3}\n[:b, 2]\n{c: 3}\n{}\ntrue\ntrue\ntrue\nfalse\n{a: 1, b: 2}\n{1 => 2}\n{k: :v}\n{x: 1, y: 2}\n\"int\"\n\"float\"\n[1, :spliced, 4, 5]\n[:first, :spliced, 4, 5]\n[:first, :spliced, 4, 5, nil, nil, nil, nil, :far]\n[:a, :b, :c, 4, 5, nil, nil, nil, nil, :far]\n:zero\n";

#[test]
fn test_hash_lookup_and_transform_execution() {
    let output = run_example("hash_methods/lookup_and_transform.rb");
    assert_eq!(output, LOOKUP_AND_TRANSFORM_OUTPUT);
}

#[test]
fn test_hash_lookup_and_transform_no_parens_execution() {
    let output = run_example("hash_methods/lookup_and_transform_no_parens.rb");
    assert_eq!(output, LOOKUP_AND_TRANSFORM_OUTPUT);
}

/// The expected output of both `hash_methods/keys_and_merging` variants,
/// which differ only in whether the calls are written with parentheses.
const KEYS_AND_MERGING_OUTPUT: &str = "true\nfalse\n1\ntrue\n1\n\"Key\"\n:fallback\n:from_block\n{a: 1, b: 20, c: 3}\n{a: 1, b: 20, d: 4}\n{a: 1, b: 22}\n{a: 1, b: 2}\n{a: 1, b: 2, c: 3}\n{a: 1, b: 2, c: 3, d: 4}\n{z: 26}\n{b: 2}\n{b: 2}\nnil\n{a: 1}\nnil\ntrue\ntrue\nfalse\n9\n9\n\"name\"\n\"other\"\n\"Proc\"\n[[:x, 1], [:y, 2]]\n2\n{\"x\" => 2}\n[:nil, :false]\n{first: 1, second: 2}\n\"Counts\"\n1\n\"Counts\"\n3\n";

#[test]
fn test_hash_keys_and_merging_execution() {
    let output = run_example("hash_methods/keys_and_merging.rb");
    assert_eq!(output, KEYS_AND_MERGING_OUTPUT);
}

#[test]
fn test_hash_keys_and_merging_no_parens_execution() {
    let output = run_example("hash_methods/keys_and_merging_no_parens.rb");
    assert_eq!(output, KEYS_AND_MERGING_OUTPUT);
}

/// The expected output of both `hash_methods/resetting_defaults` variants, which show
/// setting a hash's default again after it was built and differ only in whether the calls are
/// written with parentheses.
const RESETTING_DEFAULTS_OUTPUT: &str = "nil\n[0, 0, [[\"one\", 1]]]\n[nil, \"abab\", [[\"one\", 1]]]\n[nil, nil]\n[3, true]\n\"value must be enumerable\"\n";

#[test]
fn test_hash_methods_resetting_defaults_execution() {
    let output = run_example("hash_methods/resetting_defaults.rb");
    assert_eq!(output, RESETTING_DEFAULTS_OUTPUT);
}

#[test]
fn test_hash_methods_resetting_defaults_no_parens_execution() {
    let output = run_example("hash_methods/resetting_defaults_no_parens.rb");
    assert_eq!(output, RESETTING_DEFAULTS_OUTPUT);
}

/// The expected output of both `hash_methods/key_identity_and_hashing`
/// variants, which differ only in whether the calls are written with
/// parentheses.
const KEY_IDENTITY_AND_HASHING_OUTPUT: &str = "2\n:first\n2\n[:left, :right]\n{\"one\" => 1}\ntrue\ntrue\n2\n:red\n[\"pear\", :red]\ntrue\nfalse\n[:a, :b]\n";

#[test]
fn test_hash_methods_key_identity_and_hashing_execution() {
    let output = run_example("hash_methods/key_identity_and_hashing.rb");
    assert_eq!(output, KEY_IDENTITY_AND_HASHING_OUTPUT);
}

#[test]
fn test_hash_methods_key_identity_and_hashing_no_parens_execution() {
    let output = run_example("hash_methods/key_identity_and_hashing_no_parens.rb");
    assert_eq!(output, KEY_IDENTITY_AND_HASHING_OUTPUT);
}

/// The expected output of both `hash_methods/key_changing_its_hash` variants.
const KEY_CHANGING_ITS_HASH_OUTPUT: &str = "1\nnil\n3\n3\n";

#[test]
fn test_hash_methods_key_changing_its_hash_execution() {
    let output = run_example("hash_methods/key_changing_its_hash.rb");
    assert_eq!(output, KEY_CHANGING_ITS_HASH_OUTPUT);
}

#[test]
fn test_hash_methods_key_changing_its_hash_no_parens_execution() {
    let output = run_example("hash_methods/key_changing_its_hash_no_parens.rb");
    assert_eq!(output, KEY_CHANGING_ITS_HASH_OUTPUT);
}

/// The expected output of both `hash_methods/text_and_value_keys` variants.
const TEXT_AND_VALUE_KEYS_OUTPUT: &str = concat!(
    "{\"646\" => 1, 646 => 2, \"true\" => 3, true => 4, \"nil\" => 5, nil => 6, \"1.5\" => 7, 1.5 => 8}\n",
    "[\"646\", 646, \"true\", true, \"nil\", nil, \"1.5\", 1.5]\n",
    "[1, 2, true, false]\n",
    "[646, 2]\n",
    "{\"10\" => :text, 10 => :number}\n",
    "{\"1\" => 2, 1 => 3}\n",
    "{\"1\" => 1, 1 => 2}\n",
    "{1 => 1}\n",
);

#[test]
fn test_hash_methods_text_and_value_keys_execution() {
    let output = run_example("hash_methods/text_and_value_keys.rb");
    assert_eq!(output, TEXT_AND_VALUE_KEYS_OUTPUT);
}

#[test]
fn test_hash_methods_text_and_value_keys_no_parens_execution() {
    let output = run_example("hash_methods/text_and_value_keys_no_parens.rb");
    assert_eq!(output, TEXT_AND_VALUE_KEYS_OUTPUT);
}

/// The expected output of both `hash_methods/string_keys_in_copies` variants.
const STRING_KEYS_IN_COPIES: &str = concat!(
    "[\"alpha\", \"gamma\"]\n",
    "[\"alpha\", \"beta\"]\n",
    "[\"alpha\", \"gamma\", \"delta\"]\n",
    "[true, true]\n",
    "[1000, 999, true]\n",
);

#[test]
fn test_hash_methods_string_keys_in_copies_execution() {
    let output = run_example("hash_methods/string_keys_in_copies.rb");
    assert_eq!(output, STRING_KEYS_IN_COPIES);
}

#[test]
fn test_hash_methods_string_keys_in_copies_no_parens_execution() {
    let output = run_example("hash_methods/string_keys_in_copies_no_parens.rb");
    assert_eq!(output, STRING_KEYS_IN_COPIES);
}

/// The expected output of both `hash_methods/misses_compare_within_a_hash`
/// variants.
const MISSES_COMPARE_WITHIN_A_HASH: &str = concat!(
    "nil\n",
    "true\n",
    "7\n",
    "true\n",
    "400\n",
    "0\n",
    "[398, 399, 1]\n",
);

#[test]
fn test_hash_methods_misses_compare_within_a_hash_execution() {
    let output = run_example("hash_methods/misses_compare_within_a_hash.rb");
    assert_eq!(output, MISSES_COMPARE_WITHIN_A_HASH);
}

#[test]
fn test_hash_methods_misses_compare_within_a_hash_no_parens_execution() {
    let output = run_example("hash_methods/misses_compare_within_a_hash_no_parens.rb");
    assert_eq!(output, MISSES_COMPARE_WITHIN_A_HASH);
}

/// The expected output of both `hash_methods/subclass_brackets` variants.
const SUBCLASS_BRACKETS_OUTPUT: &str = concat!(
    "{\"rates\" => [:reload, :audit], \"tariffs\" => [:refresh]}\n",
    "[:refresh]\n",
);

#[test]
fn test_hash_methods_subclass_brackets_execution() {
    let output = run_example("hash_methods/subclass_brackets.rb");
    assert_eq!(output, SUBCLASS_BRACKETS_OUTPUT);
}

#[test]
fn test_hash_methods_subclass_brackets_no_parens_execution() {
    let output = run_example("hash_methods/subclass_brackets_no_parens.rb");
    assert_eq!(output, SUBCLASS_BRACKETS_OUTPUT);
}

#[test]
fn hash_brackets_keep_each_key_as_the_object_given() {
    let output = run_example("hash_methods/brackets_with_object_keys.rb");
    assert_eq!(
        output,
        "{(crate north) => 1, (crate south) => 2}\n[Crate, Crate]\ntrue\n2\ntrue\n"
    );
}

#[test]
fn an_inverted_hash_keeps_array_values_as_keys() {
    let output = run_example("hash_methods/invert_with_array_values.rb");
    assert_eq!(
        output,
        "{[\"-v\", \"--version\"] => \"version\"}\n{\"-v\" => \"version\", \"--version\" => \"version\"}\n[{[\"-v\", \"--version\"] => \"version\"}, {}]\n[nil, {\"-v\" => \"version\"}]\n"
    );
}

#[test]
fn find_all_on_a_hash_answers_an_array_of_pairs() {
    let output = run_example("hash_methods/find_all_answers_pairs.rb");
    assert_eq!(
        output,
        "[[\"xmlns\", \"a\"], [\"xmlns:x\", \"b\"]]\n[[nil, \"a\"], [\"x\", \"b\"]]\n{\"id\" => \"c\"}\n{\"id\" => \"c\"}\n[\"c\"]\n"
    );
}

#[test]
fn an_identity_hash_takes_a_basic_object_key() {
    let output = run_example("hash_methods/identity_hash_with_a_basic_object_key.rb");
    assert_eq!(
        output,
        "true\n1\n\"undefined method 'hash' for an instance of Bare\"\n"
    );
}

#[test]
fn an_identity_hash_finds_a_binary_string_by_the_object() {
    let output = run_example("hash_methods/identity_lookups_of_binary_strings.rb");
    assert_eq!(output, "true\nfalse\nnil\nstored\n1\n");
}

#[test]
fn keys_merged_into_or_out_of_an_identity_hash_are_found() {
    let output = run_example("hash_methods/merging_into_an_identity_hash.rb");
    assert_eq!(
        output,
        "\"constant\"\ntrue\n\"keyword\"\n\"constant again\"\n3\ntrue\n\"comment\"\n\"constant again\"\n4\n"
    );
}

#[test]
fn a_string_key_starting_with_a_colon_stays_a_string() {
    let output = run_example("hash_methods/string_keys_starting_with_a_colon.rb");
    assert_eq!(
        output,
        concat!(
            "[\"::ffff:192.0.2.1\", \":name\", :name]\n",
            "[String, String, Symbol]\n",
            ":string\n:symbol\n:address\n",
            "[\"::ffff:192.0.2.1\", :address]\n",
            "[\":name\", :string]\n",
            "[:name, :symbol]\n",
            "true\nfalse\n",
        )
    );
}

#[test]
fn removal_mutators_remove_as_they_go_and_enumerators_reach_the_subclass() {
    let output = run_example("hash_methods/removal_mutators_as_they_go.rb");
    assert_eq!(
        output,
        concat!(
            "[:delete_if, [\"drop\", \"last\"]]\n",
            "[:reject!, [\"drop\", \"last\"]]\n",
            "[:keep_if, [\"drop\", \"last\"]]\n",
            "[:select!, [\"drop\", \"last\"]]\n",
            "[:filter!, [\"drop\", \"last\"]]\n",
            "[[\"b\"], 2]\n",
        )
    );
}

#[test]
fn a_default_proc_answers_the_read_and_a_subclass_answers_itself() {
    let output = run_example("hash_methods/subclass_default_proc_and_self.rb");
    assert_eq!(
        output,
        "nil\n{a: 1}\nnil\n{\"z\" => 5}\nPlain\nPlain\nPlain\nNilClass\n"
    );
}

#[test]
fn an_alias_of_to_h_on_a_hash_subclass_keeps_the_default_proc_super_was_given() {
    let output = run_example("hash_methods/hash_subclass_default_proc_from_super_with_a_block.rb");
    assert_eq!(
        output,
        concat!(
            "\"bar\"\nnil\nfalse\n\"text/plain\"\n{\"foo\" => \"bar\"}\nHash\n",
            "\"bar\"\nfalse\n\"kept\"\n",
        )
    );
}

#[test]
fn a_string_key_keeps_the_encoding_it_was_stored_with() {
    let output = run_example("hash_methods/string_keys_and_values_keep_their_encoding.rb");
    assert_eq!(
        output,
        concat!(
            "#<Encoding:US-ASCII>\n[#<Encoding:US-ASCII>]\n",
            "#<Encoding:BINARY (ASCII-8BIT)>\ntrue\n",
        )
    );
}

#[test]
fn a_hash_equals_an_object_that_stands_for_one() {
    let output = run_example("hash_methods/equality_with_a_to_hash_object.rb");
    assert_eq!(output, "true\ntrue\ntrue\ntrue\nfalse\nfalse\n");
}

#[test]
fn identity_hash_finds_a_key_after_it_changes() {
    let output = run_example("hashes/identity_hash_finds_a_key_after_it_changes.rb");
    assert_eq!(output, "1\n1\n1\n1\nnil\n2\n3\n3\n8\n");
}

#[test]
fn keys_must_hash_to_integers() {
    let output = run_example("hashes/keys_must_hash_to_integers.rb");
    assert_eq!(
        output,
        "\"no implicit conversion of nil into Integer\"\n".repeat(3) + "1\n"
    );
}

#[test]
fn test_hashes_double_splat_of_a_hash_subclass_execution() {
    let output = run_example("hashes/double_splat_of_a_hash_subclass.rb");
    assert_eq!(
        output,
        "[\"k\", {store_key_references: true}]\n[nil, {mode: :strict}]\n"
    );
}

#[test]
fn test_values_at_reads_a_missing_key_through_the_default_block() {
    let output = run_example("hashes/values_at_default_block.rb");
    assert_eq!(
        output,
        "[\"keyword\"]\n[\"a\", \"b\"]\n{keyword: \"keyword\", a: \"a\", b: \"b\"}\n\"start_of_line\"\n[\"start_of_line\"]\n"
    );
}

#[test]
fn test_a_long_hash_literal_takes_values_computed_by_operators() {
    let output = run_example("hashes/long_literal_with_values_computed_by_operators.rb");
    assert_eq!(
        output,
        concat!(
            "80\n",
            "[:id, :class, :attribute1]\n",
            "[:id, :class, :attribute80]\n",
            "240\n",
        )
    );
}

#[test]
fn test_string_subclass_keys_find_the_entries_of_the_strings_they_equal() {
    let output = run_example("hashes/string_subclass_keys_find_string_entries.rb");
    assert_eq!(
        output,
        concat!(
            ":begin_text\n",
            ":set_font\n",
            "nil\n",
            "true\n",
            ":move\n",
            "Token\n",
            "{\"q\" => 2, \"Q\" => 1}\n",
            "nil\n",
            "nil\n",
        )
    );
}

#[test]
fn test_hash_keys_holding_objects_hash_from_their_values_own_hash() {
    let output = run_example("hashes/hash_keys_holding_objects_with_their_own_hash.rb");
    assert_eq!(output, "true\n:found\nnil\n1\n[:first]\n");
}

#[test]
fn equal_string_keys_share_one_frozen_copy_across_hashes() {
    let output = run_example("hashes/string_keys_shared_across_hashes.rb");
    assert_eq!(output, "true\ntrue\nfalse\nfalse\ntrue\n");
}

#[test]
fn an_identity_hash_keeps_its_string_keys_and_copies_compare_equal() {
    let output = run_example("hash_methods/identity_hash_copies_and_string_keys.rb");
    assert_eq!(output, "true\ntrue\n2\ntrue\n1\ntrue\n");
}

#[test]
fn test_hashes_hash_subclass_with_its_own_each_execution() {
    let output = run_example("hashes/hash_subclass_with_its_own_each.rb");
    assert_eq!(
        output,
        "[[:z, 9], [:y, 8]]\n2\n[[:y, 8], [:z, 9]]\n[:y, 8]\n[:z, 9, :y, 8]\n[]\n{}\n"
    );
}

#[test]
fn test_hashes_enumerable_bound_to_a_hash_subclass_execution() {
    let output = run_example("hashes/enumerable_bound_to_a_hash_subclass.rb");
    assert_eq!(
        output,
        "[[:a, 1]]\n[[:z, 9]]\n[[:z, 9]]\n[[:z, 9]]\n[]\n[[:z, 9]]\n"
    );
}

#[test]
fn test_hashes_hash_equality_with_a_to_hash_object_execution() {
    let output = run_example("hashes/hash_equality_with_a_to_hash_object.rb");
    assert_eq!(output, "true\ntrue\nfalse\nfalse\n");
}

#[test]
fn test_hashes_class_keys_written_after_transform_values_execution() {
    let output = run_example("hashes/class_keys_written_after_transform_values.rb");
    assert_eq!(output, "1\n[[EventObjectGroup, 2]]\n1\n1\n");
}

#[test]
fn test_hashes_frozen_hash_subclass_through_an_alias_execution() {
    let output = run_example("hashes/frozen_hash_subclass_through_an_alias.rb");
    assert_eq!(
        output,
        "true\n[FrozenError, \"can't modify frozen IndifferentHash\"]\n[FrozenError, \"can't modify frozen IndifferentHash\"]\n[FrozenError, \"can't modify frozen IndifferentHash\"]\n{\"proposed\" => 0}\n"
    );
}

#[test]
fn test_hashes_anonymous_splats_in_a_literal_execution() {
    let output = run_example("hashes/anonymous_splats_in_a_literal.rb");
    assert_eq!(
        output,
        "{key: :min, scope: \"errors\", count: 2}\n{key: :max, scope: \"errors\"}\n{a: 1, last: true}\n[:first, 1, 2]\n"
    );
}

#[test]
fn test_hashes_symbol_keys_from_strings_execution() {
    let output = run_example("hashes/symbol_keys_from_strings.rb");
    assert_eq!(
        output,
        "[2000, 1999, 7, false]\n[#<Encoding:US-ASCII>, true]\n[5, false, 6, #<Encoding:US-ASCII>]\n[1, 2, [#<Encoding:ISO-8859-1>, #<Encoding:US-ASCII>]]\n"
    );
}
