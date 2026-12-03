//! Examples under `tests/_examples/strings`.

use super::run_example;

/// The expected output of both `strings/in_place/changes` variants.
const STRING_IN_PLACE_OUTPUT: &str = concat!(
    "\"abcdefg!\"\n",
    "\"oh, !hello\"\n",
    "\"oh, !\"\n",
    "\"hello\"\n",
    "\"HELLO\"\n",
    "nil\n",
    "\"HEy\"\n",
    "\"yEH\"\n",
    "\"\"\n",
    "true\n",
    "\"can't modify frozen String: \\\"kept\\\"\"\n",
    "false\n",
    "true\n",
    "\"cÅr\"\n",
    "\"i\"\n",
    "\"ss\"\n",
    "\"Sset\"\n",
    "[41, 0]\n"
);

#[test]
fn test_strings_in_place_changes_execution() {
    let output = run_example("strings/in_place/changes.rb");
    assert_eq!(output, STRING_IN_PLACE_OUTPUT);
}

#[test]
fn test_strings_in_place_changes_parens_execution() {
    let output = run_example("strings/in_place/changes_parens.rb");
    assert_eq!(output, STRING_IN_PLACE_OUTPUT);
}

/// The expected output of both `strings/byte_searches` variants.
const BYTE_SEARCHES_OUTPUT: &str = concat!(
    "0\n6\n3\n3\n6\n6\nnil\n2\n2\n5\n",
    "offset 1 does not land on character boundary\n",
    "no implicit conversion of Integer into String\n"
);

#[test]
fn test_strings_byte_searches_execution() {
    let output = run_example("strings/byte_searches.rb");
    assert_eq!(output, BYTE_SEARCHES_OUTPUT);
}

#[test]
fn test_strings_byte_searches_parens_execution() {
    let output = run_example("strings/byte_searches_parens.rb");
    assert_eq!(output, BYTE_SEARCHES_OUTPUT);
}

/// The expected output of both `strings/byte_splices` variants.
const BYTE_SPLICES_OUTPUT: &str = concat!(
    "\"jello\"\n",
    "\"jello\"\n",
    "\"hHElo\"\n",
    "\"say hello\"\n",
    "\"xxx\u{3093}\u{306b}\u{3061}\u{306f}\"\n",
    "offset 1 does not land on character boundary\n",
    "index 6 out of string\n",
    "-6...-6 out of range\n",
    "can't modify frozen String: \"frozen\"\n"
);

#[test]
fn test_strings_byte_splices_execution() {
    let output = run_example("strings/byte_splices.rb");
    assert_eq!(output, BYTE_SPLICES_OUTPUT);
}

#[test]
fn test_strings_byte_splices_parens_execution() {
    let output = run_example("strings/byte_splices_parens.rb");
    assert_eq!(output, BYTE_SPLICES_OUTPUT);
}

/// The expected output of both `strings/byte_slices_after_conversion` variants.
const BYTE_SLICES_AFTER_CONVERSION_OUTPUT: &str = "\"ELL\"\nnil\n";

#[test]
fn test_strings_byte_slices_after_conversion_execution() {
    let output = run_example("strings/byte_slices_after_conversion.rb");
    assert_eq!(output, BYTE_SLICES_AFTER_CONVERSION_OUTPUT);
}

#[test]
fn test_strings_byte_slices_after_conversion_parens_execution() {
    let output = run_example("strings/byte_slices_after_conversion_parens.rb");
    assert_eq!(output, BYTE_SLICES_AFTER_CONVERSION_OUTPUT);
}

/// The expected output of both `strings/byte_sets` variants.
const BYTE_SETS_OUTPUT: &str = "[0, 32, 45, 32, 255]\n#<Encoding:BINARY (ASCII-8BIT)>\ntrue\nfalse\ninvalid byte sequence in UTF-8\ninvalid range \"h-e\" in string transliteration\n\"heo\"\n";

#[test]
fn test_strings_byte_sets_execution() {
    let output = run_example("strings/byte_sets.rb");
    assert_eq!(output, BYTE_SETS_OUTPUT);
}

#[test]
fn test_strings_byte_sets_parens_execution() {
    let output = run_example("strings/byte_sets_parens.rb");
    assert_eq!(output, BYTE_SETS_OUTPUT);
}

/// The expected output of both `strings/unpack_offsets` variants, which differ only in whether
/// the calls are written with parentheses.
const UNPACK_OFFSETS_OUTPUT: &str = "68\n[\"ABCD\"]\n\"hogefuga\"\n[216, 136]\n136\nnil\n\"offset can't be negative\"\n\"offset outside of string\"\n";

#[test]
fn test_strings_unpack_offsets_execution() {
    let output = run_example("strings/unpack_offsets.rb");
    assert_eq!(output, UNPACK_OFFSETS_OUTPUT);
}

#[test]
fn test_strings_unpack_offsets_parens_execution() {
    let output = run_example("strings/unpack_offsets_parens.rb");
    assert_eq!(output, UNPACK_OFFSETS_OUTPUT);
}

/// The expected output of both `strings/coercion_and_padding` variants, which
/// differ only in whether the calls are written with parentheses.
const COERCION_AND_PADDING_OUTPUT: &str = "\"held-spelled\"\n\"ab-spe\"\n\"-speab\"\n\"no implicit conversion of Integer into String\"\n\"zero width padding\"\n\"ab  \"\n#<Encoding:UTF-8>\n\"1, 2, 3\"\n[1, 2, 1, 2, 1, 2]\n\"1:2:3\"\n\"no implicit conversion of Object into Integer\"\n";

#[test]
fn test_strings_coercion_and_padding_execution() {
    let output = run_example("strings/coercion_and_padding.rb");
    assert_eq!(output, COERCION_AND_PADDING_OUTPUT);
}

