//! Method and function body execution for the virtual machine.
//!
//! This module handles executing method bodies (with self) and standalone
//! function bodies (without self), including scope management, parameter
//! binding, and last-expression value capture.

use super::utils::*;
use super::{CallFrame, VirtualMachine};
use crate::ast::Expression;
use crate::class::Class;
use crate::error::{MetorexError, StackFrame};
use crate::lexer::Position;
use crate::object::{Method, Object};
use crate::object::{OptionView, View};
use std::rc::Rc;

use super::param_binding::{
    PassedKeywords, bind_params, positional_arg_count_for, split_keyword_args,
};

impl VirtualMachine {
    /// Invoke a resolved method with evaluated arguments.
    pub(crate) fn invoke_method(
        &mut self,
        class: Rc<Class>,
        method: Rc<Method>,
        receiver: Object,
        arguments: Vec<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        self.invoke_method_passing(class, method, receiver, arguments, None, position)
    }

    /// `invoke_method` for a call that may hand its keywords on as values
    /// after its positional arguments, as `passed` says.
    pub(crate) fn invoke_method_passing(
        &mut self,
        class: Rc<Class>,
        method: Rc<Method>,
        receiver: Object,
        arguments: Vec<Object>,
        passed: Option<PassedKeywords>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        // Methods answered natively can call one another without evaluating
        // an expression in between, so calls count toward how deep the
        // program is nested as well.
        crate::vm::program::enter_nesting(position)?;
        let counted = self.start_counting_call(&class, &method, &receiver);
        // A stub with no body and no source stands for a native method,
        // which a trace sees as a method written in C.
        let traced_as_c = !self.tracepoints.is_empty()
            && method.body.is_empty()
            && method
                .source_location
                .as_ref()
                .is_none_or(|written| written.filename.is_none());
        let answered = if traced_as_c {
            self.invoke_native_stub(class, method, receiver, arguments, position)
        } else if self.enters_plainly(&class, &method, &receiver, &arguments, passed.as_ref()) {
            self.program_call_pending = false;
            self.enter_plain(class, method, receiver, arguments, passed, position)
        } else if arguments.is_empty()
            && passed.is_none()
            && let Some(value) = self.sent_reader_answer(&class, &method, &receiver)
        {
            Ok(value)
        } else {
            if let Some((_, callee, _)) = &counted {
                let reason = self.general_entry_reason(
                    &class,
                    &method,
                    &receiver,
                    &arguments,
                    passed.as_ref(),
                );
                crate::vm::counters::count_general_entry(reason, callee);
            }
            self.invoke_method_unguarded(class, method, receiver, arguments, passed, position)
        };
        crate::vm::program::leave_nesting();
        finish_counting_call(counted);
        answered
    }

    /// `invoke_method_passing` for a call on `self` machine code made of a
    /// method its site kept, entering it plainly when the call can.
    pub(crate) fn invoke_kept_method(
        &mut self,
        class: Rc<Class>,
        method: Rc<Method>,
        receiver: Object,
        arguments: Vec<Object>,
        passed: Option<PassedKeywords>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        if self.enters_plainly(&class, &method, &receiver, &arguments, passed.as_ref()) {
            self.invoke_plain_method(class, method, receiver, arguments, passed, position)
        } else {
            self.invoke_method_passing(class, method, receiver, arguments, passed, position)
        }
    }

    /// Run `method`'s body for `receiver` with `arguments`, as
    /// `invoke_method` does once `enters_plainly` has said the call can
    /// enter plainly, for a caller that has decided that already.
    pub(crate) fn invoke_plain_method(
        &mut self,
        class: Rc<Class>,
        method: Rc<Method>,
        receiver: Object,
        arguments: Vec<Object>,
        passed: Option<PassedKeywords>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        crate::vm::program::enter_nesting(position)?;
        let counted = self.start_counting_call(&class, &method, &receiver);
        self.program_call_pending = false;
        let answered = self.enter_plain(class, method, receiver, arguments, passed, position);
        crate::vm::program::leave_nesting();
        finish_counting_call(counted);
        answered
    }

    /// The caller's and callee's names and the allocations made so far,
    /// for `METOREX_COUNTERS` to count a call of `method` by, when it is
    /// counting.
    fn start_counting_call(
        &self,
        class: &Rc<Class>,
        method: &Rc<Method>,
        receiver: &Object,
    ) -> Option<(String, String, u64)> {
        crate::vm::counters::enabled().then(|| {
            // A method of a class or module itself is named the way Ruby
            // writes a call of it, `Name.method`.
            let owner = method.owner_class.as_ref().unwrap_or(class);
            let callee = match receiver.view() {
                View::Class(held) | View::Module(held)
                    if owner.is_singleton_class() || Rc::ptr_eq(held, owner) =>
                {
                    format!("{}.{}", held.name(), method.name)
                }
                // A method with no owner recorded, as `define_method` makes,
                // is named for the class that holds it, which for one an
                // instance's singleton class reaches can be its class.
                _ => {
                    let holder =
                        std::iter::successors(Some(Rc::clone(owner)), |each| each.superclass())
                            .find(|each| {
                                each.find_own_method(&method.name)
                                    .is_some_and(|own| Rc::ptr_eq(&own, method))
                            })
                            .unwrap_or_else(|| Rc::clone(owner));
                    format!("{}#{}", holder.name(), method.name)
                }
            };
            (
                self.enclosing_scope_label().to_string(),
                callee,
                crate::vm::counters::allocations_so_far(),
            )
        })
    }

    /// Run a method that stands for a native one between its `c_call` and
    /// `c_return` events. The calls it makes itself are Ruby's C code calling
    /// on, which fire no events of their own.
    fn invoke_native_stub(
        &mut self,
        class: Rc<Class>,
        method: Rc<Method>,
        receiver: Object,
        arguments: Vec<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        let name = method.name.clone();
        self.fire_native_event("c_call", &name, &receiver, None, position)?;
        // The count is put back as it was rather than counted down, which a
        // trace handler running inside the call can leave below its value
        // here.
        let before = self.native_calls_running;
        self.native_calls_running = before + 1;
        let answered = self.invoke_method_unguarded(
            class,
            method,
            receiver.clone(),
            arguments,
            None,
            position,
        );
        self.native_calls_running = before;
        let value = answered?;
        self.fire_native_event("c_return", &name, &receiver, Some(&value), position)?;
        Ok(value)
    }

