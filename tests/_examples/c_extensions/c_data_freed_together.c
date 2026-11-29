#include "ruby.h"

static int parents_freed = 0;
static int children_freed = 0;
static int children_freed_cleared = 0;

static void free_child(void *data) {
  if (data) {
    children_freed++;
  } else {
    children_freed_cleared++;
  }
}

static const rb_data_type_t child_type = {
  .wrap_struct_name = "child",
  .function = { .dfree = free_child },
  .flags = RUBY_TYPED_FREE_IMMEDIATELY,
};

typedef struct { VALUE child; } parent_data;

/* The parent forgets its child as it goes, writing to the child's object,
   which the same collection frees, the way markly's tree does. */
static void free_parent(void *data) {
  parent_data *parent = data;
  if (parent->child != Qnil) {
    RTYPEDDATA_DATA(parent->child) = NULL;
  }
  parents_freed++;
  xfree(parent);
}

static const rb_data_type_t parent_type = {
  .wrap_struct_name = "parent",
  .function = { .dfree = free_parent },
  .flags = RUBY_TYPED_FREE_IMMEDIATELY,
};

/* With the child made first it is freed first, and with the parent made
   first the parent clears the child's pointer before the child is freed. */
static VALUE make_pair(VALUE self, VALUE child_first) {
  parent_data *data = ALLOC(parent_data);
  data->child = Qnil;
  VALUE child = Qnil;
  if (RTEST(child_first)) {
    child = TypedData_Wrap_Struct(rb_cObject, &child_type, (void *)1);
  }
  TypedData_Wrap_Struct(rb_cObject, &parent_type, data);
  if (!RTEST(child_first)) {
    child = TypedData_Wrap_Struct(rb_cObject, &child_type, (void *)1);
  }
  data->child = child;
  return Qnil;
}
static VALUE freed(VALUE self) {
  return rb_ary_new_from_args(3, INT2FIX(parents_freed), INT2FIX(children_freed), INT2FIX(children_freed_cleared));
}

void Init_c_data_freed_together(void) {
  VALUE module = rb_define_module("CDataFreedTogether");
  rb_define_module_function(module, "make_pair", make_pair, 1);
  rb_define_module_function(module, "freed", freed, 0);
}