#[test]
fn test_strings_coercion_and_padding_no_parens_execution() {
    let output = run_example("strings/coercion_and_padding_no_parens.rb");
    assert_eq!(output, COERCION_AND_PADDING_OUTPUT);
}

/// The expected output of both `strings/symbol_slices_and_bytes` variants,
/// which differ only in whether the calls are written with parentheses.
const SYMBOL_SLICES_AND_BYTES_OUTPUT: &str = "\"y\"\n\"mb\"\n\"\"\nnil\n\"mb\"\nnil\n\"mb\"\n\"hé\"\n\"é\"\nnil\nfalse\ntrue\n\"hello€\"\n[49, 255, 97, 98]\n";

#[test]
fn test_strings_symbol_slices_and_bytes_execution() {
    let output = run_example("strings/symbol_slices_and_bytes.rb");
    assert_eq!(output, SYMBOL_SLICES_AND_BYTES_OUTPUT);
}

#[test]
fn test_strings_symbol_slices_and_bytes_no_parens_execution() {
    let output = run_example("strings/symbol_slices_and_bytes_no_parens.rb");
    assert_eq!(output, SYMBOL_SLICES_AND_BYTES_OUTPUT);
}

/// The expected output of both `strings/encoding_aware_length` variants, which
/// differ only in whether the calls are written with parentheses.
const ENCODING_AWARE_LENGTH_OUTPUT: &str = "4\n12\n12\n#<Encoding:UTF-8>\n4\n2\n4\n1\n1\n1\n4\n6\n";

#[test]
fn test_strings_encoding_aware_length_execution() {
    let output = run_example("strings/encoding_aware_length.rb");
    assert_eq!(output, ENCODING_AWARE_LENGTH_OUTPUT);
}

#[test]
fn test_strings_encoding_aware_length_no_parens_execution() {
    let output = run_example("strings/encoding_aware_length_no_parens.rb");
    assert_eq!(output, ENCODING_AWARE_LENGTH_OUTPUT);
}

/// The expected output of both `strings/encoding_aware_characters` variants,
/// which differ only in whether the calls are written with parentheses.
const ENCODING_AWARE_CHARACTERS_OUTPUT: &str = concat!(
    "[\"\u{24B62}\"]\n",
    "[\"UTF-8\"]\n",
    "[\"\\xF0\", \"\\xA4\", \"\\xAD\", \"\\xA2\"]\n",
    "[[240, 164], [173], [162]]\n",
    "4\n",
    "[[97], [98]]\n",
    "true\n",
    "[\"h\", \"e\", \"l\", \"l\", \"o\"]\n",
    "true\n",
    "[164]\n",
    "#<Encoding:ISO-8859-15>\n",
    "\"\u{20AC}\"\n",
);

#[test]
fn test_strings_encoding_aware_characters_execution() {
    let output = run_example("strings/encoding_aware_characters.rb");
    assert_eq!(output, ENCODING_AWARE_CHARACTERS_OUTPUT);
}

#[test]
fn test_strings_encoding_aware_characters_no_parens_execution() {
    let output = run_example("strings/encoding_aware_characters_no_parens.rb");
    assert_eq!(output, ENCODING_AWARE_CHARACTERS_OUTPUT);
}

/// The expected output of both `strings/chilled_literals` variants, which
/// differ only in whether the calls are written with parentheses.
const CHILLED_LITERALS_OUTPUT: &str = concat!(
    "false\n",
    "false\n",
    "false\n",
    "true\n",
    "true\n",
    "\"still+chilled\"\n",
    "\"abc\"\n",
);

#[test]
fn test_strings_chilled_literals_execution() {
    let output = run_example("strings/chilled_literals.rb");
    assert_eq!(output, CHILLED_LITERALS_OUTPUT);
}

#[test]
fn test_strings_chilled_literals_no_parens_execution() {
    let output = run_example("strings/chilled_literals_no_parens.rb");
    assert_eq!(output, CHILLED_LITERALS_OUTPUT);
}

/// The expected output of both `strings/ordering_and_case` variants, which
/// differ only in whether the calls are written with parentheses.
const ORDERING_AND_CASE_OUTPUT: &str = concat!(
    "0\n", "1\n", "1\n", "nil\n", "-1\n", "1\n", "0\n", "nil\n", "true\n", "true\n", "false\n",
);

#[test]
fn test_strings_ordering_and_case_execution() {
    let output = run_example("strings/ordering_and_case.rb");
    assert_eq!(output, ORDERING_AND_CASE_OUTPUT);
}

#[test]
fn test_strings_ordering_and_case_no_parens_execution() {
    let output = run_example("strings/ordering_and_case_no_parens.rb");
    assert_eq!(output, ORDERING_AND_CASE_OUTPUT);
}

/// The expected output of both `strings/radix_reading` variants, which differ
/// only in whether the calls are written with parentheses.
const RADIX_READING_OUTPUT: &str = concat!(
    "123\n",
    "0\n",
    "56\n",
    "250\n",
    "3\n",
    "127\n",
    "2833\n",
    "-18306744\n",
    "22452257707354557240087211123792674815\n",
    "245789127594125924165923648312749312749327482\n",
    "\"invalid radix 37\"\n",
    "\"ff\"\n",
    "\"5gv2rma270x9hhj4\"\n"
);

#[test]
fn test_strings_radix_reading_execution() {
    let output = run_example("strings/radix_reading.rb");
    assert_eq!(output, RADIX_READING_OUTPUT);
}

#[test]
fn test_strings_radix_reading_no_parens_execution() {
    let output = run_example("strings/radix_reading_no_parens.rb");
    assert_eq!(output, RADIX_READING_OUTPUT);
}