    /// What a method with no body of its own answers when it stands for a
    /// native method, a Kernel function, or the core library's `to_s`, or
    /// the arguments handed back when it is none of those. It is kept out
    /// of `invoke_method_unguarded`, whose frame every call takes.
    #[inline(never)]
    fn answered_by_a_stub(
        &mut self,
        class: &Rc<crate::class::Class>,
        method: &Rc<Method>,
        receiver: &Object,
        arguments: Vec<Object>,
        position: Position,
    ) -> Result<Result<Object, Vec<Object>>, MetorexError> {
        let class = Rc::clone(class);
        let method_name: &str = &method.name;
        // Kernel's own `to_s`, bound to a class or module, writes it the way
        // it writes any object, by its class and address, rather than as
        // Module#to_s names it.
        if method.body.is_empty()
            && method_name == "to_s"
            && method.owner.as_deref() == Some("Kernel")
            && let View::Class(held) | View::Module(held) = receiver.view()
        {
            let kind = if held.is_module() && !held.is_singleton_class() {
                "Module"
            } else {
                "Class"
            };
            return Ok(Ok(Object::string(format!(
                "#<{kind}:0x{:016x}>",
                Rc::as_ptr(held) as usize
            ))));
        }

        // A stub standing in for a native method dispatches under the name it
        // was cut from, even when the alias has been put back under that same
        // name. There is no body to run either way.
        if let Some(target) = method.provenance.native_alias.clone() {
            for owner in [Rc::clone(&class), self.builtins().class_of(receiver)] {
                self.through_native_alias = true;
                let answered = self.call_native_method(
                    owner.as_ref(),
                    receiver,
                    &target,
                    &arguments,
                    position,
                );
                self.through_native_alias = false;
                if let Some(result) = answered? {
                    return Ok(Ok(result));
                }
            }
            // Arithmetic on a number is not in any native table, and going
            // back through the name would reach a redefinition rather than
            // the operator this stub was cut from.
            if arguments.len() == 1
                && let Some(result) = self.builtin_number_operator(
                    &target,
                    receiver.clone(),
                    arguments[0].clone(),
                    position,
                )
            {
                return result.map(Ok);
            }
            // An exception's own methods, such as `SystemExit#status`, are
            // answered by the exception's dispatch.
            if matches!(receiver.view(), View::Exception(_))
                && let Some(result) =
                    self.call_exception_method(receiver, &target, &arguments, position)?
            {
                return Ok(Ok(result));
            }
            // `new` on a class is the constructor rather than an entry in any
            // native table, so it is reached through the class itself.
            if target == "new"
                && let View::Class(constructed) = receiver.view()
            {
                let constructed = Rc::clone(constructed);
                return self.invoke_class(constructed, arguments, position).map(Ok);
            }
            if let Some(result) =
                self.call_object_method(receiver, &target, &arguments, position)?
            {
                return Ok(Ok(result));
            }
            // A Kernel function is reached without a receiver rather than
            // through any class's table, so the stub goes there for it.
            if crate::vm::native_methods::is_kernel_private_function(&target) {
                return self
                    .call_native_function(&target, arguments, position)
                    .map(Ok);
            }
        }

        // A stub copied under a new name (`define_singleton_method(:other,
        // method(:constants))`) still means the native method it was cut from.
        // The receiver's own class is what dispatches it, since the stub may
        // live on a singleton class that names no native table.
        if method.body.is_empty()
            && method.provenance.captured_vars.is_none()
            && let Some(original) = &method.provenance.original_name
            && original != method_name
        {
            let original = original.clone();
            for owner in [Rc::clone(&class), self.builtins().class_of(receiver)] {
                if let Some(result) = self.call_native_method(
                    owner.as_ref(),
                    receiver,
                    &original,
                    &arguments,
                    position,
                )? {
                    return Ok(Ok(result));
                }
            }
        }

        // A Kernel function is reached without a receiver rather than through
        // any class's table, so a stub standing in for one goes there for it,
        // naming the receiver it was bound to.
        if method.body.is_empty()
            && method.provenance.captured_vars.is_none()
            && method.owner.as_deref() == Some("Kernel")
            && crate::vm::native_methods::is_kernel_private_function(method_name)
        {
            let held = self.kernel_function_receiver.replace(receiver.clone());
            let answered = self.call_native_function(method_name, arguments, position);
            self.kernel_function_receiver = held;
            return answered.map(Ok);
        }

        // For stub methods (empty body, registered on Object for introspection),
        // fall through to base Object native methods (class, to_s, respond_to?, etc.)
        // A method the program wrote with an empty body names its place in the
        // source, and runs as the empty method it is.
        if method.body.is_empty()
            && method.provenance.captured_vars.is_none()
            && method.source_location.is_none()
        {
            // Only the call made here is answered for the stub. Whatever that
            // call runs in turn reads the flag cleared.
            self.answering_for_a_stub = true;
            let answered = self.call_object_method(receiver, method_name, &arguments, position);
            self.answering_for_a_stub = false;
            if let Some(result) = answered? {
                return Ok(Ok(result));
            }
        }

        Ok(Err(arguments))
    }

    /// What `receiver.send(:name)` answers when `method`, found for `name`
    /// on `class`, is a reader of one instance variable that the native
    /// methods were already found to answer nothing for, while nothing
    /// watches calls run. None leaves the call to `invoke_method`.
    pub(crate) fn sent_reader_answer(
        &self,
        class: &Rc<Class>,
        method: &Method,
        receiver: &Object,
    ) -> Option<Object> {
        if method.is_undefined
            || method.provenance.c_function.is_some()
            || method.provenance.bound_self.is_some()
            || method.provenance.native_alias.is_some()
            || method.body.is_empty()
            || !self.tracepoints.is_empty()
            || self.coverage.is_some()
            || !method
                .body_facts
                .is_plain_reader(|| crate::vm::jit::attributes::plain_reader(method).is_some())
        {
            return None;
        }
        let called_on_module = match receiver.view() {
            View::Class(held) | View::Module(held) => Some(Rc::clone(held)),
            _ => None,
        };
        let follows_class = native_answer_follows_class(class, receiver);
        let state = crate::class::method_state();
        if !known_native_miss(
            class,
            method,
            called_on_module.as_ref(),
            state,
            follows_class,
        ) {
            return None;
        }
        let variable = crate::vm::jit::attributes::plain_reader(method)?;
        Some(self.instance_variable_of(receiver, variable))
    }

