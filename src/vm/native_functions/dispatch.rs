// Which function a name stands for. Every arm hands the call on to a method
// of its own, grouped into the modules beside this one.

use super::*;
use crate::object::{OptionView, View};

impl VirtualMachine {
    /// Call a native function by name.
    pub(crate) fn call_native_function(
        &mut self,
        name: &str,
        arguments: Vec<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        let entered = self.enter_native_frame(None, name, position);
        let answered = self.call_native_function_body(name, arguments, position);
        self.leave_native_call(entered, position, &answered);
        answered
    }

    fn call_native_function_body(
        &mut self,
        name: &str,
        arguments: Vec<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        // The receiver the call was written with reaches the function invoked
        // here and no further, so a function that runs code of its own does
        // not hand it on to whatever that code calls.
        let invoked_with = self.kernel_function_receiver.take();
        match name {
            "private" | "public" | "protected" => self.apply_visibility(name, arguments, position),
            "private_constant" | "public_constant" | "deprecate_constant" => {
                self.apply_constant_visibility(name, arguments)
            }
            "module_function" => self.apply_module_function(arguments, position),
            "private_class_method" | "public_class_method" => {
                self.apply_class_method_visibility(name, arguments, position)
            }
            "noop_with_block" => {
                self.pending_block.take();
                Ok(Object::Nil)
            }
            "freeze" => self.freeze_value(),
            "lambda" => self.make_lambda(position),
            "proc" => self.make_proc(position),
            "__end_once__" => self.end_once(position),
            "at_exit" => self.register_at_exit(position),
            "using" => self.use_refinement(arguments, position),
            "warn" => self.kernel_warn(arguments, position),
            // `trap` is Kernel's name for `Signal.trap`.
            "trap" => self.install_signal_trap(&arguments, position),
            "sprintf" => self.format_string(arguments, position),
            "__method__" | "__callee__" => self.running_method_name(name),
            "caller" => self.caller_backtrace(arguments, position),
            "caller_locations" => self.caller_location_list(arguments, position),
            "binding_kernel" => self.kernel_binding(position),
            "top_level_to_s" => Ok(Object::string("main".to_string())),
            "define_method" => self.define_top_level_method(arguments, position),
            "rand" => self.random_draw(arguments, position),
            "trace_var" => self.trace_global(arguments, position),
            "untrace_var" => self.untrace_global(arguments, position),
            "srand" => self.seed_generator(arguments, position),
            "sleep" => self.sleep_for(arguments, position),
            "__timeout_open__" => self.open_timeout(arguments, position),
            "__continuation_site__" => Ok(self.continuation_site()),
            "__continuation_resumed__" => Ok(self.continuation_resumed(&arguments)),
            "__continuation_resume__" => self.continuation_resume(&arguments, position),
            "__singleton_given__" => Ok(Object::Bool(
                arguments
                    .first()
                    .is_some_and(|given| self.singleton_given(given)),
            )),
            "__undef__" => self.undefine_in_definee(arguments, position),
            "iterator?" => Ok(self.iterator_query(position)),
            // Ruby leaves the choice of instance variables to the default
            // `inspect` unless a class says otherwise.
            "instance_variables_to_inspect" => Ok(Object::Nil),
            // The names `require` finds a library metorex carries under,
            // which did_you_mean suggests from alongside the load path.
            // The source of a program given on the command line or on
            // standard input, which has no file to read it back from.
            "__console_mode_get__"
            | "__console_mode_set__"
            | "__console_mode_change__"
            | "__console_mode_query__"
            | "__console_winsize__"
            | "__console_set_winsize__"
            | "__console_flush__"
            | "__console_beep__"
            | "__console_ttyname__" => self.call_console_function(name, &arguments),
            "__prism_version__"
            | "__prism_serialize__"
            | "__prism_serialize_stream__"
            | "__prism_parse_success__"
            | "__prism_errors__"
            | "__prism_string_query__" => self.call_prism_function(name, &arguments, position),
            "__prism_serialization_version__" | "__prism_load_node__" | "__prism_load_tokens__" => {
                self.call_prism_loading_function(name, &arguments, position)
            }
            // The files other than its library a bundled gem metorex carries
            // reads, each as its path under the gem's directory and its text.
            "__carried_gem_data__" => {
                let gem = match arguments.first().view() {
                    Some(View::String(named)) => named.as_str().to_string(),
                    _ => String::new(),
                };
                let prefix = format!("{gem}/");
                Ok(Object::array(
                    crate::vm::stdlib::gem_data()
                        .filter_map(|(path, text)| {
                            let under = path.strip_prefix(&prefix)?;
                            Some(Object::array(vec![
                                Object::string(under.to_string()),
                                Object::string(text.to_string()),
                            ]))
                        })
                        .collect(),
                ))
            }
            "__embedded_library_names__" => Ok(Object::array(
                crate::vm::stdlib::embedded_library_names()
                    .map(|name| Object::string(name.to_string()))
                    .collect(),
            )),
            // A class whose instances cannot be made, as C's
            // `rb_undef_alloc_func` says of one.
            "__undefine_allocator__" => {
                if let Some(View::Class(class)) = arguments.first().view() {
                    class.set_class_var(crate::vm::capi::data_allocator_var(), Object::Int(0));
                }
                Ok(Object::Nil)
            }
            // An instance of a class whose allocator is undefined, which the
            // core library makes for itself.
            "__allocate_instance__" => match arguments.first().view() {
                Some(View::Class(class)) => self.allocate_instance(&Rc::clone(class), position),
                _ => Ok(Object::Nil),
            },
            // The converter behind RubyVM::AbstractSyntaxTree, read the
            // first time a program asks for a syntax tree.
            "__load_abstract_syntax_tree__" => {
                self.run_embedded_library(
                    "abstract_syntax_tree",
                    include_str!("../stdlib/abstract_syntax_tree.rb"),
                )?;
                Ok(Object::Nil)
            }
            // The converter behind RubyVM::InstructionSequence, read the first
            // time a program compiles one.
            "__load_instruction_sequence__" => {
                self.run_embedded_library(
                    "instruction_sequence",
                    include_str!("../stdlib/instruction_sequence.rb"),
                )?;
                Ok(Object::Nil)
            }
            // The code evaluated lately under a file name, with the line it
            // was counted from, or nil when none was.
            "__evaluated_source__" => Ok(match arguments.first().view() {
                Some(View::String(named)) => match self.evaluated_sources.get(&*named.as_str()) {
                    Some((code, first_line)) => Object::array(vec![
                        Object::string(code.to_string()),
                        Object::Int(*first_line),
                    ]),
                    None => Object::Nil,
                },
                _ => Object::Nil,
            }),
            // Where a block literal opens, as its line and its column counted
            // in characters from 0, or nil for a block with no Ruby source.
            "__block_position__" => Ok(match arguments.first().view() {
                Some(View::Block(block)) => match (block.opened_at, block.opened_column) {
                    (Some(line), Some(column)) => {
                        Object::array(vec![Object::Int(line as i64), Object::Int(column as i64)])
                    }
                    _ => Object::Nil,
                },
                _ => Object::Nil,
            }),
            "__ractor_move__" => {
                if let Some(moved) = arguments.into_iter().next() {
                    self.mark_moved(moved);
                }
                Ok(Object::Nil)
            }
            "__timeout_close__" => {
                self.timeout_limits.pop();
                Ok(Object::Nil)
            }
            // The primitive behind the Math module: the function named by the
            // first argument, applied to the numbers that follow.
            "__math_function__" => self.apply_math_function(&arguments, position),
            // The binary running this program, which is what `RbConfig.ruby`
            // names for starting another one.
            "__interpreter_path__" => Ok(match crate::interpreter_path::interpreter_path() {
                Some(path) => Object::string(path.display().to_string()),
                None => Object::Nil,
            }),
            // The operating system's release as uname reports it, which
            // RbConfig names the macOS host by.
            "__kernel_release__" => {
                let mut held: libc::utsname = unsafe { std::mem::zeroed() };
                // SAFETY: `uname` fills the struct it is handed, and its
                // release field ends in a NUL.
                if unsafe { libc::uname(&mut held) } != 0 {
                    return Ok(Object::Nil);
                }
                let release = unsafe { std::ffi::CStr::from_ptr(held.release.as_ptr()) };
                Ok(Object::string(release.to_string_lossy().into_owned()))
            }
            // Where the headers a C extension is compiled against live.
            "__header_directory__" => Ok(Object::string(crate::vm::capi::HEADER_DIRECTORY)),
            // The bytes a C type's size function counts for what an object
            // wraps, which `ObjectSpace.memsize_of` adds.
            "__wrapped_size__" => Ok(Object::Int(
                arguments.first().map_or(0, crate::vm::capi::wrapped_size) as i64,
            )),
            "puts" => self.put_lines(arguments, position),
            "method" => self.method_object(arguments, position),
            "autoload" | "autoload?" => self.register_autoload(name, arguments, position),
            "`" => self.shell_command(arguments, position),
            "chomp" | "chop" => self.chomp_line(name, arguments),
            "open" => self.open_stream(arguments, position),
            "require" => self.require_feature(arguments, position),
            "__resolve_feature_path__" => self.resolve_feature_path(arguments, position),
            "__method_state__" => Ok(Object::Int(crate::class::method_state() as i64)),
            "__fast_paths__" => self.set_fast_paths(&arguments),
            "__guard_fast_path__" => self.guard_fast_path(&arguments, position),
            "__let_value__" => self.let_value(&arguments, position),
            "__populate_example_metadata__" => self.populate_example_metadata(&arguments, position),
            "__new_example_group__" => self.new_example_group(&arguments, position),
            "__guard_fast_path_class_method__" => {
                self.guard_fast_path_class_method(&arguments, position)
            }
            "__guard_fast_matcher__" => self.guard_fast_matcher(&arguments, position),
            "__expect_to__" => self.expect_to(&arguments, position),
            "__mock_space_idle__" => self.mock_space_idle(&arguments),
            // A handle naming an object without keeping it alive, and the
            // object a handle names while anything else still holds it.
            "__weak_reference__" => {
                let target = arguments.first().cloned().unwrap_or(Object::Nil);
                let made = crate::vm::core::WeakTarget::of(&target);
                let handle = match self.weak_references_released.pop() {
                    Some(free) => {
                        self.weak_references[free] = made;
                        free
                    }
                    None => {
                        self.weak_references.push(made);
                        self.weak_references.len() - 1
                    }
                };
                Ok(Object::Int(handle as i64))
            }
            "__weak_alive__" => Ok(Object::Bool(
                self.weak_handle(arguments.first())
                    .is_some_and(|at| self.weak_references[at].alive()),
            )),
            // A handle nothing names any more, given to the next one made.
            "__weak_release__" => {
                if let Some(at) = self.weak_handle(arguments.first()) {
                    self.weak_references[at] = crate::vm::core::WeakTarget::Held(Object::Nil);
                    self.weak_references_released.push(at);
                }
                Ok(Object::Nil)
            }
            "__weak_target__" => Ok(self
                .weak_handle(arguments.first())
                .and_then(|at| self.weak_references[at].reach())
                .unwrap_or(Object::Nil)),
            "require_relative" => self.require_relative_feature(arguments, position),
            "print" => self.print_values(arguments, position),
            "printf" => self.print_formatted(arguments, position),
            "p" => self.inspect_values(arguments, position),
            "pp" => self.pretty_print_values(arguments, position),
            "readline" => self.read_through_argf("readline", arguments, position),
            "readlines" => self.read_through_argf("readlines", arguments, position),
            "gets" => self.read_through_argf("gets", arguments, position),
            "assert" => self.assert_true(arguments, position),
            "assert_equal" => self.assert_equality(arguments, position),
            "assert_raises" => self.assert_raises_exception(arguments, position),
            "parse" => self.parse_source(arguments, position),
            "eval" => self.eval_source(arguments, position, invoked_with),
            "global_variables" => self.global_variable_names(arguments, position),
            "local_variables" => self.local_variable_names(arguments, position),
            "fail" | "raise" => self.raise_exception(arguments, position),
            "loop" => self.run_loop(arguments, position),
            "catch" => self.catch_tag(arguments, position),
            "throw" => self.throw_tag(arguments, position),
            "load" => self.load_file(arguments, position),
            "exit" | "exit!" => self.exit_program(name, arguments, position),
            "abort" => self.abort_program(arguments, position),
            "exec" => self.exec_program(arguments, position),
            "spawn" => self.spawn_program(arguments, position),
            "system" => self.system_command(arguments, position),
            "fork" => self.fork_process(position),
            _ => Err(MetorexError::runtime_error(
                format!("Unknown native function: {}", name),
                crate::vm::utils::position_to_location(position),
            )),
        }
    }
}