/// The expected output of both `strings/copies_and_dumps` variants, which
/// differ only in whether the calls are written with parentheses.
const COPIES_AND_DUMPS_OUTPUT: &str = concat!(
    "\"xtring\"\n",
    "\"string\"\n",
    "true\n",
    "false\n",
    "Counted\n",
    "1\n",
    "\"string\"\n",
    "\"\\\"\\\\a\\\\b\\\\t\\\\n\\\\v\\\\f\\\\r\\\\e\\\"\"\n",
    "\"\\\"\\\\x00\\\"\"\n",
    "\"\\\"caf\\\\u00E9\\\"\"\n",
    "\"\\\"\\\\u{10FFFF}\\\"\"\n",
    "\"\\\"interp 1 and \\\"\"\n",
);

#[test]
fn test_strings_copies_and_dumps_execution() {
    let output = run_example("strings/copies_and_dumps.rb");
    assert_eq!(output, COPIES_AND_DUMPS_OUTPUT);
}

#[test]
fn test_strings_copies_and_dumps_no_parens_execution() {
    let output = run_example("strings/copies_and_dumps_no_parens.rb");
    assert_eq!(output, COPIES_AND_DUMPS_OUTPUT);
}

/// The expected output of both `strings/bytes_and_encodings` variants, which differ only in whether the
/// calls are written with parentheses.
const BYTES_AND_ENCODINGS_OUTPUT: &str = concat!(
    "[120, 156]\n",
    "ASCII-8BIT\n",
    "ASCII-8BIT\n",
    "another string\n",
    "254\n",
    "MiqkFWCm1fNJI\n",
);

#[test]
fn test_strings_bytes_and_encodings_execution() {
    let output = run_example("strings/bytes_and_encodings.rb");
    assert_eq!(output, BYTES_AND_ENCODINGS_OUTPUT);
}

#[test]
fn test_strings_bytes_and_encodings_parens_execution() {
    let output = run_example("strings/bytes_and_encodings_parens.rb");
    assert_eq!(output, BYTES_AND_ENCODINGS_OUTPUT);
}

/// The expected output of both `strings/line_walks` variants, which differ
/// only in whether the calls are written with parentheses.
const LINE_WALKS_OUTPUT: &str = "[\"one\\n\", \"two\\n\", \"three\"]\n[\"one\\ntwo\\nthree\"]\n[\"hello\\nworld\\n\\n\", \"and\\nuniverse\\n\\n\"]\n[\"hello \", \"world\"]\n[\"hello \", \"world\"]\n[\"hello\", \"world\"]\n[\"hel\", \"l\", \"o\\nworl\", \"d\"]\n[\"one\\n\", \"two\"]\n\"x\\ny\"\n[\"x\", \"y\"]\n[\"ax\", \"bx\", \"c\"]\n";

#[test]
fn test_strings_line_walks_execution() {
    let output = run_example("strings/line_walks.rb");
    assert_eq!(output, LINE_WALKS_OUTPUT);
}

#[test]
fn test_strings_line_walks_parens_execution() {
    let output = run_example("strings/line_walks_parens.rb");
    assert_eq!(output, LINE_WALKS_OUTPUT);
}

/// The expected output of both `strings/written_formats` variants, which
/// differ only in whether the calls are written with parentheses.
const WRITTEN_FORMATS_OUTPUT: &str = "\"1010 127 c4 C4\"\n\"112 112 112\"\n\"1.095200e+02 1.095200E+02 10.952000\"\n\"1.23456e-05 1.23457E+06\"\n\"0x1.88p+7 0X1.88P+7\"\n\"a [1] abc\"\n\"..10110 ..7651 ..f3c ..F3C\"\n\"..11110110 ..11011\"\n\"+5  5 5     | 000005\"\n\"0b1010 0127 0xc4 0XC4\"\n\"hel   3.14     42\"\n\"hello world\"\n\"      42\"\n\"00042 and rest\"\n\"Inf -Inf NaN\"\n";

#[test]
fn test_strings_written_formats_execution() {
    let output = run_example("strings/written_formats.rb");
    assert_eq!(output, WRITTEN_FORMATS_OUTPUT);
}

#[test]
fn test_strings_written_formats_parens_execution() {
    let output = run_example("strings/written_formats_parens.rb");
    assert_eq!(output, WRITTEN_FORMATS_OUTPUT);
}

/// The expected output of both `strings/split_shapes` variants, which differ only in
/// whether the calls are written with parentheses.
const SPLIT_SHAPES_OUTPUT: &str = "[\"now's\", \"the\", \"time\"]\n[\"now's\", \"the\", \"time  \"]\n[\"now's\", \"the\", \"time\", \"\"]\n[\"1\", \"2\", \"\", \"3\", \"4\"]\n[\"1\", \"2\", \"\", \"3\", \"4\", \"\", \"\"]\n[\"1\", \"2.3.4\"]\n[\"h\", \"e\", \"l\", \"l\", \"o\"]\n[\"h\", \"ello\"]\n[\"h\", \"el\", \"lo\"]\n[\"h\", \"\", \"i\", \"\", \"!\"]\n[\"h\", \"el\", \"lo\"]\n[\"a\", \"B\", \"\", \"\", \"aBa\"]\n[\"h\", \"e\", \"l\", \"l\", \"o\", \"\"]\n[\"AA\", \"BCC\", \"BAA\"]\n[\"\", \"a\", \"b\", \"c\", \"d\"]\n[\"Chunky\", \"Bacon\"]\n\"chunky-bacon\"\n";

#[test]
fn test_strings_split_shapes_execution() {
    let output = run_example("strings/split_shapes.rb");
    assert_eq!(output, SPLIT_SHAPES_OUTPUT);
}

#[test]
fn test_strings_split_shapes_parens_execution() {
    let output = run_example("strings/split_shapes_parens.rb");
    assert_eq!(output, SPLIT_SHAPES_OUTPUT);
}