    fn invoke_method_unguarded(
        &mut self,
        class: Rc<Class>,
        method: Rc<Method>,
        receiver: Object,
        arguments: Vec<Object>,
        passed: Option<PassedKeywords>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        self.program_call_pending = false;
        let named = Rc::clone(&method);
        let method_name: &str = &named.name;
        // A Proc cut from a bound Method carries the object it was bound to,
        // so the native tables answer for that one rather than for whatever
        // the new name was called on.
        let receiver = match &method.provenance.bound_self {
            Some(bound) => (**bound).clone(),
            None => receiver,
        };

        // A name that `undef_method` retired raises the same NoMethodError as
        // a name nothing ever defined. The stored name carries the
        // `__class__` prefix for a class method, which the message drops.
        if method.is_undefined {
            let reported = method_name
                .strip_prefix("__class__")
                .unwrap_or(method_name)
                .to_string();
            let wording = self.receiver_wording_for(&receiver, position);
            return Err(crate::vm::errors::undefined_method_error_worded(
                &reported, &receiver, &arguments, wording, position,
            ));
        }

        if let Some(function) = method.provenance.c_function {
            return self.call_c_function(
                function,
                class,
                method_name.to_string(),
                receiver,
                arguments,
                position,
            );
        }

        // What the native methods answer an instance of a class the program
        // wrote is decided by its class and the method state, so a name
        // they had no answer for is not looked up again until either
        // changes. A debug build looks again and checks the answer.
        let follows_class = native_answer_follows_class(&class, &receiver);
        // What they answer a class or module itself is decided by that
        // class or module and the method state.
        let called_on_module = match receiver.view() {
            View::Class(held) | View::Module(held) => Some(Rc::clone(held)),
            _ => None,
        };
        let state = crate::class::method_state();
        let known_miss = known_native_miss(
            &class,
            &method,
            called_on_module.as_ref(),
            state,
            follows_class,
        );
        if !known_miss || cfg!(debug_assertions) {
            let answered = self.answered_natively_first(
                &class,
                &method,
                &receiver,
                (&arguments, passed.as_ref()),
                position,
            )?;
            if let Some(result) = answered {
                debug_assert!(
                    !known_miss,
                    "a native method answered {method_name} after none did"
                );
                return Ok(result);
            }
            if crate::class::method_state() == state {
                match &called_on_module {
                    Some(module) => method
                        .native_miss
                        .record(module, state | crate::object::NativeMiss::CALLED_ON_MODULE),
                    None if follows_class && ancestors_answer_nothing_natively(&class) => {
                        method.native_miss.record(&class, state);
                    }
                    None => {}
                }
            }
        }

        // A method with no body of its own, or one standing for a native
        // method, may answer without running a body.
        let mut arguments = arguments;
        if method.body.is_empty() || method.provenance.native_alias.is_some() {
            match self.answered_by_a_stub(&class, &method, &receiver, arguments, position)? {
                Ok(answer) => return Ok(answer),
                Err(handed_back) => arguments = handed_back,
            }
        }

        // A reader of one instance variable, as `attr_reader` defines,
        // answers the variable without a frame of its own, as MRI's does,
        // while nothing watches calls run.
        if arguments.is_empty()
            && self.tracepoints.is_empty()
            && self.coverage.is_none()
            && method
                .body_facts
                .is_plain_reader(|| crate::vm::jit::attributes::plain_reader(&method).is_some())
            && let Some(variable) = crate::vm::jit::attributes::plain_reader(&method)
        {
            self.pending_block = None;
            return Ok(self.instance_variable_of(&receiver, variable));
        }

        let expected = method.parameters.len();
        let takes_keywords = !method.signature.keyword_parameters.is_empty()
            || method.signature.keyword_rest_parameter.is_some();
        // A method declaring `**nil` refuses keywords before it counts the
        // rest of what it was given.
        if method.signature.keyword_rest_parameter.as_deref()
            == Some(crate::object::NO_KEYWORDS_PARAM)
            && matches!(arguments.last().view(), Some(View::Dict(entries))
                if entries.borrow().contains_key(crate::vm::param_binding::KWARGS_MARKER))
        {
            return Err(crate::vm::errors::simple_exception(
                "ArgumentError",
                "no keywords accepted",
                position,
            ));
        }
        let mut positional_count = match &passed {
            Some(passed) => arguments.len() - passed.count,
            None => positional_arg_count_for(&arguments, takes_keywords),
        };
        // A trailing Proc argument stands in for the block only when the
        // method has no room for it as a positional, since `&` is what makes
        // a Proc the block: `detect(ifnone)` reads the Proc as the argument
        // it was written as.
        if method.signature.block_parameter.is_some()
            && passed.is_none()
            && self.pending_block.is_none()
            && !arguments.is_empty()
            && matches!(arguments.last().view(), Some(View::Block(_)))
            && method.signature.variadic_param.is_none()
            && positional_count > method.parameters.len()
        {
            self.pending_block = arguments.pop();
            self.pending_block_from_ampersand = false;
            positional_count = positional_arg_count_for(&arguments, takes_keywords);
        }
        let has_variadic = method.signature.variadic_param.is_some();
        let required =
            expected - method.signature.default_parameters.len() - if has_variadic { 1 } else { 0 };
        if !has_variadic && (positional_count < required || positional_count > expected) {
            let accepted = if required == expected {
                crate::vm::errors::Arity::Exact(expected)
            } else {
                crate::vm::errors::Arity::Range(required, expected)
            };
            let error =
                crate::vm::errors::argument_count_error(accepted, positional_count, position);
            return Err(self.arity_error_in_callee(error, &method, &class, position));
        }
        if has_variadic && positional_count < required {
            let error = crate::vm::errors::argument_count_error(
                crate::vm::errors::Arity::AtLeast(required),
                positional_count,
                position,
            );
            return Err(self.arity_error_in_callee(error, &method, &class, position));
        }

        // A method on a class or module is named with a dot, the way Ruby
        // writes `Foo.bar` in a backtrace, and an instance method with a hash.
        let on_a_module = matches!(receiver.view(), View::Class(_) | View::Module(_));
        let (callee_name, frame_name, defined_name) =
            frame_names_for(&method, &class, method_name, on_a_module);

        let method_for_body = Rc::clone(&method);
        let self_for_body = method
            .receiver()
            .cloned()
            .unwrap_or_else(|| receiver.clone());
        let arguments_for_body = arguments;
        let traced_receiver = self_for_body.clone();
        self.user_def_nesting += 1;
        // Activate the lexically-captured refinements from when this method
        // was defined, as a fresh scope. Reset the live user_def_nesting to 0
        // while these refinements are active (method body re-enters top-level
        // lexical scope semantically for nested defs).
        // A method body sees the refinements that were active where it was
        // defined, and only those: the caller's activations are not lexically
        // in scope for it.
        // A method defined inside a `refine` block reads its module's
        // refinements as they stand when it runs, so a sibling refinement
        // declared after it is still in force. Every other method sees the
        // snapshot taken where it was defined, so a refinement added to an
        // already-activated module does not reach it.
        let defined_in_refinement = !method.provenance.captured_refinements.is_empty()
            && method.owner_class.as_ref().is_some_and(|owner| {
                owner
                    .get_class_var(crate::vm::REFINEMENT_LABEL_KEY)
                    .is_some()
            });
        let captured_scope: Vec<crate::vm::core::RefinementEntry> = if defined_in_refinement {
            method
                .provenance
                .captured_refinements
                .iter()
                .flat_map(|(module, _)| Self::refinement_entries_for(module))
                .collect()
        } else {
            method
                .provenance
                .captured_refinements
                .iter()
                .map(|(module, classes)| crate::vm::core::RefinementEntry {
                    module: Rc::clone(module),
                    classes: classes.iter().cloned().collect(),
                })
                .collect()
        };
        // With no refinements captured and none in force, the body runs
        // under the scopes in place, which hold none either.
        let caller_depth = self.refinement_scopes.len();
        let caller_scopes = if captured_scope.is_empty() && !self.any_refinement_active() {
            None
        } else {
            let mut method_scopes = self.spare_refinement_scopes.pop().unwrap_or_default();
            method_scopes.push(captured_scope);
            Some(std::mem::replace(
                &mut self.refinement_scopes,
                method_scopes,
            ))
        };
        // A bare `super` hands on the parameters as they stand, except for a
        // method with a parameter that takes its argument apart, which
        // hands on the arguments as they were given.
        let destructures = method
            .parameters
            .iter()
            .any(|name| name.starts_with(crate::object::DESTRUCTURED_GROUP_PREFIX));
        self.running_methods.push(crate::vm::core::RunningMethod {
            method: Rc::clone(&method),
            arguments: if destructures {
                arguments_for_body.clone()
            } else {
                Vec::new()
            },
            frame: None,
            // Where this method was defined, so a `super` in its body starts
            // from the right link even when the module has no name.
            owner: method
                .provenance
                .alias_origin
                .clone()
                .or_else(|| method.owner_class.clone())
                .or_else(|| Some(Rc::clone(&class))),
        });
        // `Module.nesting` inside the body reports where the method was
        // defined, not the scopes open at the call site.
        // A method `define_method` made from a block written at the top level
        // reads constants from Object, whatever class it runs in.
        if method.provenance.block_label.is_some() {
            self.enter_block_nesting(method.captured_nesting.clone());
        } else {
            self.method_nesting_stack
                .push(method.captured_nesting.clone());
        }
        // A class variable written in the body belongs to the class or
        // module the method was written in, whatever the receiver is.
        self.class_var_cref_stack.push(
            method
                .captured_nesting
                .first()
                .cloned()
                .or_else(|| method.provenance.captured_def_scope.last().cloned())
                .or_else(|| Some(Rc::clone(&class))),
        );
        // A method defined on one object, as `def self.name` in a class body
        // defines one on the class, has no class path.
        let allocation_owner = method
            .owner_class
            .as_ref()
            .filter(|owner| {
                !owner.is_singleton_class()
                    && !matches!(receiver.view(), View::Class(held) | View::Module(held) if Rc::ptr_eq(held, owner))
            })
            .and_then(|owner| method.body_facts.owner_path(owner));
        let opened_on = method
            .source_location
            .as_ref()
            .filter(|written| written.filename.is_some())
            .map_or(position.line as usize, |written| written.line);
        self.enter_running_code(method.body_facts.places(&method), opened_on);
        self.warn_block_the_method_ignores(&method, &class, position)?;
        // The call and return events of a method written in Ruby fire inside
        // its frame, which is what a trace's block sees on the stack. Those
        // of one reported as C fire outside it, as MRI fires a C method's.
        let called_class = Rc::clone(&class);
        let returned_name = Rc::clone(&callee_name);
        let returns_inside = !crate::vm::tracepoint::reported_as_c(&method);
        let receiver_for_events = traced_receiver.clone();
        if !returns_inside {
            self.fire_method_event(
                "call",
                crate::vm::tracepoint::TracedMethod {
                    name: &method.name,
                    method: &method,
                    found_on: &class,
                    receiver: &traced_receiver,
                },
                None,
                position,
            )?;
        }
        let frame_file = self.frames_file();
        let execution_result = self.with_call_frame(
            CallFrame::method(Rc::clone(&frame_name), None, callee_name, defined_name)
                .entered_at(position.line as usize, position.column as usize)
                .owned_by(allocation_owner)
                .with_source_file(frame_file)
                .labeled(method.provenance.block_label.clone()),
            move |vm| {
                if returns_inside {
                    vm.fire_method_event(
                        "call",
                        crate::vm::tracepoint::TracedMethod {
                            name: &method_for_body.name,
                            method: &method_for_body,
                            found_on: &called_class,
                            receiver: &receiver_for_events,
                        },
                        None,
                        position,
                    )?;
                }
                let value = vm.execute_method_body_passing(
                    method_for_body.as_ref(),
                    self_for_body,
                    arguments_for_body,
                    passed,
                )?;
                if returns_inside {
                    vm.fire_method_event(
                        "return",
                        crate::vm::tracepoint::TracedMethod {
                            name: &returned_name,
                            method: &method_for_body,
                            found_on: &called_class,
                            receiver: &receiver_for_events,
                        },
                        Some(&value),
                        position,
                    )?;
                }
                Ok::<Object, MetorexError>(value)
            },
        );
        if method.provenance.block_label.is_some() {
            self.leave_block_nesting();
        } else {
            self.method_nesting_stack.pop();
        }
        self.class_var_cref_stack.pop();
        self.running_methods.pop();
        match caller_scopes {
            Some(caller_scopes) => {
                let mut method_scopes =
                    std::mem::replace(&mut self.refinement_scopes, caller_scopes);
                method_scopes.clear();
                self.spare_refinement_scopes.push(method_scopes);
            }
            None => {
                self.refinement_scopes.truncate(caller_depth);
                if let Some(innermost) = self.refinement_scopes.last_mut() {
                    innermost.clear();
                }
            }
        }
        self.user_def_nesting = self.user_def_nesting.saturating_sub(1);

        let finished = match execution_result {
            Ok(value) if returns_inside => Ok(value),
            Ok(value) => self
                .fire_method_event(
                    "return",
                    crate::vm::tracepoint::TracedMethod {
                        name: method_name,
                        method: &method,
                        found_on: &class,
                        receiver: &traced_receiver,
                    },
                    Some(&value),
                    position,
                )
                .map(|()| value),
            Err(error) => Err(error.with_stack_frame(StackFrame::new(
                frame_name.to_string(),
                position_to_location(position),
            ))),
        };
        self.leave_running_code();
        finished
    }

