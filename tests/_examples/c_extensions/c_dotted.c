#include "ruby.h"

static VALUE started(VALUE self) { return rb_str_new_cstr("started"); }

void Init_c_dotted(void) {
  VALUE module = rb_define_module("CDotted");
  rb_define_module_function(module, "started", started, 0);
}