/// The expected output of both `strings/short_interpolation_and_escapes`
/// variants, which differ only in whether the calls are written with
/// parentheses.
const SHORT_INTERPOLATION_AND_ESCAPES_OUTPUT: &str = concat!(
    "[\"held\", \"gee\", \"again\", \"shared\", \"held[\", \"heldheld\", ",
    "\"\\#@\", \"\\#@ \", \"\\#@@\", \"\\#$%\"]\n",
    "[24]\n",
    "[24]\n",
    "[248]\n",
    "[152]\n",
    "[26]\n",
    "Encoding::CompatibilityError\n",
    "main's own\n",
    "nil\n",
);

#[test]
fn test_strings_short_interpolation_and_escapes_execution() {
    let output = run_example("strings/short_interpolation_and_escapes.rb");
    assert_eq!(output, SHORT_INTERPOLATION_AND_ESCAPES_OUTPUT);
}

#[test]
fn test_strings_short_interpolation_and_escapes_parens_execution() {
    let output = run_example("strings/short_interpolation_and_escapes_parens.rb");
    assert_eq!(output, SHORT_INTERPOLATION_AND_ESCAPES_OUTPUT);
}

/// The expected output of both `strings/element_assignment` variants.
const STRING_ELEMENT_ASSIGNMENT_OUTPUT: &str = concat!(
    "Jello\n",
    "JELLo\n",
    "JEllo\n",
    "JEll0\n",
    "Jal0\n",
    "Jars\n",
    "Bars\n",
    "y\n",
    "2024-07-01\n",
    "2025-07-01\n",
    "2025-07-15\n",
    "2025-07-20\n",
    "IndexError: regexp not matched\n",
    "IndexError: index 2 out of regexp\n",
    "IndexError: index -2 out of regexp\n",
    "IndexError: regexp group 2 not matched\n",
    "IndexError: string not matched\n",
    "IndexError: index 5 out of string\n",
    "IndexError: negative length -1\n",
    "RangeError: -4..-2 out of range\n",
    "RangeError: 4..5 out of range\n",
    "TypeError: no implicit conversion of Integer into String\n",
    "ArgumentError: wrong number of arguments (given 1, expected 2..3)\n",
    "ASCII-8BIT\n",
    "Encoding::CompatibilityError: incompatible character encodings: UTF-8 and EUC-JP\n",
    "atagb\n",
    "first\n",
    "z\n",
    "ztagb\n",
);

#[test]
fn test_strings_element_assignment_execution() {
    let output = run_example("strings/element_assignment.rb");
    assert_eq!(output, STRING_ELEMENT_ASSIGNMENT_OUTPUT);
}

#[test]
fn test_strings_element_assignment_no_parens_execution() {
    let output = run_example("strings/element_assignment_no_parens.rb");
    assert_eq!(output, STRING_ELEMENT_ASSIGNMENT_OUTPUT);
}

/// The expected output of both `strings/inspect_interpolation_marks` variants.
const INSPECT_INTERPOLATION_MARKS_OUTPUT: &str = concat!(
    "\"\\#{total}\"\n",
    "\"\\#$stdout\"\n",
    "\"\\#@count\"\n",
    "\"#plain\"\n",
    "\"\\#{total}\"\n",
    "\"\\#{\\x{A4A2}\"\n",
    "\"\\#$stdout\"\n",
    "\"\\#{total}\"\n",
);

#[test]
fn test_strings_inspect_interpolation_marks_execution() {
    let output = run_example("strings/inspect_interpolation_marks.rb");
    assert_eq!(output, INSPECT_INTERPOLATION_MARKS_OUTPUT);
}

#[test]
fn test_strings_inspect_interpolation_marks_no_parens_execution() {
    let output = run_example("strings/inspect_interpolation_marks_no_parens.rb");
    assert_eq!(output, INSPECT_INTERPOLATION_MARKS_OUTPUT);
}

const MULTIBYTE_BYTESLICES_OUTPUT: &str = concat!(
    "na\u{ef}ve\n",
    "\"na\u{ef}ve\"\n",
    "5\n",
    "#<Encoding:UTF-8>\n",
    "true\n",
    "na\u{ef}ve plan\n",
    "10\n",
    "[\u{2500}]\n",
    "[226, 148, 128]\n",
    "\"\\xC3\"\n",
    "false\n",
    "1\n",
    "\u{feff}# heading\n",
    "[239, 187, 191, 120]\n",
);

#[test]
fn test_strings_multibyte_byteslices_execution() {
    let output = run_example("strings/multibyte_byteslices.rb");
    assert_eq!(output, MULTIBYTE_BYTESLICES_OUTPUT);
}

#[test]
fn test_strings_multibyte_byteslices_parens_execution() {
    let output = run_example("strings/multibyte_byteslices_parens.rb");
    assert_eq!(output, MULTIBYTE_BYTESLICES_OUTPUT);
}

const STRING_SUBCLASS_INITIALIZE: &str = concat!(
    "\"Crate\"\n",
    "\"Shipping::\"\n",
    "\"Shipping::Crate\"\n",
    "QualifiedName\n",
    "true\n",
    "2\n",
);

#[test]
fn test_strings_string_subclass_initialize_execution() {
    let output = run_example("strings/string_subclass_initialize.rb");
    assert_eq!(output, STRING_SUBCLASS_INITIALIZE);
}

#[test]
fn test_strings_string_subclass_initialize_no_parens_execution() {
    let output = run_example("strings/string_subclass_initialize_no_parens.rb");
    assert_eq!(output, STRING_SUBCLASS_INITIALIZE);
}

const GETBYTE_POSITIONS_OUTPUT: &str = concat!(
    "[114, 101, nil, nil]\n",
    "[195, 169, 169, nil]\n",
    "[7, 200, 255, nil, nil]\n",
    "[97, 172, 32, nil]\n",
    "[195, 169, 195]\n",
    "[1, 0, 2]\n",
    "[0, [200], 3, 9]\n",
    "[3, \"b\"]\n",
);

#[test]
fn test_strings_getbyte_positions_execution() {
    let output = run_example("strings/getbyte_positions.rb");
    assert_eq!(output, GETBYTE_POSITIONS_OUTPUT);
}