    /// What the native methods answer for `method`'s name on `receiver`
    /// ahead of the method's own body, which they do unless the method
    /// stands in for them. The arguments may end with keyword values, as
    /// the `PassedKeywords` beside them say, which the native methods are
    /// handed in a Hash.
    fn answered_natively_first(
        &mut self,
        class: &Rc<crate::class::Class>,
        method: &Rc<crate::object::Method>,
        receiver: &Object,
        (arguments, passed): (&[Object], Option<&PassedKeywords>),
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        let method_name: &str = &method.name;
        // An alias of a native method under another name, as
        // `alias_method :to_s, :join`, answers what the method it names does.
        if method
            .provenance
            .native_alias
            .as_deref()
            .is_some_and(|target| target != method_name)
        {
            return Ok(None);
        }
        // An instance of a String, Array, Set, or Hash subclass answers the
        // native table through the collection it is backed by, so a method the
        // subclass writes itself has to run its own body rather than be
        // shadowed by that table. Everything else reaches the native table
        // first, which is what puts `Integer#div` ahead of the `Numeric#div`
        // written for the subclasses a program defines.
        // A method written on a class object's own singleton runs its own
        // body rather than the native table's, which is what lets a program
        // stand one in for `Dir.tmpdir`. The library's own `def self.name`
        // methods live in the class's method table instead, and stay behind
        // the native table the way they were written to.
        let stands_for_a_class_method = || match receiver.view() {
            View::Class(held) | View::Module(held) => {
                held.singleton_class_slot()
                    .as_ref()
                    .is_some_and(|singleton| singleton.find_own_method(method_name).is_some())
                    || held
                        .find_own_method(&format!("__class__{}", method_name))
                        .is_some_and(|written| written_by_the_program(&written))
                    || (written_by_the_program(method)
                        && crate::vm::method_lookup::extended_method(held, method_name)
                            .is_some_and(|(_, extended)| Rc::ptr_eq(&extended, method)))
                    // One a module prepended to the singleton class gives it
                    // stands ahead of the native one.
                    || (written_by_the_program(method)
                        && crate::vm::method_lookup::singleton_prepended_method(held, method_name)
                            .is_some_and(|(_, prepended)| Rc::ptr_eq(&prepended, method)))
                    // One a superclass's singleton class holds stands for the
                    // subclass too.
                    || (written_by_the_program(method)
                        && crate::vm::method_lookup::class_level_method(held, method_name)
                            .is_some_and(|(_, found)| Rc::ptr_eq(&found, method)))
            }
            _ => false,
        };
        // A method written on the object's own singleton class runs its own
        // body rather than the native table's, which is what lets a program
        // stand one in for `Regexp#match` on a single pattern.
        let stands_on_its_own_singleton = || {
            class.is_singleton_class()
                && !matches!(receiver.view(), View::Class(_) | View::Module(_))
                && class.find_own_method(method_name).is_some()
        };
        // A method a refinement puts in place of one the interpreter answers
        // natively runs its own body, which is the whole point of writing it.
        let stands_in_a_refinement = || {
            method.owner_class.as_ref().is_some_and(|owner| {
                owner
                    .get_class_var(crate::vm::REFINEMENT_LABEL_KEY)
                    .is_some()
            })
        };
        // A method the program writes in `class Object` runs for an object
        // made by `Object.new` the way it does for an instance of a class of
        // the program's own.
        let stands_on_a_plain_object = || {
            matches!(receiver.view(), View::Instance(held)
                if held.borrow().class.ruby_name_is("Object"))
                && written_by_the_program(method)
        };
        // A module made by `new` on a subclass of Module runs the methods
        // that subclass writes, `initialize` among them.
        let stands_on_a_module_instance = || {
            matches!(receiver.view(), View::Module(held)
                if held.instance_of().is_some())
                && written_by_the_program(method)
        };
        // A method a class or module answers because it extended a module
        // the program wrote runs its own body, as `extend Typed` puts a
        // module's `attr_accessor` ahead of Module's own.
        let stands_in_an_extended_module = || match receiver.view() {
            View::Class(held) | View::Module(held) => {
                written_by_the_program(method)
                    && (class.is_module()
                        || crate::vm::method_lookup::module_extended_method(held, method_name)
                            .is_some_and(|extended| Rc::ptr_eq(&extended, method)))
            }
            _ => false,
        };
        // A method the program writes on a core value's own class, or on a
        // module prepended to it, runs in place of the native one, the way a
        // reopened class's method does.
        let stands_on_a_core_class = || {
            !matches!(
                receiver.view(),
                View::Instance(_) | View::Class(_) | View::Module(_) | View::Exception(_)
            ) && written_by_the_program(method)
                && method.owner_class.as_ref().is_some_and(|owner| {
                    let core = self.builtins().class_of(receiver);
                    Rc::ptr_eq(owner, &core)
                        || core
                            .transitive_prepends()
                            .iter()
                            .any(|prepended| Rc::ptr_eq(prepended, owner))
                })
        };
        // A method the program writes in Class or Module, or in a module
        // prepended to either, runs in place of the one every class answers
        // natively.
        let stands_on_class_or_module = || {
            matches!(receiver.view(), View::Class(_) | View::Module(_))
                && written_by_the_program(method)
                && method.owner_class.as_ref().is_some_and(|owner| {
                    ["Class", "Module"].iter().any(|named| {
                        matches!(self.globals().get(named).view(), Some(View::Class(core))
                        if Rc::ptr_eq(owner, core)
                            || core
                                .transitive_prepends()
                                .iter()
                                .any(|prepended| Rc::ptr_eq(prepended, owner)))
                    })
                })
        };
        // The checks run in order of what they cost, the ones reading only
        // the receiver's kind first, so a call that one of them settles makes
        // none of the method table lookups the others do.
        let overrides_builtin = (!method.body.is_empty() || written_by_the_program(method))
            && (stands_on_a_plain_object()
                || stands_on_a_module_instance()
                || stands_on_a_core_class()
                || stands_on_class_or_module()
                || stands_in_an_extended_module()
                || stands_for_a_class_method()
                || stands_on_its_own_singleton()
                || stands_in_a_refinement()
                || (backs_a_core_value(receiver) && written_by_the_program(method)));
        if overrides_builtin {
            return Ok(None);
        }
        let in_a_hash = passed.map(|passed| {
            crate::vm::param_binding::with_keyword_hash(
                arguments,
                &method.signature.keyword_parameters,
                passed,
            )
        });
        let arguments = in_a_hash.as_deref().unwrap_or(arguments);
        self.call_native_method(class.as_ref(), receiver, method_name, arguments, position)
    }

    /// Execute the body of a method within a fresh scope.
    /// Note the frame `method`'s body runs under, when it is the method on
    /// top of the running stack.
    fn record_running_frame(&mut self, method: &Method, frame: u64) {
        if let Some(running) = self.running_methods.last_mut()
            && std::ptr::eq(&*running.method, method)
        {
            running.frame = Some(frame);
        }
    }

    pub(crate) fn execute_method_body(
        &mut self,
        method: &Method,
        self_value: Object,
        arguments: Vec<Object>,
    ) -> Result<Object, MetorexError> {
        self.execute_method_body_passing(method, self_value, arguments, None)
    }

    /// `execute_method_body` for arguments that may end with keyword
    /// values, as `passed` says.
    fn execute_method_body_passing(
        &mut self,
        method: &Method,
        self_value: Object,
        arguments: Vec<Object>,
        passed: Option<PassedKeywords>,
    ) -> Result<Object, MetorexError> {
        self.in_frame_of_its_own(method, |vm| {
            vm.execute_method_body_in_frame(method, self_value, arguments, passed)
        })
    }