impl VirtualMachine {
    /// `undef name`, which undefines the name on the class a `def` written
    /// in the same place defines in: the class body around it, the singleton
    /// class of what `instance_eval` runs on, or Object at the top level.
    fn undefine_in_definee(
        &mut self,
        arguments: Vec<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        // A body stops being where `undef` acts once code it runs opens
        // another scope, as `instance_eval` opens the receiver's singleton
        // class.
        let in_a_body = self
            .body_contexts
            .last()
            .filter(|body| body.frame == self.current_method_frame)
            .filter(|body| {
                self.def_scope_stack
                    .last()
                    .is_none_or(|innermost| Rc::ptr_eq(innermost, &body.class))
            })
            .map(|body| Rc::clone(&body.class));
        let definee = self
            .running_method_def_scope()
            .or(in_a_body)
            .or_else(|| self.def_scope_stack.last().cloned());
        let definee = match definee {
            Some(class) => class,
            None => match self.globals().get("Object").view() {
                Some(View::Class(object)) => Rc::clone(object),
                _ => return Ok(Object::Nil),
            },
        };
        // The keyword is no call of `undef_method`, so no frame of its own
        // stands in a backtrace.
        self.call_class_methods(&definee, "undef_method", &arguments, position)?;
        Ok(Object::Nil)
    }
}