#[test]
fn test_strings_getbyte_positions_no_parens_execution() {
    let output = run_example("strings/getbyte_positions_no_parens.rb");
    assert_eq!(output, GETBYTE_POSITIONS_OUTPUT);
}

/// The expected output of both `strings/frozen_adjacent_literals` variants.
const FROZEN_ADJACENT_LITERALS_OUTPUT: &str = concat!(
    "\"maintenance window moves to 02:00\"\n",
    "true\n",
    "[\"rates load from the cache\", :deprecated]\n",
    "\"window at 2:00\"\n",
    "false\n",
    "\"at 2:00 sharp\"\n",
);

#[test]
fn test_strings_frozen_adjacent_literals_execution() {
    let output = run_example("strings/frozen_adjacent_literals.rb");
    assert_eq!(output, FROZEN_ADJACENT_LITERALS_OUTPUT);
}

#[test]
fn test_strings_frozen_adjacent_literals_no_parens_execution() {
    let output = run_example("strings/frozen_adjacent_literals_no_parens.rb");
    assert_eq!(output, FROZEN_ADJACENT_LITERALS_OUTPUT);
}

/// The expected output of both `strings/mutable_adjacent_literals` variants.
const MUTABLE_ADJACENT_LITERALS_OUTPUT: &str =
    "\"maintenance window moves to 02:00.\"\n\"window at 2:00\"\n";

#[test]
fn test_strings_mutable_adjacent_literals_execution() {
    let output = run_example("strings/mutable_adjacent_literals.rb");
    assert_eq!(output, MUTABLE_ADJACENT_LITERALS_OUTPUT);
}

#[test]
fn test_strings_mutable_adjacent_literals_no_parens_execution() {
    let output = run_example("strings/mutable_adjacent_literals_no_parens.rb");
    assert_eq!(output, MUTABLE_ADJACENT_LITERALS_OUTPUT);
}

/// The expected output of both `strings/unicode_succ` variants.
const UNICODE_SUCC_OUTPUT: &str = "\"চ\"\n\"শশ\"\n\"١٠\"\n\"ぃ\"\n\"aaa00\"\n\")\\x00\"\n\"\\x01\\x00\"\n\"\"\n31\n[\"aa\"]\n[\"1\", \"2\", \"3\"]\n[\"9\", \"10\", \"11\"]\n[]\n[\"aa\", \"ab\"]\n";

#[test]
fn test_strings_unicode_succ_execution() {
    let output = run_example("strings/unicode_succ.rb");
    assert_eq!(output, UNICODE_SUCC_OUTPUT);
}

#[test]
fn test_strings_unicode_succ_no_parens_execution() {
    let output = run_example("strings/unicode_succ_no_parens.rb");
    assert_eq!(output, UNICODE_SUCC_OUTPUT);
}

/// The expected output of both `strings/stringio_ungetc` variants.
const STRINGIO_UNGETC_OUTPUT: &str = "\"A1234\"\n[0, \"φ34\"]\n[0, \"foo34\"]\n3\n\"φ/\"\n3\n";

#[test]
fn test_strings_stringio_ungetc_execution() {
    let output = run_example("strings/stringio_ungetc.rb");
    assert_eq!(output, STRINGIO_UNGETC_OUTPUT);
}

#[test]
fn test_strings_stringio_ungetc_no_parens_execution() {
    let output = run_example("strings/stringio_ungetc_no_parens.rb");
    assert_eq!(output, STRINGIO_UNGETC_OUTPUT);
}

/// The expected output of both `strings/bytes_kept` variants.
const BYTES_KEPT_OUTPUT: &str = "2\n195\n\"è\"\n1\n#<Encoding:UTF-8>\ntrue\n[195, 169]\n2\ntrue\nfalse\n[255, 169]\n\"abé\"\n#<Encoding:UTF-8>\n\"aé\"\ntrue\n";

#[test]
fn test_strings_bytes_kept_execution() {
    let output = run_example("strings/bytes_kept.rb");
    assert_eq!(output, BYTES_KEPT_OUTPUT);
}

#[test]
fn test_strings_bytes_kept_no_parens_execution() {
    let output = run_example("strings/bytes_kept_no_parens.rb");
    assert_eq!(output, BYTES_KEPT_OUTPUT);
}

#[test]
fn changing_a_chilled_literal_warns_through_warning_warn_as_deprecated() {
    let output = run_example("strings/chilled_literal_warning_goes_through_warning_warn.rb");
    assert_eq!(
        output,
        ":deprecated: warning: literal string will be frozen in the future (run with --debug-frozen-string-literal for more information)\n\"crates\"\n"
    );
}

#[test]
fn an_integer_format_directive_takes_an_object_answering_to_int_through_method_missing() {
    let output = run_example("strings/format_integer_from_an_object_with_to_int.rb");
    assert_eq!(output, "3\n3\n0\n00000\n7\n");
}

#[test]
fn succ_stops_a_carry_at_a_separator_between_a_letter_and_a_digit() {
    let output = run_example("strings/succ_carries_past_an_underscore.rb");
    assert_eq!(
        output,
        concat!(
            "\"Collision_10\"\n\"Collision_100\"\n\"az_10\"\n\"a-10\"\n",
            "\"Zz_10\"\n\"2.0\"\n\"-10\"\n\"b_\"\n"
        )
    );
}

#[test]
fn a_gsub_bang_block_reads_the_match_through_the_last_match_global() {
    let output = run_example("strings/gsub_bang_block_last_match.rb");
    assert_eq!(
        output,
        "\"due TODAY and FRIDAY\"\n\"due <today>\"\n\"Due [2026-11-01]\"\n"
    );
}

