#include "ruby.h"

static VALUE long_long(VALUE self, VALUE value) { return LL2NUM(RB_NUM2LL(value) + 1); }
static VALUE unsigned_long_long(VALUE self, VALUE value) { return ULL2NUM(RB_NUM2ULL(value) + 1); }
static VALUE symbol_round_trip(VALUE self, VALUE symbol) { return RB_ID2SYM(RB_SYM2ID(symbol)); }
static VALUE int_number(VALUE self) { return RB_INT2NUM(-7); }
static VALUE process_id(VALUE self, VALUE value) { return PIDT2NUM(NUM2PIDT(value) * 2); }
static VALUE string_to_integer(VALUE self, VALUE string, VALUE base, VALUE strict) {
  return rb_str_to_inum(string, FIX2INT(base), RTEST(strict));
}
static VALUE to_float(VALUE self, VALUE value) { return rb_to_float(value); }
static VALUE literals(VALUE self) {
  return rb_ary_new_from_args(3, rb_utf8_str_new_lit("caf\xc3\xa9"), rb_utf8_str_new_literal("plain"),
                              rb_usascii_str_new_literal("ascii"));
}
static VALUE frozen_copy(VALUE self, VALUE string) { return rb_str_dup_frozen(string); }

void Init_c_conversion_macros(void) {
  VALUE cls = rb_define_class("CConversionMacros", rb_cObject);
  rb_define_method(cls, "long_long", long_long, 1);
  rb_define_method(cls, "unsigned_long_long", unsigned_long_long, 1);
  rb_define_method(cls, "symbol_round_trip", symbol_round_trip, 1);
  rb_define_method(cls, "int_number", int_number, 0);
  rb_define_method(cls, "process_id", process_id, 1);
  rb_define_method(cls, "string_to_integer", string_to_integer, 3);
  rb_define_method(cls, "to_float", to_float, 1);
  rb_define_method(cls, "literals", literals, 0);
  rb_define_method(cls, "frozen_copy", frozen_copy, 1);
}