    /// Runs `run` with `$~` and `$_` of the method's own, put back as they
    /// were when it returns, since each method frame has its own last match
    /// and last line read. A method of the core library written in Ruby
    /// stands for one MRI writes in C, and sets them in its caller's frame.
    fn in_frame_of_its_own<T>(&mut self, method: &Method, run: impl FnOnce(&mut Self) -> T) -> T {
        if of_the_core_library(method) {
            return run(self);
        }
        self.park_last_match_and_line();
        let answered = run(self);
        self.unpark_last_match_and_line();
        answered
    }

    /// Put the caller's `$~` and `$_` aside for a method frame of its own.
    pub(super) fn park_last_match_and_line(&mut self) {
        let caller = self.last_match_frame();
        // With neither set, nil is what is put aside, and nil is in force
        // already for the method.
        let (held_match, held_line) = if self.globals().holds_last_match_or_line() {
            self.take_last_match_and_line()
        } else {
            (Object::Nil, Object::Nil)
        };
        self.parked_last_matches
            .push((caller, held_match, held_line));
    }

    /// Put back the `$~` and `$_` `park_last_match_and_line` set aside.
    pub(super) fn unpark_last_match_and_line(&mut self) {
        if let Some((_, held_match, held_line)) = self.parked_last_matches.pop() {
            let all_nil = matches!(held_match.view(), View::Nil)
                && matches!(held_line.view(), View::Nil)
                && !self.globals().holds_last_match_or_line();
            if !all_nil {
                self.put_last_match_and_line(held_match, held_line);
            }
        }
    }

    /// The method frame whose `$~` and `$_` the running code reads: a
    /// block's is the method it was written in.
    fn last_match_frame(&self) -> Option<u64> {
        match self.lexical_home_frame {
            Some(home) => home,
            None => self.current_method_frame,
        }
    }

    /// The `$~` and `$_` in force, leaving neither set.
    fn take_last_match_and_line(&mut self) -> (Object, Object) {
        let held_match = self
            .globals()
            .get(crate::vm::native_methods::regexp_methods::LAST_MATCH)
            .unwrap_or(Object::Nil);
        let held_line = self.globals().get("_").unwrap_or(Object::Nil);
        self.put_last_match_and_line(Object::Nil, Object::Nil);
        (held_match, held_line)
    }

    /// Put `$~` and `$_` in force. A global already holding the value is
    /// left as it is, since writing one counts as a change to the scope a
    /// block built in a loop is reused against.
    fn put_last_match_and_line(&mut self, held_match: Object, held_line: Object) {
        for (name, value) in [
            (
                crate::vm::native_methods::regexp_methods::LAST_MATCH,
                held_match,
            ),
            ("_", held_line),
        ] {
            let unchanged = match self.globals().get(name) {
                Some(current) => {
                    crate::vm::native_methods::object_methods::same_object(&current, &value)
                }
                None => matches!(value.view(), View::Nil),
            };
            if !unchanged {
                self.globals_mut().set(name, value);
            }
        }
    }

    /// Runs a block written in the method frame `home` with that frame's
    /// `$~` and `$_` in force, when a method it called is the one running
    /// the block, and keeps what the block leaves there for that frame.
    /// A block of the core library written in Ruby shares the `$~` of the
    /// code running it, as the C code it stands for does.
    pub(crate) fn in_home_frame_of<T>(
        &mut self,
        block: &crate::object::BlockStatement,
        run: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let home = block.home_frame;
        let core_library = block
            .source_file
            .as_deref()
            .is_none_or(|file| file == "<internal:prelude>");
        if core_library {
            return run(self);
        }
        self.in_home_frame(home, run)
    }

    /// Runs `run` with the `$~` and `$_` of the method frame `home` in
    /// force, keeping what it leaves there for that frame.
    pub(crate) fn in_home_frame<T>(
        &mut self,
        home: Option<u64>,
        run: impl FnOnce(&mut Self) -> T,
    ) -> T {
        if home == self.last_match_frame() {
            return run(self);
        }
        let Some(at) = self
            .parked_last_matches
            .iter()
            .rposition(|(frame, _, _)| *frame == home)
        else {
            // A frame still running with only the core library's methods
            // above it has the `$~` in force. One that has returned keeps
            // what the block finds and leaves there for the next block
            // written in it.
            let Some(ended) = home else {
                return run(self);
            };
            if self.live_frames.contains(&ended) || self.ended_frames_in_force.contains(&ended) {
                return run(self);
            }
            let (running_match, running_line) = self.take_last_match_and_line();
            let (home_match, home_line) = self
                .ended_frame_matches
                .remove(&ended)
                .unwrap_or((Object::Nil, Object::Nil));
            self.put_last_match_and_line(home_match, home_line);
            self.ended_frames_in_force.push(ended);
            let answered = run(self);
            self.ended_frames_in_force.pop();
            let left = self.take_last_match_and_line();
            if !(matches!(left.0.view(), View::Nil) && matches!(left.1.view(), View::Nil)) {
                self.ended_frame_matches.insert(ended, left);
            }
            self.put_last_match_and_line(running_match, running_line);
            return answered;
        };
        let home_holds_nothing = matches!(
            &self.parked_last_matches[at],
            (_, held_match, held_line)
                if matches!(held_match.view(), View::Nil) && matches!(held_line.view(), View::Nil)
        );
        if home_holds_nothing && !self.globals().holds_last_match_or_line() {
            let answered = run(self);
            if self.globals().holds_last_match_or_line() {
                let (left_match, left_line) = self.take_last_match_and_line();
                if let Some(parked) = self.parked_last_matches.get_mut(at) {
                    *parked = (home, left_match, left_line);
                }
            }
            return answered;
        }
        let (running_match, running_line) = self.take_last_match_and_line();
        let (_, home_match, home_line) = std::mem::replace(
            &mut self.parked_last_matches[at],
            (home, Object::Nil, Object::Nil),
        );
        self.put_last_match_and_line(home_match, home_line);
        let answered = run(self);
        let (left_match, left_line) = self.take_last_match_and_line();
        if let Some(parked) = self.parked_last_matches.get_mut(at) {
            *parked = (home, left_match, left_line);
        }
        self.put_last_match_and_line(running_match, running_line);
        answered
    }