#[test]
fn string_to_r_reads_the_rational_the_string_starts_with() {
    let output = run_example("strings/string_to_r_reads_a_leading_rational.rb");
    assert_eq!(
        output,
        "12abc (12/1)\n1.5e2 (150/1)\n-0.25.1 (-1/4)\n1_000.5 (2001/2)\nx (0/1)\n1.2/3 (2/5)\n1/3.5 (2/7)\n.5 (1/2)\n5. (5/1)\n1/1e1 (1/10)\n3/x (3/1)\n1e (1/1)\n1e+ (1/1)\n2e-1 (1/5)\n1__0 (1/1)\n_1 (0/1)\n1_ (1/1)\n-.5 (-1/2)\n+3 (3/1)\n1/-2 (1/1)\n1/+2 (1/1)\n1.5/2.5 (3/5)\n0x10 (0/1)\n1/2/3 (1/2)\n1e2/1e1 (10/1)\n1.5.5 (3/2)\n1/2e (1/2)\n0.5.12 (1/2)\n(1/3)\n(1/1)\n\"divided by 0\"\n"
    );
}

#[test]
fn force_encoding_reads_the_bytes_a_binary_match_cut_out() {
    let output = run_example("strings/force_encoding_after_binary_gsub.rb");
    assert_eq!(
        output,
        "#<Encoding:BINARY (ASCII-8BIT)>\n12\n\"☃ snow\\\"man\"\ntrue\n\"☃ snow\\\"man\"\nnil\n\"☃ snow\"\n\"☃\"\n[[\"* \", #<Encoding:BINARY (ASCII-8BIT)>, 2]]\n3\n\"☃\"\n\"☃\"\n"
    );
}

#[test]
fn the_pieces_of_a_binary_match_stay_binary() {
    let output = run_example("strings/binary_match_pieces_stay_binary.rb");
    assert_eq!(
        output,
        "[#<Encoding:BINARY (ASCII-8BIT)>, #<Encoding:BINARY (ASCII-8BIT)>]\n[#<Encoding:BINARY (ASCII-8BIT)>, #<Encoding:BINARY (ASCII-8BIT)>]\n[#<Encoding:BINARY (ASCII-8BIT)>, #<Encoding:BINARY (ASCII-8BIT)>]\n[#<Encoding:BINARY (ASCII-8BIT)>, #<Encoding:BINARY (ASCII-8BIT)>]\n[#<Encoding:BINARY (ASCII-8BIT)>, #<Encoding:BINARY (ASCII-8BIT)>]\n"
    );
}

#[test]
fn length_rindex_and_slices_read_each_encoding_by_its_characters() {
    let output = run_example("strings/length_rindex_and_slices_by_encoding.rb");
    assert_eq!(
        output,
        "100000\n69\n70\n99929\n12\n7\n\"café\"\n\"au lait\"\n5\n2\n\"\\xC3\\xA9\"\n#<Encoding:BINARY (ASCII-8BIT)>\n2\n[98, 0]\n1429\n\"aaaa aaaa aaaa aaaa aaaa aaaa aaaa aaaa aaaa aaaa aaaa aaaa aaaa aaaa\"\n40\n"
    );
}

#[test]
fn gsub_leaves_the_last_match_in_last_match_for_every_replacement_kind() {
    let output = run_example("strings/gsub_last_match_by_replacement_kind.rb");
    assert_eq!(
        output,
        "\"1a 2b 3c\"\n\"c3\"\n\"a1 b2 \"\n\"1a 2b 3c\"\n\"c3\"\n\"A1 B2 C3\"\n[\"a\", \"b\", \"c\"]\n\"c\"\n\"a1 b2 c3\"\nnil\n250000\n"
    );
}

#[test]
fn a_to_s_answering_no_string_leaves_the_default_form_in_joins_and_interpolations() {
    let output = run_example("strings/join_and_interpolation_when_to_s_answers_no_string.rb");
    assert_eq!(
        output,
        "\"#<Class:ID>::inner\"\n\"#<Object:ID>\"\n\"#<Object:ID>\"\n"
    );
}

#[test]
fn joining_text_in_incompatible_encodings_raises_naming_both() {
    let output = run_example("strings/joining_text_in_incompatible_encodings.rb");
    assert_eq!(
        output,
        "\"incompatible character encodings: UTF-8 and BINARY (ASCII-8BIT)\"\n\"incompatible character encodings: BINARY (ASCII-8BIT) and UTF-8\"\n\"incompatible character encodings: UTF-8 and BINARY (ASCII-8BIT)\"\n\"incompatible character encodings: UTF-8 and BINARY (ASCII-8BIT)\"\n\"incompatible character encodings: UTF-8 and BINARY (ASCII-8BIT)\"\n"
    );
}

#[test]
fn a_string_io_writes_text_it_cannot_join_as_its_bytes() {
    let output = run_example("strings/string_io_writes_binary_text_as_bytes.rb");
    assert_eq!(
        output,
        "#<Encoding:UTF-8>\n54\n#<Encoding:BINARY (ASCII-8BIT)>\n#<Encoding:BINARY (ASCII-8BIT)>\n#<Encoding::CompatibilityError: incompatible character encodings: UTF-8 and BINARY (ASCII-8BIT)>\n#<Encoding:UTF-8>\n"
    );
}

#[test]
fn a_string_subclass_instance_matches_a_pattern_as_its_string() {
    let output = run_example("strings/matching_a_string_subclass.rb");
    assert_eq!(
        output,
        "0\nnil\n2\n2\nfalse\n#<MatchData \"item\">\n5\ntype mismatch: String given\n"
    );
}

#[test]
fn a_large_binary_body_reads_and_splits_on_a_pattern_with_a_limit() {
    let output = run_example("io/string_io_reads_a_large_binary_body.rb");
    assert_eq!(
        output,
        concat!(
            "4000000\n#<Encoding:BINARY (ASCII-8BIT)>\nnil\nfalse\n3\n4097\n",
            "[\"a=1&\", \"a=1&\"]\n",
        )
    );
}

