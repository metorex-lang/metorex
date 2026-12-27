#include <signal.h>
#include <sys/time.h>
#include "ruby.h"
#include "ruby/debug.h"

static VALUE ran_jobs;
static rb_postponed_job_handle_t job;
static VALUE allocations_seen;
static VALUE allocation_trace;

static void record_job(void *data) { rb_ary_push(ran_jobs, rb_str_new_cstr((const char *)data)); }

static void signalled(int number) { rb_postponed_job_trigger(job); }

static VALUE frames(VALUE self, VALUE start) {
  VALUE buffer[16];
  int lines[16];
  int count = rb_profile_frames(FIX2INT(start), 16, buffer, lines);
  VALUE answer = rb_ary_new();
  for (int at = 0; at < count; at++) {
    rb_ary_push(answer, rb_ary_new_from_args(4, rb_profile_frame_full_label(buffer[at]), rb_profile_frame_first_lineno(buffer[at]),
                                             INT2FIX(lines[at]), FIXNUM_P(buffer[at]) ? Qtrue : Qfalse));
  }
  return answer;
}
static VALUE frame_file(VALUE self) {
  VALUE buffer[1];
  rb_profile_frames(0, 1, buffer, NULL);
  return rb_ary_new_from_args(2, rb_profile_frame_path(buffer[0]), rb_profile_frame_absolute_path(buffer[0]));
}
static VALUE trigger(VALUE self) {
  rb_postponed_job_trigger(job);
  return Qnil;
}
static VALUE register_one(VALUE self) {
  return INT2FIX(rb_postponed_job_register_one(0, record_job, (void *)"registered"));
}
static VALUE catch_usr2(VALUE self) {
  signal(SIGUSR2, signalled);
  return Qnil;
}
static VALUE jobs(VALUE self) { return ran_jobs; }

static void count_allocation(VALUE trace, void *data) {
  rb_trace_arg_t *argument = rb_tracearg_from_tracepoint(trace);
  if (rb_tracearg_event_flag(argument) == RUBY_INTERNAL_EVENT_NEWOBJ) {
    allocations_seen = LONG2NUM(NUM2LONG(allocations_seen) + 1);
  }
}
static VALUE count_allocations(VALUE self) {
  allocations_seen = INT2FIX(0);
  rb_tracepoint_enable(allocation_trace);
  rb_yield(Qnil);
  rb_tracepoint_disable(allocation_trace);
  return allocations_seen;
}
static VALUE during_gc(VALUE self) { return rb_during_gc() ? Qtrue : Qfalse; }

static int tally(st_data_t *key, st_data_t *value, st_data_t argument, int existing) {
  *value = existing ? *value + argument : argument;
  return *value > 5 ? ST_DELETE : ST_CONTINUE;
}
static VALUE updated(VALUE self) {
  st_table *table = st_init_numtable();
  VALUE answer = rb_ary_new();
  rb_ary_push(answer, INT2FIX(st_update(table, 1, tally, 2)));
  rb_ary_push(answer, INT2FIX(st_update(table, 1, tally, 3)));
  st_data_t held = 0;
  rb_ary_push(answer, INT2FIX(st_lookup(table, 1, &held) ? (int)held : -1));
  rb_ary_push(answer, INT2FIX(st_update(table, 1, tally, 4)));
  rb_ary_push(answer, INT2FIX(st_lookup(table, 1, &held)));
  st_free_table(table);
  return answer;
}

static VALUE sampled_buffer[16];
static volatile int sampled_count = -1;
static volatile int profiling_signals = 0;

static void profiling_signal(int number) {
  if (++profiling_signals == 3) {
    sampled_count = rb_profile_frames(0, 16, sampled_buffer, NULL);
  }
}
static void arm_profiling_timer(long microseconds) {
  struct itimerval timer = {{0, microseconds}, {0, microseconds}};
  setitimer(ITIMER_PROF, &timer, NULL);
}
static VALUE start_sampling(VALUE self) {
  sampled_count = -1;
  profiling_signals = 0;
  signal(SIGPROF, profiling_signal);
  arm_profiling_timer(1000);
  return Qnil;
}
static VALUE sampled(VALUE self) { return sampled_count >= 0 ? Qtrue : Qfalse; }
static VALUE stop_sampling(VALUE self) {
  arm_profiling_timer(0);
  signal(SIGPROF, SIG_DFL);
  VALUE answer = rb_ary_new();
  for (int at = 0; at < sampled_count; at++) {
    rb_ary_push(answer, rb_profile_frame_full_label(sampled_buffer[at]));
  }
  return answer;
}

void Init_c_profiling(void) {
  ran_jobs = rb_ary_new();
  rb_global_variable(&ran_jobs);
  allocations_seen = INT2FIX(0);
  rb_global_variable(&allocations_seen);
  job = rb_postponed_job_preregister(0, record_job, (void *)"triggered");
  allocation_trace = rb_tracepoint_new(Qnil, RUBY_INTERNAL_EVENT_NEWOBJ, count_allocation, NULL);
  rb_global_variable(&allocation_trace);
  VALUE module = rb_define_module("CProfiling");
  rb_define_module_function(module, "frames", frames, 1);
  rb_define_module_function(module, "frame_file", frame_file, 0);
  rb_define_module_function(module, "trigger", trigger, 0);
  rb_define_module_function(module, "register_one", register_one, 0);
  rb_define_module_function(module, "catch_usr2", catch_usr2, 0);
  rb_define_module_function(module, "jobs", jobs, 0);
  rb_define_module_function(module, "count_allocations", count_allocations, 0);
  rb_define_module_function(module, "during_gc?", during_gc, 0);
  rb_define_module_function(module, "updated", updated, 0);
  rb_define_module_function(module, "start_sampling", start_sampling, 0);
  rb_define_module_function(module, "sampled?", sampled, 0);
  rb_define_module_function(module, "stop_sampling", stop_sampling, 0);
}