    fn execute_method_body_in_frame(
        &mut self,
        method: &Method,
        self_value: Object,
        arguments: Vec<Object>,
        passed: Option<PassedKeywords>,
    ) -> Result<Object, MetorexError> {
        // Take the pending block now so nested calls don't see it.
        let block = self.pending_block.take();

        // A method produced by `Method#to_proc` keeps running against the
        // object it was extracted from, whatever receiver it is invoked on.
        let self_value = match &method.provenance.bound_self {
            Some(bound) => (**bound).clone(),
            None => self_value,
        };

        // A body from a `define_method` block reads and writes the
        // variables the block closed over through their cells, and keeps
        // the `block_given?` of the frame the block was written in, which
        // is why Ruby answers false there however the method is called.
        // `block_given?` and `yield` reach the call's block from a default
        // value as well as from the body, so the block is held from the
        // start.
        let from_a_block = method.provenance.captured_vars.is_some();
        let layout = self.method_frame_layout(method);
        self.environment_mut().enter_closure_frame(
            self_value,
            block.clone().filter(|_| !from_a_block),
            layout.as_ref(),
            method.provenance.captured_vars.clone(),
        );

        // Restore the lexical nesting the Proc was written in, so a nested
        // `def` in the body lands where Ruby's default definee points.
        let saved_def_scope = if method.provenance.captured_def_scope.is_empty() {
            None
        } else {
            Some(std::mem::replace(
                &mut self.def_scope_stack,
                method.provenance.captured_def_scope.clone(),
            ))
        };
        let carries_constant_home = match &method.provenance.captured_constant_home {
            Some(home) => {
                self.constant_homes
                    .push((self.def_scope_stack.len(), home.clone()));
                true
            }
            None => false,
        };
        // A `def` the body runs installs where the method itself was defined.
        let definee = method
            .provenance
            .captured_def_scope
            .last()
            .cloned()
            .or_else(|| method.definee.clone());

        // A class variable written in this body belongs to this method's own
        // class, not to a block somewhere up the call stack.
        let saved_class_var_home = std::mem::take(&mut self.class_var_home);
        let saved_file = self.enter_method_file(method);

        // A call of a method written in a measured file is what the methods
        // mode counts.
        if self.coverage.is_some()
            && let Some(at) = method.source_location.as_ref()
            && let Some(named) = at.filename.as_deref()
        {
            let named = named.to_string();
            self.coverage_count_method(&named, &method.name, at.line);
        }

        let opened = self.open_method_frame(method, definee);
        let frame = opened.frame;

        let result = (|| -> Result<Object, MetorexError> {
            // The named &block parameter is bound after the others, since a
            // default value cannot read it.
            let (positional, kwargs, keyword_hash) = match &passed {
                Some(_) => (arguments, Default::default(), None),
                None => {
                    let keyword_hash = arguments.last().cloned();
                    let (positional, kwargs) = crate::vm::param_binding::split_keyword_args_for(
                        arguments,
                        !method.signature.keyword_parameters.is_empty()
                            || method.signature.keyword_rest_parameter.is_some(),
                        method.ruby2_keywords.get(),
                    );
                    (positional, kwargs, keyword_hash)
                }
            };
            let positional_end = positional.len() - passed.as_ref().map_or(0, |held| held.count);
            refuse_keywords_for_none_declared(
                method.signature.keyword_rest_parameter.as_deref(),
                &kwargs,
            )?;
            bind_params(
                self,
                &method.parameters,
                &positional[..positional_end],
                &method.signature.default_parameters,
                method.body_facts.locals_defaults_assign(|| {
                    method
                        .signature
                        .default_parameters
                        .iter()
                        .flat_map(|(_, default)| crate::ast::collect_assigned_locals_in(default))
                        .collect()
                }),
                &method.signature.variadic_param,
            )?;
            let bound = match &passed {
                Some(passed) => self.bind_passed_keywords(
                    &method.signature.keyword_parameters,
                    &passed.sources,
                    &positional[positional_end..],
                ),
                None => self
                    .bind_keyword_params(
                        &method.signature.keyword_parameters,
                        method.signature.keyword_rest_parameter.as_deref(),
                        kwargs,
                    )
                    .and_then(|()| {
                        self.refuse_unknown_keywords(
                            keyword_hash.as_ref(),
                            &method.signature.keyword_parameters,
                            method.signature.keyword_rest_parameter.as_deref(),
                        )
                    }),
            };
            bound.map_err(|error| self.keyword_error_in_callee(error, method))?;

            if let Some(block_value) = block {
                if let Some(block_param) = &method.signature.block_parameter {
                    self.environment_mut()
                        .define(block_param.clone(), block_value);
                }
            } else if let Some(block_param) = &method.signature.block_parameter {
                self.environment_mut()
                    .define(block_param.clone(), Object::Nil);
            }

            self.run_compiled_method_body(&method.unit, &method.body, method, method.lambda_body)
        })();

        // An error the interpreter raised in the body takes its backtrace
        // while the body's own file is current, which its frame names.
        if let Err(error) = &result {
            self.trace_error_leaving_frame(error);
        }
        if carries_constant_home {
            self.constant_homes.pop();
        }
        if let Some(previous) = saved_def_scope {
            self.def_scope_stack = previous;
        }
        self.leave_method_file(saved_file);
        self.class_var_home = saved_class_var_home;
        self.close_method_frame(opened);
        // A trace reading `binding` off a `return` event sees the method's
        // own locals, which are gone once the scope is popped.
        if !self.tracepoints.is_empty() {
            self.traced_binding = self
                .call_native_function("binding_kernel", Vec::new(), Position::new(0, 0, 0))
                .ok();
        }
        self.environment_mut().leave_frame();
        returned_to(frame, result)
    }

    /// Execute the body of a method written at the top level within a fresh
    /// scope.
    pub(crate) fn execute_function_body(
        &mut self,
        function: &Method,
        arguments: Vec<Object>,
    ) -> Result<Object, MetorexError> {
        self.in_frame_of_its_own(function, |vm| {
            vm.execute_function_body_in_frame(function, arguments)
        })
    }

    fn execute_function_body_in_frame(
        &mut self,
        function: &Method,
        arguments: Vec<Object>,
    ) -> Result<Object, MetorexError> {
        // A method written at the top level is a method of Object, so its
        // body runs with the caller's `self`, `main` at the top level.
        let caller_self = self.current_self();
        self.environment_mut().push_isolated_scope();
        self.environment_mut().define_named("self", caller_self);

        // Take the pending block now so nested calls don't see it.
        let block = self.pending_block.take();

        let frame = self.next_method_frame;
        self.next_method_frame += 1;
        let saved_frame = self.current_method_frame.replace(frame);
        // A block opened in this body belongs to this method, whatever block
        // the call was made from.
        let saved_lexical_home = self.lexical_home_frame.take();
        self.live_frames.push(frame);

        let result = (|| -> Result<Object, MetorexError> {
            // `block_given?` and `yield` reach the call's block from a default
            // value as well as from the body, so the block is bound before
            // the parameters, and the named &block parameter after them.
            self.environment_mut()
                .define_named("block_given?", Object::Bool(block.is_some()));
            if let Some(block_value) = &block {
                self.environment_mut()
                    .define_named("__block__", block_value.clone());
            }

            // Bind parameters to arguments (no self for standalone functions)
            let keyword_hash = arguments.last().cloned();
            let (positional, kwargs) = split_keyword_args(
                arguments,
                !function.signature.keyword_parameters.is_empty()
                    || function.signature.keyword_rest_parameter.is_some(),
            );
            refuse_keywords_for_none_declared(
                function.signature.keyword_rest_parameter.as_deref(),
                &kwargs,
            )?;
            self.hold_method_frame(function);
            bind_params(
                self,
                &function.parameters,
                &positional,
                &function.signature.default_parameters,
                function.body_facts.locals_defaults_assign(|| {
                    function
                        .signature
                        .default_parameters
                        .iter()
                        .flat_map(|(_, default)| crate::ast::collect_assigned_locals_in(default))
                        .collect()
                }),
                &function.signature.variadic_param,
            )?;
            self.bind_keyword_params(
                &function.signature.keyword_parameters,
                function.signature.keyword_rest_parameter.as_deref(),
                kwargs,
            )?;
            self.refuse_unknown_keywords(
                keyword_hash.as_ref(),
                &function.signature.keyword_parameters,
                function.signature.keyword_rest_parameter.as_deref(),
            )?;

            if let Some(block_value) = block {
                if let Some(block_param) = &function.signature.block_parameter {
                    self.environment_mut()
                        .define(block_param.clone(), block_value);
                }
            } else if let Some(block_param) = &function.signature.block_parameter {
                self.environment_mut()
                    .define(block_param.clone(), Object::Nil);
            }

            self.run_compiled_method_body(&function.unit, &function.body, function, false)
        })();

        self.current_method_frame = saved_frame;
        self.lexical_home_frame = saved_lexical_home;
        self.leave_live_frame(frame);
        self.environment_mut().pop_scope();
        match result {
            Err(MetorexError::NonLocalReturn {
                value,
                location,
                home_frame,
            }) => {
                if home_frame.is_some_and(|home| home != frame) {
                    Err(MetorexError::NonLocalReturn {
                        value,
                        location,
                        home_frame,
                    })
                } else {
                    Ok(value)
                }
            }
            other => other,
        }
    }

    /// Refuse the keywords a call passed that the method declared no
    /// parameter for, unless it takes the rest in a `**` parameter. A method
    /// that declares no keywords at all takes them as a positional Hash.
    fn refuse_unknown_keywords(
        &mut self,
        keyword_hash: Option<&Object>,
        keyword_parameters: &[(String, Option<Expression>)],
        keyword_rest_parameter: Option<&str>,
    ) -> Result<(), MetorexError> {
        if keyword_parameters.is_empty() || keyword_rest_parameter.is_some() {
            return Ok(());
        }
        let Some(View::Dict(entries)) = keyword_hash.view() else {
            return Ok(());
        };
        let held = entries.borrow().clone();
        if !held.contains_key(crate::vm::param_binding::KWARGS_MARKER) {
            return Ok(());
        }
        let unknown: Vec<Object> = held
            .keys()
            .filter(|key| !crate::vm::native_methods::hash_methods::is_internal_key(key))
            .filter(|key| {
                !key.strip_prefix(':').is_some_and(|name| {
                    keyword_parameters
                        .iter()
                        .any(|(declared, _)| declared == name)
                })
            })
            .map(|key| crate::vm::native_methods::hash_methods::reconstruct_key(&held, key))
            .collect();
        if unknown.is_empty() {
            return Ok(());
        }
        let position = crate::lexer::Position::new(0, 0, 0);
        let mut named = Vec::with_capacity(unknown.len());
        for key in &unknown {
            named.push(self.get_inspect_representation(key, position)?);
        }
        let message = if named.len() == 1 {
            format!("unknown keyword: {}", named[0])
        } else {
            format!("unknown keywords: {}", named.join(", "))
        };
        Err(crate::vm::errors::simple_exception(
            "ArgumentError",
            &message,
            position,
        ))
    }