#[test]
fn the_standard_output_writes_a_binary_string_as_its_bytes() {
    let output = run_example("io/standard_output_writes_a_binary_string_as_its_bytes.rb");
    assert_eq!(output, "[234, 1, 255, 254, 195, 169]\n");
}

#[test]
fn a_copy_of_a_binary_string_writes_its_own_bytes_to_a_pipe() {
    let output = run_example("io/pipe_writes_a_binary_string_copy_as_its_bytes.rb");
    assert_eq!(output, "[227, 129, 130]\n");
}

#[test]
fn string_io_counts_bytes_and_reads_on_from_inside_a_character() {
    let output = run_example("io/string_io_reads_bytes_from_inside_a_character.rb");
    assert_eq!(
        output,
        concat!(
            "15\n",
            "\"\\xE3\\x81\\x93\\xE3\"\n",
            "4\n",
            "\"\\x82\\x93\\xE3\\x81\\xAB\\xE3\\x81\\xA1\\xE3\\x81\\xAF\"\n",
            "\"こんにちは\"\n",
        )
    );
}

#[test]
fn count_reads_ranges_in_binary_text() {
    let output = run_example("strings/count_reads_ranges_in_binary_text.rb");
    assert_eq!(
        output,
        concat!(
            "6\n",
            "5\n",
            "2\n",
            "4\n",
            "[80, 111, 107, 233, 109, 111, 110]\n",
            "#<Encoding:BINARY (ASCII-8BIT)>\n",
            "\"UG9r6W1vbg==\\n\"\n",
            "true\n",
            "[80, 111, 107, 233, 109, 111, 110]\n",
        )
    );
}

#[test]
fn string_new_keeps_the_bytes_it_is_given() {
    let output = run_example("strings/string_new_keeps_the_bytes_it_is_given.rb");
    assert_eq!(
        output,
        concat!(
            "[80, 111, 107, 233, 109, 111, 110]\n",
            "[80, 111, 107, 233, 109, 111, 110]\n",
            "false\n",
            "[80, 111, 107, 233, 109, 111, 110]\n",
            "#<Encoding:BINARY (ASCII-8BIT)>\n",
        )
    );
}

#[test]
fn percent_strings_delimited_by_spaces() {
    let output = run_example("strings/percent_strings_delimited_by_spaces.rb");
    assert_eq!(output, "\"records\"\n\"records\"\n1\n1\n");
}

#[test]
fn heredocs_keep_a_single_blank_line() {
    let output = run_example("strings/heredocs_keep_a_single_blank_line.rb");
    assert_eq!(output, "\"\\n\"\n\"\\n\\n\"\n\"a\\n\\n\"\n\"\"\n");
}

#[test]
fn scrub_keeps_the_characters_it_can_read() {
    let output = run_example("strings/scrub_keeps_the_characters_it_can_read.rb");
    assert_eq!(
        output,
        "[195, 169, 239, 191, 189]\n\"b/é\u{fffd}.rb\"\n[176, 161, 63]\n[97, 63, 63]\n"
    );
}

#[test]
fn percent_strings_read_unicode_escapes() {
    let output = run_example("strings/percent_strings_read_unicode_escapes.rb");
    assert_eq!(
        output,
        "\"\\\"b/é\\\\377.rb\\\"\"\n\"aéAb\"\n\"é\"\n[\"é\", \"b\"]\n\"€\"\n"
    );
}

#[test]
fn string_subclasses_answer_to_sym() {
    let output = run_example("strings/string_subclasses_answer_to_sym.rb");
    assert_eq!(output, ":test\n[:default, :test]\n");
}

#[test]
fn test_strings_percent_literals_inside_interpolation_execution() {
    let output = run_example("strings/percent_literals_inside_interpolation.rb");
    assert_eq!(
        output,
        concat!(
            "\"concat('it', \\\"'\\\", 's')\"\n",
            "\"a y b\"\n\"a pq b\"\n\"a nested {braces} b\"\n\"nested x}\"\n\"remainder 1\"\n",
        )
    );
}

#[test]
fn test_strings_heredoc_inside_interpolation_execution() {
    let output = run_example("strings/heredoc_inside_interpolation.rb");
    assert_eq!(
        output,
        concat!(
            "test/test_helper.rb:\n# test/test_helper.rb\n",
            "class ActiveSupport::TestCase\n  parallelize_teardown { SimpleCov.result }\nend\n",
            ":after\n\"before heredoc line\\n middle\"\n",
            "\"window: maintenance \\\"moves\\\" to 02:00 2026-11 \\\\ done (2026-11)\"\n",
            "20\n",
        )
    );
}

#[test]
fn test_strings_percent_q_escapes_execution() {
    let output = run_example("strings/percent_q_escapes.rb");
    assert_eq!(
        output,
        concat!(
            "\"<<\\\"EOS\\n\\nEOS\\n\"\n\"ab\"\n\"dw\"\n\"a}b\"\n",
            "[1, 2, 225]\n[255, 254]\nfalse\ntrue\nfalse\n",
        )
    );
}

#[test]
fn test_unary_plus_copy_keeps_bytes_that_are_no_characters() {
    let output = run_example("strings/unary_plus_keeps_bytes.rb");
    assert_eq!(
        output,
        "[170]\n[170]\n[194, 170]\n[99, 97, 102, 195, 169]\n"
    );
}

#[test]
fn test_literals_inside_interpolation_follow_the_frozen_string_literal_comment() {
    let output = run_example("strings/frozen_literals_inside_interpolation.rb");
    assert_eq!(
        output,
        concat!(
            "\"true\"\n",
            "\"true\"\n",
            "\"true\"\n",
            "\"true\\n\"\n",
            ":true\n"
        )
    );
}

#[test]
fn test_adjacent_frozen_literals_holding_bytes_join_into_one() {
    let output = run_example("strings/adjacent_frozen_literals_holding_bytes.rb");
    assert_eq!(
        output,
        "32\n#<Encoding:UTF-8>\nfalse\n15\n17\n32\n32\n2\n[228, 227]\n4\n7\ntrue\n6\ntrue\n"
    );
}

