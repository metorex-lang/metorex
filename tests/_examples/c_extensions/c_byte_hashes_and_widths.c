#include "ruby.h"
#include "ruby/encoding.h"

static VALUE same_hash(VALUE self, VALUE first, VALUE second, VALUE seed) {
  st_index_t left = st_hash(RSTRING_PTR(first), RSTRING_LEN(first), NUM2ULONG(seed));
  st_index_t right = st_hash(RSTRING_PTR(second), RSTRING_LEN(second), NUM2ULONG(seed));
  return left == right ? Qtrue : Qfalse;
}
static VALUE seeds_differ(VALUE self, VALUE text) {
  st_index_t first = st_hash(RSTRING_PTR(text), RSTRING_LEN(text), 1);
  st_index_t second = st_hash(RSTRING_PTR(text), RSTRING_LEN(text), 2);
  return first != second ? Qtrue : Qfalse;
}
static VALUE widths(VALUE self, VALUE string) {
  rb_encoding *encoding = rb_enc_get(string);
  return rb_ary_new_from_args(2, INT2FIX(rb_enc_mbminlen(encoding)), INT2FIX(rb_enc_mbmaxlen(encoding)));
}

void Init_c_byte_hashes_and_widths(void) {
  VALUE cls = rb_define_class("CByteHashesAndWidths", rb_cObject);
  rb_define_method(cls, "same_hash?", same_hash, 3);
  rb_define_method(cls, "seeds_differ?", seeds_differ, 1);
  rb_define_method(cls, "widths", widths, 1);
}