    /// Name the locals the keyword parameters' defaults assign, as
    /// `default: (unset = true)` does, for the whole body, whether or not
    /// the default is reached.
    fn define_keyword_default_locals(
        &mut self,
        keyword_parameters: &[(String, Option<Expression>)],
    ) {
        for (_, default_expr) in keyword_parameters {
            let Some(default_expr) = default_expr else {
                continue;
            };
            for name in crate::ast::collect_assigned_locals_in(default_expr) {
                if self.environment().get(&name).is_none() {
                    self.environment_mut().define(name, Object::Nil);
                }
            }
        }
    }

    /// Bind each keyword parameter to the value among `values` its source
    /// names, or to its default when it has none, in its place among the
    /// method's locals.
    pub(super) fn bind_passed_keywords(
        &mut self,
        keyword_parameters: &[(String, Option<Expression>)],
        sources: &[Option<usize>],
        values: &[Object],
    ) -> Result<(), MetorexError> {
        self.define_keyword_default_locals(keyword_parameters);
        for ((name, default_expr), source) in keyword_parameters.iter().zip(sources) {
            let value = match source {
                Some(at) => values[*at].clone(),
                None => default_expr
                    .as_ref()
                    .map_or(Ok(Object::Nil), |expr| self.evaluate_expression(expr))?,
            };
            let unbound = self.environment_mut().bind_frame_named(name, value);
            if let Err(value) = unbound {
                self.environment_mut().define(name.clone(), value);
            }
        }
        Ok(())
    }

    /// Bind named keyword parameters to the current scope.
    pub(crate) fn bind_keyword_params(
        &mut self,
        keyword_parameters: &[(String, Option<Expression>)],
        keyword_rest_parameter: Option<&str>,
        kwargs: crate::object::HashEntries,
    ) -> Result<(), MetorexError> {
        self.define_keyword_default_locals(keyword_parameters);
        // Ruby names every keyword the call left out, all of them in one
        // message rather than one message for the first.
        let missing: Vec<&String> = keyword_parameters
            .iter()
            .filter(|(name, default_expr)| {
                default_expr.is_none() && !kwargs.contains_key(name.as_str())
            })
            .map(|(name, _)| name)
            .collect();
        if !missing.is_empty() {
            let named = missing
                .iter()
                .map(|name| format!(":{}", name))
                .collect::<Vec<_>>()
                .join(", ");
            let message = if missing.len() == 1 {
                format!("missing keyword: {}", named)
            } else {
                format!("missing keywords: {}", named)
            };
            return Err(crate::vm::errors::simple_exception(
                "ArgumentError",
                &message,
                crate::lexer::Position::new(0, 0, 0),
            ));
        }
        for (name, default_expr) in keyword_parameters {
            let value = if let Some(v) = kwargs.get(name.as_str()) {
                v.clone()
            } else if let Some(expr) = default_expr {
                self.evaluate_expression(expr)?
            } else {
                return Err(MetorexError::runtime_error(
                    format!("Missing required keyword argument: {}", name),
                    crate::error::SourceLocation::new(0, 0, 0),
                ));
            };
            self.environment_mut().define(name.clone(), value);
        }

        // `**nil` names no parameter at all, so nothing is bound under it.
        let keyword_rest_parameter =
            keyword_rest_parameter.filter(|held| *held != crate::object::NO_KEYWORDS_PARAM);
        if let Some(rest_name) = keyword_rest_parameter {
            let declared: std::collections::HashSet<&str> = keyword_parameters
                .iter()
                .map(|(name, _)| name.as_str())
                .collect();
            let rest: crate::object::HashEntries = kwargs
                .iter()
                .filter(|(name, _)| !declared.contains(name.as_str()))
                .map(|(name, value)| {
                    let key = match name.strip_prefix(crate::vm::param_binding::NON_SYMBOL_KEY_MARK)
                    {
                        Some(key) => key.into(),
                        None => format!(":{}", name).into(),
                    };
                    (key, value.clone())
                })
                .collect();
            self.environment_mut().define(
                rest_name.to_string(),
                Object::Dict(std::rc::Rc::new(std::cell::RefCell::new(rest))),
            );
        }

        Ok(())
    }
}

/// Whether the native methods were found to answer nothing by `method`'s
/// name for a call on `class`, or on `called_on_module` itself, under the
/// method state `state`. The class's ancestors were looked at when the miss
/// was recorded, and they do not change.
/// Whether `method` is one of the core library's written in Ruby, which
/// stands for one MRI writes in C.
pub(super) fn of_the_core_library(method: &Method) -> bool {
    method.body_facts.of_the_core_library(|| {
        method.source_location.as_ref().is_none_or(|written| {
            written
                .filename
                .as_deref()
                .is_none_or(|file| file == "<internal:prelude>")
        })
    })
}

impl VirtualMachine {
    /// Record that the native methods answer nothing by `method`'s name for
    /// `receiver`, an instance of `class`, when the names they list say so
    /// without a call having asked them: what they answer follows from
    /// `class`, whose ancestors below Object are the program's own, and
    /// none of the names Object answers is `method`'s.
    pub(crate) fn note_native_miss_by_name(
        &self,
        class: &Rc<Class>,
        method: &Method,
        receiver: &Object,
    ) {
        if native_answer_follows_class(class, receiver)
            && ancestors_answer_nothing_natively(class)
            && !self.answers_natively(receiver, &method.name)
        {
            method
                .native_miss
                .record(class, crate::class::method_state());
        }
    }
}

pub(super) fn known_native_miss(
    class: &Rc<Class>,
    method: &Method,
    called_on_module: Option<&Rc<Class>>,
    state: u64,
    follows_class: bool,
) -> bool {
    match called_on_module {
        Some(module) => method
            .native_miss
            .recorded(module, state | crate::object::NativeMiss::CALLED_ON_MODULE),
        None => follows_class && method.native_miss.recorded(class, state),
    }
}

/// Whether an object is an instance of a String, Array, Set, Hash, or Regexp
/// subclass, which holds the value it stands for in an instance variable.
/// Whether what the native methods answer `receiver` by a name follows from
/// `class` and the method state alone: `receiver` is an instance of `class`
/// with no methods of its own, and `class` is one the program wrote directly
/// under Object, so nothing about the instance stands for a core value.
pub(super) fn native_answer_follows_class(
    class: &std::rc::Rc<crate::class::Class>,
    receiver: &crate::object::Object,
) -> bool {
    let crate::object::View::Instance(instance) = receiver.view() else {
        return false;
    };
    let instance = instance.borrow();
    std::rc::Rc::ptr_eq(&instance.class, class)
        && !instance.has_singleton_methods()
        && !instance.has_singleton_class()
        && !class.is_singleton_class()
}

/// Whether `class` and its superclasses below Object are classes of the
/// program's own, which no native table answers for, so what the native
/// methods answer one of its instances is decided by Object's.
fn ancestors_answer_nothing_natively(class: &std::rc::Rc<crate::class::Class>) -> bool {
    let mut cursor = Some(std::rc::Rc::clone(class));
    while let Some(current) = cursor {
        if current.name() == "Object" {
            return current
                .superclass
                .as_ref()
                .is_none_or(|root| root.name() == "BasicObject");
        }
        if current.is_singleton_class()
            || crate::vm::native_methods::names_a_native_owner(current.name())
        {
            return false;
        }
        cursor = current.superclass.clone();
    }
    false
}

fn backs_a_core_value(receiver: &crate::object::Object) -> bool {
    matches!(receiver.view(), crate::object::View::Instance(_))
        && crate::vm::native_methods::subclasses::subclass_backing(receiver).is_some()
}

/// Whether a method was written by the program rather than by the core
/// library. A library `def self.name` stays behind the native table, where
/// one a program writes stands in front of it.
pub(crate) fn written_by_the_program(method: &std::rc::Rc<crate::object::Method>) -> bool {
    if !method.body.is_empty() {
        return method.body.opens_in_the_program();
    }
    // An empty body has no statement to place, so its definition's place
    // tells it apart from a stub standing for a native method.
    method
        .source_location
        .as_ref()
        .and_then(|written| written.filename.as_deref())
        .is_some_and(|file| !file.starts_with(crate::vm::INTERNAL_FILE_PREFIX))
}

