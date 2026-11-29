#include "ruby.h"

static VALUE init_copy(VALUE self, VALUE copy, VALUE original) {
  return OBJ_INIT_COPY(copy, original) ? Qtrue : Qfalse;
}
static VALUE fiber_class(VALUE self) { return rb_cFiber; }
static VALUE is_fiber(VALUE self, VALUE object) { return rb_obj_is_fiber(object); }
static VALUE written(VALUE self, VALUE io) {
  VALUE values[2] = {rb_str_new_cstr("first"), INT2FIX(2)};
  VALUE format[3] = {rb_str_new_cstr("%s-%d|"), rb_str_new_cstr("third"), INT2FIX(3)};
  rb_io_puts(2, values, io);
  rb_io_print(2, values, io);
  rb_io_printf(3, format, io);
  rb_io_addstr(io, rb_str_new_cstr("added"));
  rb_update_max_fd(0);
  return io;
}
static VALUE configured(VALUE self) {
#ifdef HAVE_CONFIGURED_CHECK
  return Qtrue;
#else
  return Qfalse;
#endif
}

void Init_c_copies_fibers_and_output(void) {
  VALUE cls = rb_define_class("CCopiesFibersAndOutput", rb_cObject);
  rb_define_method(cls, "init_copy", init_copy, 2);
  rb_define_method(cls, "fiber_class", fiber_class, 0);
  rb_define_method(cls, "fiber?", is_fiber, 1);
  rb_define_method(cls, "written", written, 1);
  rb_define_method(cls, "configured?", configured, 0);
}