#[test]
fn binary_strings_append_and_cut_bytes_as_they_are() {
    let output = run_example("strings/binary_append_and_slice_bang.rb");
    assert_eq!(
        output,
        concat!(
            "\"\\xFF\\x00abc\\xE2\\x82\\xACde\"\n",
            "#<Encoding:BINARY (ASCII-8BIT)>\n",
            "10\n",
            "\"\\xC3\\xA9\"\n",
            "#<Encoding:BINARY (ASCII-8BIT)>\n",
            "\"ab\\xFFcd\\x80\"\n",
            "#<Encoding:BINARY (ASCII-8BIT)>\n",
            "\"\\xFF\\x01\\xFF\\x01\"\n",
            "\"\\x00\\x01\"\n",
            "\"\\x02\\x03\\x04\\x05\"\n",
            "\"\\x04\\x05\"\n",
            "\"\\x02\\x03\"\n",
            "\"\"\n",
            "\"\\x02\\x03\"\n",
            "nil\n",
            "\"\\x02\\x03\"\n",
            "nil\n",
            "\"\\x02\\x03\"\n",
            "nil\n",
            "\"\\x02\\x03\"\n",
            "\"\"\n",
            "\"\\x02\\x03\"\n",
            "#<Encoding:BINARY (ASCII-8BIT)>\n",
            "\"\"\n",
            "\"él\"\n",
            "\"hlo\"\n",
        )
    );
}

#[test]
fn test_strings_broken_utf8_characters_execution() {
    let output = run_example("strings/broken_utf8_characters.rb");
    assert_eq!(
        output,
        concat!(
            "[159]\n",
            "[159, 97]\n",
            "[255, 159]\n",
            "[159, 145, 141, 97, 98]\n",
            "[[159], [145], [141], [97], [98]]\n",
            "[[240], [159], [145]]\n",
            "[[255], [254], [97], [195]]\n",
            "[[\"é\", #<Encoding:UTF-8>, true], [\"\\x9F\", #<Encoding:UTF-8>, false], [\"a\", #<Encoding:UTF-8>, true]]\n",
        )
    );
}

#[test]
fn appending_text_in_a_dummy_encoding_to_an_empty_string_takes_its_encoding() {
    let output = run_example("strings/append_text_in_a_dummy_encoding.rb");
    assert_eq!(
        output,
        concat!(
            "[#<Encoding:ISO-2022-JP (dummy)>, 12]\n",
            "[#<Encoding:ISO-2022-JP (dummy)>, 12]\n",
            "[#<Encoding:UTF-16LE>, 4]\n",
            "[#<Encoding:ISO-8859-1>, 2]\n",
            "[#<Encoding:UTF-8>, 2]\n",
            "Encoding::CompatibilityError\n",
        )
    );
}

#[test]
fn sub_bang_answers_the_string_when_the_match_puts_back_what_it_found() {
    let output = run_example("strings/sub_bang_rules_in_order.rb");
    assert_eq!(
        output,
        "\"wives\"\n\"wives\"\n\"wolves\"\n\"cats\"\n\"wives\"\nnil\n"
    );
}

#[test]
fn test_strings_bytesplice_string_like_execution() {
    let output = run_example("strings/bytesplice_string_like.rb");
    assert_eq!(
        output,
        "\"<b>hello\"\n\"xyhello\"\n\"hello!\"\nMarkedString\n\"no implicit conversion of Integer into String\"\n"
    );
}

#[test]
fn test_strings_string_subclass_to_s_returning_itself_execution() {
    let output = run_example("strings/string_subclass_to_s_returning_itself.rb");
    assert_eq!(
        output,
        "\"foo <br/> bar\"\n\"foo <br/> bar\"\n\"a<br/>b\"\n\"<br/>\"\n"
    );
}

#[test]
fn test_strings_searching_text_with_invalid_bytes_execution() {
    let output = run_example("strings/searching_text_with_invalid_bytes.rb");
    assert_eq!(
        output,
        "false\ntrue\n1\ntrue\nfalse\ntrue\ntrue\nfalse\nfalse\nfalse\nfalse\nfalse\nfalse\nfalse\nfalse\nnil\n"
    );
}

#[test]
fn test_strings_indic_grapheme_clusters_execution() {
    let output = run_example("strings/indic_grapheme_clusters.rb");
    assert_eq!(
        output,
        "[1, [3]]\n[1, [4]]\n[1, [4]]\n[1, [4]]\n[2, [2, 1]]\n[1, [2]]\n1\n"
    );
}

#[test]
fn a_digit_after_hash_dollar_dash_leaves_the_text_uninterpolated() {
    let output = run_example("strings/short_interpolation_of_dash_globals.rb");
    assert_eq!(
        output,
        concat!(
            "\"argh+!\\#$-123_|&^`~.jpg\"\n",
            "\"a\\#$-0x\"\n",
            "\"asetb\"\n",
            "\"a\\#$-\"\n",
            "\"ax\"\n",
            "\"a\\#@1\"\n",
            "\"a\\#@@1x\"\n",
        )
    );
}

#[test]
fn a_substitution_block_returning_a_string_subclass_writes_its_characters() {
    let output = run_example("strings/gsub_block_returning_a_string_subclass.rb");
    assert_eq!(output, "\"b-b\"\n\"c-c\"\n\"d-a\"\n\"e-e\"\n");
}

#[test]
fn heredoc_lines_ending_in_carriage_return_and_newline_end_in_newline() {
    let output = run_example("strings/heredoc_body_with_carriage_returns.rb");
    assert_eq!(
        output,
        "\"Hey\\r\\n\"\n\"Hey\\nJoe\\n\"\n\"Hey\\nJoe\\rx\\n\"\n\"Hey\\r\\n\"\n\"Hey\\n\"\n\"Hey 2\"\n"
    );
}