/// `**nil` says a method takes no keyword arguments, so a call that passes
/// any is refused.
fn refuse_keywords_for_none_declared(
    keyword_rest_parameter: Option<&str>,
    kwargs: &crate::object::HashEntries,
) -> Result<(), MetorexError> {
    if keyword_rest_parameter == Some(crate::object::NO_KEYWORDS_PARAM) && !kwargs.is_empty() {
        return Err(crate::vm::errors::simple_exception(
            "ArgumentError",
            "no keywords accepted",
            crate::lexer::Position::new(0, 0, 0),
        ));
    }
    Ok(())
}

/// The file and encoding a method body's caller ran in, put aside while
/// the body runs in its own.
pub(super) type SavedFile = Option<(Option<Rc<str>>, Option<String>)>;

/// The frame a method body runs under, with what the caller had in its
/// place.
pub(super) struct OpenedFrame {
    pub(super) frame: u64,
    saved_frame: Option<u64>,
    saved_lexical_home: Option<Option<u64>>,
}

impl VirtualMachine {
    /// Make the file `method` was defined in current. The body runs there,
    /// which is what a backtrace entry for a call made from it has to name,
    /// and a literal in it is written in the encoding that file names.
    pub(super) fn enter_method_file(&mut self, method: &Method) -> SavedFile {
        let written_in = method
            .source_location
            .as_ref()
            .and_then(|location| location.filename.as_ref());
        let entered =
            written_in.map(|named| method.body_facts.entered_file(|| self.entered_file(named)));
        let current = self.current_source_file.as_ref();
        let in_its_file = match (&entered, current) {
            (Some((file, _)), Some(current)) => Rc::ptr_eq(file, current) || file == current,
            (None, None) => true,
            _ => false,
        };
        if in_its_file {
            return None;
        }
        let (file, encoding) = match entered {
            Some((file, encoding)) => (Some(Rc::clone(file)), encoding.clone()),
            None => (None, None),
        };
        Some((
            std::mem::replace(&mut self.current_source_file, file),
            std::mem::replace(&mut self.current_source_encoding, encoding),
        ))
    }

    /// Put back the file `enter_method_file` set aside.
    pub(super) fn leave_method_file(&mut self, saved: SavedFile) {
        if let Some((file, encoding)) = saved {
            self.current_source_file = file;
            self.current_source_encoding = encoding;
        }
    }

    /// Give a body of `method` a frame id of its own. A `return` written in
    /// a block created inside the body unwinds to this invocation and no
    /// other, so the body runs under an id the blocks it makes record. A
    /// `def` the body runs installs in `definee`.
    pub(super) fn open_method_frame(
        &mut self,
        method: &Method,
        definee: Option<Rc<Class>>,
    ) -> OpenedFrame {
        let frame = self.next_method_frame;
        self.next_method_frame += 1;
        let saved_frame = self.current_method_frame.replace(frame);
        self.record_running_frame(method, frame);
        // A block opened in this body belongs to this method, whatever block
        // the call was made from.
        let saved_lexical_home = self.lexical_home_frame.take();
        self.live_frames.push(frame);
        if let Some(definee) = definee {
            self.method_definees.insert_new(
                frame,
                (
                    self.def_scope_stack.len(),
                    crate::vm::core::Definee::Class(definee),
                ),
            );
        }
        OpenedFrame {
            frame,
            saved_frame,
            saved_lexical_home,
        }
    }

    /// `open_method_frame` for a body no block can take as its home and no
    /// `def` runs in, whose frame needs no entry among the live frames or
    /// the definees.
    pub(super) fn open_homeless_method_frame(&mut self, method: &Method) -> OpenedFrame {
        let frame = self.next_method_frame;
        self.next_method_frame += 1;
        let saved_frame = self.current_method_frame.replace(frame);
        self.record_running_frame(method, frame);
        let saved_lexical_home = self.lexical_home_frame.take();
        OpenedFrame {
            frame,
            saved_frame,
            saved_lexical_home,
        }
    }

    /// Put back what `open_homeless_method_frame` replaced.
    pub(super) fn close_homeless_method_frame(&mut self, opened: OpenedFrame) {
        self.current_method_frame = opened.saved_frame;
        self.lexical_home_frame = opened.saved_lexical_home;
    }

    /// Put back what `open_method_frame` replaced.
    pub(super) fn close_method_frame(&mut self, opened: OpenedFrame) {
        self.current_method_frame = opened.saved_frame;
        self.lexical_home_frame = opened.saved_lexical_home;
        self.method_definees.remove(&opened.frame);
        self.leave_live_frame(opened.frame);
    }
}

/// Count the call `start_counting_call` began counting, with the
/// allocations made since.
fn finish_counting_call(counted: Option<(String, String, u64)>) {
    if let Some((caller, callee, allocations_before)) = counted {
        let made = crate::vm::counters::allocations_so_far() - allocations_before;
        crate::vm::counters::count_call(&caller, &callee, made);
    }
}

/// What a method body run under `frame` answers: a `return` from a block
/// made in it, which unwound to it, is the value it returns.
pub(super) fn returned_to(
    frame: u64,
    result: Result<Object, MetorexError>,
) -> Result<Object, MetorexError> {
    match result {
        Err(MetorexError::NonLocalReturn {
            value,
            location,
            home_frame,
        }) => {
            if home_frame.is_some_and(|home| home != frame) {
                Err(MetorexError::NonLocalReturn {
                    value,
                    location,
                    home_frame,
                })
            } else {
                Ok(value)
            }
        }
        other => other,
    }
}

impl VirtualMachine {
    /// Take a method invocation off the live list. Threads interleave their
    /// calls on one list, so the invocation ending is not always the last
    /// one added, and it is removed by its number.
    fn leave_live_frame(&mut self, frame: u64) {
        if let Some(at) = self.live_frames.iter().rposition(|held| *held == frame) {
            self.live_frames.remove(at);
        }
    }
}

/// The name a call of `method` runs under, `Ledger#total` or
/// `Ledger.open`, and the name it was defined as. A method whose owner
/// is recorded keeps both once made; an alias, whose owner's name can
/// still change, makes them each time.
pub(crate) fn frame_names_for(
    method: &Rc<crate::object::Method>,
    class: &Rc<crate::class::Class>,
    method_name: &str,
    on_a_module: bool,
) -> (Rc<str>, Rc<str>, Rc<str>) {
    let slot = usize::from(on_a_module);
    // An alias is named for the module the method it copies was written
    // in, which keeps its name once that name is permanent.
    let cacheable = method
        .provenance
        .alias_origin
        .as_ref()
        .is_none_or(|origin| origin.has_permanent_name());
    if cacheable
        && let Some((callee, frame_name, defined, called_through)) =
            &method.frame_names.slots().borrow()[slot]
        && **callee == *method_name
        && called_through
            .as_deref()
            .is_none_or(|called_through| called_through == class.name())
    {
        return (Rc::clone(callee), Rc::clone(frame_name), Rc::clone(defined));
    }
    // Prefer the method's original owner class (if recorded) over the
    // class we dispatched through. For aliased/mixed-in methods this
    // lets `super` walk from the method's true defining class. An alias
    // is named for the module the method it copies was written in.
    let owning_class_name = method
        .provenance
        .alias_origin
        .as_ref()
        .map(|origin| origin.ruby_name())
        .or_else(|| method.owner.clone())
        .unwrap_or_else(|| class.name().to_string());
    // `super` follows the definition, so the frame is named for the
    // method as defined even when it was reached through an alias.
    let defined: Rc<str> = method
        .provenance
        .original_name
        .as_deref()
        .unwrap_or(method_name)
        .into();
    let separator = if on_a_module { "." } else { "#" };
    let frame_name: Rc<str> = format!("{owning_class_name}{separator}{defined}").into();
    let callee: Rc<str> = method_name.into();
    if cacheable {
        method.frame_names.slots().borrow_mut()[slot] = Some((
            Rc::clone(&callee),
            Rc::clone(&frame_name),
            Rc::clone(&defined),
            (method.owner.is_none() && method.provenance.alias_origin.is_none())
                .then(|| Rc::from(class.name())),
        ));
    }
    (callee, frame_name, defined)
}
