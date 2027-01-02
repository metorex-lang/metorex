//! A call of a method written in Ruby that fills every positional
//! parameter it declares, whose defaults then never run, and which
//! no refinement, native method, stub, trace, or coverage count stands in
//! front of, enters the body without the checks for them. A method
//! `define_method` made from a block enters so when its body holds its
//! parameters in registers and makes no call by name, which leaves nothing
//! in it to read the locals the block closed over.

use super::call_frame::{UnrecordedBody, line_opened_on};
use super::method_execution::{
    backs_a_core_value, frame_names_for, known_native_miss, native_miss_class, of_the_core_library,
    returned_to,
};
use super::param_binding::{PassedKeywords, bind_params};
use super::utils::position_to_location;
use super::{CallFrame, VirtualMachine};
use crate::bytecode::instruction::Instruction;
use crate::bytecode::unit::Unit;
use crate::class::Class;
use crate::error::{MetorexError, StackFrame};
use crate::lexer::Position;
use crate::object::{Method, Object, OptionView, PlainEntry, View};
use crate::vm::units::Compiled;
use std::rc::Rc;

/// Whether what `method` is lets a call of it enter plainly, whatever it is
/// called with: a body written in the program, outside the core library,
/// taking positional parameters, optional ones included, keyword
/// parameters, and a block parameter, with no default assigning a local,
/// and carrying
/// nothing a block, an alias, or a bound `Method` gives it.
fn plain(method: &Method) -> bool {
    plain_refusal(method).is_none()
}

/// What keeps every call of `method` from entering plainly, by the name the
/// counters report it under, or None when nothing does.
fn plain_refusal(method: &Method) -> Option<&'static str> {
    let provenance = &method.provenance;
    let signature = &method.signature;
    let refusals = [
        (method.is_undefined, "undefined"),
        (provenance.c_function.is_some(), "C function"),
        (provenance.native_alias.is_some(), "native alias"),
        (provenance.bound_self.is_some(), "bound self"),
        (method.body.is_empty(), "no body"),
        (
            !made_from_a_block(method)
                && (provenance.captured_vars.is_some()
                    || provenance.block_label.is_some()
                    || !provenance.captured_def_scope.is_empty()),
            "captures",
        ),
        (
            crate::vm::method_execution::defined_in_refinement(method),
            "defined in a refinement",
        ),
        (provenance.captured_constant_home.is_some(), "constant home"),
        (method.receiver().is_some(), "receiver"),
        (
            signature
                .default_parameters
                .iter()
                .any(|(_, default)| !crate::ast::collect_assigned_locals_in(default).is_empty()),
            "default assigning a local",
        ),
        (signature.variadic_param.is_some(), "rest parameter"),
        (
            signature.keyword_rest_parameter.is_some(),
            "keyword rest parameter",
        ),
        (
            method
                .parameters
                .iter()
                .any(|name| name.starts_with(crate::object::DESTRUCTURED_GROUP_PREFIX)),
            "destructured parameter",
        ),
        (
            crate::vm::tracepoint::reported_as_c(method),
            "reported as C",
        ),
        (of_the_core_library(method), "core library"),
        (
            crate::vm::jit::attributes::plain_reader(method).is_some(),
            "attribute reader",
        ),
    ];
    refusals
        .into_iter()
        .find_map(|(refused, reason)| refused.then_some(reason))
}

/// The refusal `plain_entry_refusal` answers when what the method is keeps
/// it from entering plainly, which `general_entry_reason` names in full.
const NOT_PLAIN: &str = "not plain";

/// Why the native methods were not known to leave a call on `receiver`,
/// found on `class`, unanswered.
fn native_answer_refusal(receiver: &Object) -> &'static str {
    match receiver.view() {
        View::Class(_) | View::Module(_) => "native method may answer: no miss recorded",
        View::Instance(_) if native_miss_class(receiver).is_none() => {
            "native method may answer: methods of its own"
        }
        View::Instance(_) => "native method may answer: no miss recorded",
        _ => "native method may answer: not an instance",
    }
}

/// The refusal `plain_entry_refusal` answers when a native method may
/// answer the call, which `general_entry_reason` names in full.
const NATIVE_MAY_ANSWER: &str = "native method may answer";

/// Whether `method` is one `define_method` made from a block.
fn made_from_a_block(method: &Method) -> bool {
    method.provenance.captured_vars.is_some() && method.provenance.block_label.is_some()
}

/// Whether a body `define_method` was handed, compiled to `unit`, enters
/// plainly: it holds its parameters in registers, takes no keywords and no
/// block parameter, makes
/// no call by name, and neither defines, assigns a constant, yields, calls
/// `super`, nor redoes, each of which reads the frame the block was
/// written in.
fn block_body_enters_plainly(method: &Method, unit: &Unit) -> bool {
    let form = unit.plain_form();
    method.signature.keyword_parameters.is_empty()
        && method.signature.block_parameter.is_none()
        && form
            .local_registers
            .as_ref()
            .is_some_and(|locals| locals.frame_unpushed)
        && !form.instructions.iter().any(|instruction| {
            matches!(
                instruction,
                Instruction::Define { .. }
                    | Instruction::SetConstant { .. }
                    | Instruction::FindBlock { .. }
                    | Instruction::CallSuper { .. }
                    | Instruction::ExitRedo
            )
        })
}

/// Whether `receiver` is an object made by `Object.new`, `main` among them,
/// for which a method the program wrote runs its own body ahead of any the
/// native methods answer.
fn stands_on_a_plain_object(receiver: &Object, object_class: &Rc<Class>) -> bool {
    matches!(receiver.view(), View::Instance(held)
        if { let class = &held.borrow().class;
            Rc::ptr_eq(class, object_class) || class.ruby_name_is("Object") })
}

impl VirtualMachine {
    /// Whether this call of `method` on `receiver` can
    /// enter plainly: nothing watches calls, no refinement is active, the
    /// native methods have no answer for it, and the arguments
    /// fill its parameters as they are.
    pub(super) fn enters_plainly(
        &self,
        method: &Method,
        receiver: &Object,
        arguments: &[Object],
        passed: Option<&PassedKeywords>,
    ) -> bool {
        self.plain_entry_refusal(method, receiver, arguments, passed)
            .is_none()
    }

    /// What keeps this call from entering plainly, by the name the counters
    /// report it under, or None when nothing does.
    pub(super) fn plain_entry_refusal(
        &self,
        method: &Method,
        receiver: &Object,
        arguments: &[Object],
        passed: Option<&PassedKeywords>,
    ) -> Option<&'static str> {
        if method
            .body_facts
            .plain_entry(|| self.plain_entry_of(method))
            .is_none()
        {
            return Some(NOT_PLAIN);
        }
        // A call site hands its keywords on as values only to a method
        // declaring keyword parameters, each of which they fill.
        let positional = match passed {
            Some(passed) => arguments.len() - passed.count,
            None if !method.signature.keyword_parameters.is_empty() => {
                return Some("keywords in a Hash");
            }
            None => {
                // Keywords handed to a method declaring none arrive as a
                // Hash the general path unmarks.
                if matches!(arguments.last().view(), Some(View::Dict(entries))
                    if entries.borrow().contains_key(crate::vm::param_binding::KWARGS_MARKER))
                {
                    return Some("keywords to a method declaring none");
                }
                arguments.len()
            }
        };
        if positional != method.parameters.len() {
            return Some("argument count");
        }
        if !self.tracepoints.is_empty() || self.coverage.is_some() {
            return Some("trace or coverage");
        }
        if !stands_on_a_plain_object(receiver, &self.object_class)
            && !known_native_miss(method, receiver, crate::class::method_state())
            && !(method.body.opens_in_the_program() && backs_a_core_value(receiver))
        {
            return Some(NATIVE_MAY_ANSWER);
        }
        None
    }

    /// What keeps a call that does not enter plainly from it, by the name
    /// the counters report it under.
    pub(super) fn general_entry_reason(
        &self,
        method: &Method,
        receiver: &Object,
        arguments: &[Object],
        passed: Option<&PassedKeywords>,
    ) -> &'static str {
        let refusal = self.plain_entry_refusal(method, receiver, arguments, passed);
        match refusal.expect("a call taking the general entry was refused the plain one") {
            NOT_PLAIN => plain_refusal(method).unwrap_or("block body"),
            NATIVE_MAY_ANSWER => native_answer_refusal(receiver),
            reason => reason,
        }
    }

    /// What a plain call of `method` leaves out, or None when what the
    /// method is keeps it from entering plainly.
    fn plain_entry_of(&self, method: &Method) -> Option<PlainEntry> {
        let from_a_block = made_from_a_block(method);
        let compiled = plain(method).then(|| self.method_compiled(method))?;
        (!from_a_block
            || matches!(compiled, Compiled::Unit(unit) if block_body_enters_plainly(method, unit)))
        .then(|| {
            let entry = entry_from(compiled);
            PlainEntry {
                from_a_block,
                lean: entry.in_registers
                    && entry.frame_unpushed
                    && entry.running_unpushed
                    && method.provenance.captured_def_scope.is_empty(),
                ..entry
            }
        })
    }

    /// Run `method`'s body for `receiver` with `arguments` once
    /// `enters_plainly` has said it can, through the lean entry when its
    /// body and the keywords passed let it.
    pub(super) fn enter_plain(
        &mut self,
        class: Rc<Class>,
        method: Rc<Method>,
        receiver: Object,
        arguments: Vec<Object>,
        passed: Option<PassedKeywords>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        let caller_depth = self.refinement_scopes.len();
        let caller_scopes = self.enter_method_refinements(&method);
        let entry = method.body_facts.known_plain_entry();
        let answered = if entry.lean
            && passed
                .as_ref()
                .is_none_or(|held| held.sources.iter().all(Option::is_some))
        {
            self.enter_lean_method(class, method, receiver, arguments, passed, position, entry)
        } else {
            self.enter_plain_method(class, method, receiver, arguments, passed, position)
        };
        if caller_scopes.is_some() {
            self.leave_method_refinements(caller_scopes, caller_depth);
        }
        answered
    }

    /// Run the body of a method whose entry is lean: it holds its locals
    /// and any keywords passed in registers, runs on its caller's
    /// running-code record, parked `$~` and refinement scopes, under no
    /// frame id, class-variable home, or def scope of its own.
    #[allow(clippy::too_many_arguments)]
    fn enter_lean_method(
        &mut self,
        class: Rc<Class>,
        method: Rc<Method>,
        receiver: Object,
        arguments: Vec<Object>,
        passed: Option<PassedKeywords>,
        position: Position,
        entry: PlainEntry,
    ) -> Result<Object, MetorexError> {
        self.warn_block_the_method_ignores(&method, &class, position)?;
        self.user_def_nesting += 1;
        let from_a_block = entry.from_a_block;
        if !entry.records_unpushed {
            self.push_nesting(&method, from_a_block);
        }
        let unrecorded = UnrecordedBody {
            records_below: self.running_code.len() as u32,
            native_calls_before: std::mem::take(&mut self.native_calls_running),
        };
        let frame_file = self.frames_file();
        let on_a_module = made_on_a_module(&receiver);
        let mut frame = CallFrame::method_named_later(Rc::clone(&method), class, on_a_module)
            .entered_at(position.line as usize, position.column as usize)
            .with_source_file(frame_file)
            .unrecorded(Some(unrecorded));
        frame.entered_from(self.environment.standing());
        self.call_stack.push(frame);
        let compiled = self.method_compiled(&method);
        let block = self.pending_block.take().filter(|_| !from_a_block);
        let bound_block = bound_block(&method, &block);
        let layout = match compiled {
            Compiled::Unit(unit) => unit.frame_layout.as_ref(),
            Compiled::Refused(_) => None,
        };
        self.environment_mut()
            .enter_unpushed_method_frame(receiver, block, layout);
        if self.handed_literal.is_some()
            && let Some(handed) = self.handed_literal.take()
            && !from_a_block
        {
            self.environment_mut()
                .hold_handed_block(crate::vm::unmade_block::HandedBlock::Unmade(handed));
        }
        let saved_file = self.enter_method_file(&method);
        let result = match &passed {
            Some(passed)
                if !passed
                    .sources
                    .iter()
                    .enumerate()
                    .all(|(at, source)| *source == Some(at)) =>
            {
                self.run_with_keywords_declared_order(
                    &method,
                    compiled,
                    &arguments,
                    passed,
                    bound_block,
                )
            }
            _ => {
                let mut arguments = arguments;
                arguments.extend(bound_block);
                self.run_plain_method_body(&method, compiled, &arguments)
            }
        };
        if let Err(error) = &result {
            self.trace_error_leaving_frame(error);
        }
        self.leave_method_file(saved_file);
        let traced_receiver = (!self.tracepoints.is_empty()).then(|| self.read_traced_receiver());
        self.environment_mut().leave_unpushed_method_frame();
        let mut result = returned_to(UNISSUED_FRAME, result);
        if let Some(receiver) = traced_receiver {
            result = self.hear_lean_return(&method, result, receiver, position);
        }
        if result.is_err() {
            return self.leave_lean_method_failing(result, position, entry, unrecorded);
        }
        let left_unrecorded = self
            .call_stack
            .last()
            .is_some_and(CallFrame::runs_unrecorded);
        self.call_stack
            .truncate(self.call_stack.len().saturating_sub(1));
        self.leave_lean_method(entry, left_unrecorded, unrecorded);
        result
    }

    /// Put back what `enter_lean_method` changed after its call-stack entry
    /// is gone.
    fn leave_lean_method(
        &mut self,
        entry: PlainEntry,
        left_unrecorded: bool,
        unrecorded: UnrecordedBody,
    ) {
        if !entry.records_unpushed {
            self.pop_nesting(entry.from_a_block);
        }
        self.user_def_nesting = self.user_def_nesting.saturating_sub(1);
        if left_unrecorded {
            self.native_calls_running = unrecorded.native_calls_before;
        } else {
            self.leave_running_code();
        }
    }

    /// Leave a lean call whose body failed, naming its frame in the error.
    #[cold]
    fn leave_lean_method_failing(
        &mut self,
        result: Result<Object, MetorexError>,
        position: Position,
        entry: PlainEntry,
        unrecorded: UnrecordedBody,
    ) -> Result<Object, MetorexError> {
        if let Err(error) = &result {
            self.trace_error_leaving_frame(error);
        }
        let frame = self.call_stack.pop().expect("a lean call's entry");
        let named = frame.shared_name().to_string();
        self.leave_lean_method(entry, frame.runs_unrecorded(), unrecorded);
        result.map_err(|error| {
            error.with_stack_frame(StackFrame::new(named, position_to_location(position)))
        })
    }

    /// Hold the `binding` a trace switched on in a body reads off the
    /// `return` event, which sees the method's own locals, and answer the
    /// body's `self` for the event.
    #[cold]
    fn read_traced_receiver(&mut self) -> Object {
        self.traced_binding = self
            .call_native_function("binding_kernel", Vec::new(), Position::new(0, 0, 0))
            .ok();
        self.environment()
            .get(crate::scope::SELF)
            .unwrap_or(Object::Nil)
    }

    /// Let a trace the lean body switched on hear the method return.
    #[cold]
    fn hear_lean_return(
        &mut self,
        method: &Rc<Method>,
        result: Result<Object, MetorexError>,
        receiver: Object,
        position: Position,
    ) -> Result<Object, MetorexError> {
        let Ok(value) = &result else {
            return result;
        };
        let frame = self.call_stack.last().expect("a lean call's entry");
        let on_a_module = frame.plain_on_a_module();
        let class = frame.plain_class().cloned().expect("a lean call's entry");
        match self.fire_method_event(
            "return",
            crate::vm::tracepoint::TracedMethod {
                name: &frame_names_for(method, &class, &method.name, on_a_module).0,
                method,
                found_on: &class,
                receiver: &receiver,
            },
            Some(value),
            position,
        ) {
            Ok(()) => result,
            Err(error) => Err(error),
        }
    }

    /// Run `method`'s body with the keywords `passed` names written into
    /// the registers after the positional arguments, in the order the
    /// method declares them, and the block its block parameter binds, when
    /// it declares one, after them.
    fn run_with_keywords_declared_order(
        &mut self,
        method: &Method,
        compiled: &Compiled,
        arguments: &[Object],
        passed: &PassedKeywords,
        bound_block: Option<Object>,
    ) -> Result<Object, MetorexError> {
        let positional_end = arguments.len() - passed.count;
        let keywords = &arguments[positional_end..];
        let mut declared = Vec::with_capacity(arguments.len() + 1);
        declared.extend_from_slice(&arguments[..positional_end]);
        declared.extend(
            passed
                .sources
                .iter()
                .flatten()
                .map(|at| keywords[*at].clone()),
        );
        declared.extend(bound_block);
        self.run_plain_method_body(method, compiled, &declared)
    }

    /// Run `method`'s body for `receiver` with `arguments`, once
    /// `enters_plainly` has said it can.
    pub(super) fn enter_plain_method(
        &mut self,
        class: Rc<Class>,
        method: Rc<Method>,
        receiver: Object,
        arguments: Vec<Object>,
        passed: Option<PassedKeywords>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        self.warn_block_the_method_ignores(&method, &class, position)?;
        self.user_def_nesting += 1;
        let caller_depth = self.refinement_scopes.len();
        let compiled = self.method_compiled(&method);
        let entry = method.body_facts.known_plain_entry();
        let from_a_block = entry.from_a_block;
        if !entry.running_unpushed {
            self.push_running_method(&method, &class);
        }
        if !entry.records_unpushed {
            self.push_nesting(&method, from_a_block);
        }
        // A body that only reads constants and its block, moves values and
        // works operators sets neither `$~` nor `$_` and makes no block, so
        // it runs on its caller's and keeps its running-code record for a
        // trace switched on while it runs to ask for.
        let unrecorded = entry.running_unpushed.then(|| UnrecordedBody {
            records_below: self.running_code.len() as u32,
            native_calls_before: std::mem::take(&mut self.native_calls_running),
        });
        if unrecorded.is_none() {
            self.enter_running_code(
                method.body_facts.places(&method),
                line_opened_on(&method, position.line as usize),
            );
        }
        let frame_file = self.frames_file();
        let on_a_module = made_on_a_module(&receiver);
        let mut frame =
            CallFrame::method_named_later(Rc::clone(&method), Rc::clone(&class), on_a_module)
                .entered_at(position.line as usize, position.column as usize)
                .with_source_file(frame_file)
                .unrecorded(unrecorded);
        frame.entered_from(self.environment.standing());
        self.call_stack.push(frame);
        if unrecorded.is_none() {
            self.park_last_match_and_line();
        }
        let (mut result, traced_receiver) =
            self.run_plain_body(&method, compiled, receiver, arguments, passed, entry);
        // A trace the body switched on hears the method return.
        if let Ok(value) = &result
            && let Some(traced_receiver) = &traced_receiver
            && let Err(error) = self.fire_method_event(
                "return",
                crate::vm::tracepoint::TracedMethod {
                    name: &frame_names_for(&method, &class, &method.name, on_a_module).0,
                    method: &method,
                    found_on: &class,
                    receiver: traced_receiver,
                },
                Some(value),
                position,
            )
        {
            result = Err(error);
        }
        if unrecorded.is_none() {
            self.unpark_last_match_and_line();
        }
        if let Err(error) = &result {
            self.trace_error_leaving_frame(error);
        }
        let left_unrecorded = self
            .call_stack
            .last()
            .is_some_and(CallFrame::runs_unrecorded);
        self.call_stack
            .truncate(self.call_stack.len().saturating_sub(1));
        if !entry.records_unpushed {
            self.pop_nesting(from_a_block);
        }
        if !entry.running_unpushed {
            self.class_var_cref_stack.pop();
            self.running_methods.pop();
        }
        self.refinement_scopes.truncate(caller_depth);
        if let Some(innermost) = self.refinement_scopes.last_mut() {
            innermost.clear();
        }
        self.user_def_nesting = self.user_def_nesting.saturating_sub(1);
        let finished = result.map_err(|error| {
            error.with_stack_frame(StackFrame::new(
                frame_names_for(&method, &class, &method.name, on_a_module)
                    .1
                    .to_string(),
                position_to_location(position),
            ))
        });
        match unrecorded {
            Some(body) if left_unrecorded => self.native_calls_running = body.native_calls_before,
            _ => self.leave_running_code(),
        }
        finished
    }

    /// Push the running-method and class-variable entries of a plain call
    /// of `method` found on `class`.
    fn push_running_method(&mut self, method: &Rc<Method>, class: &Rc<Class>) {
        self.running_methods.push(crate::vm::core::RunningMethod {
            method: Rc::clone(method),
            arguments: Vec::new(),
            frame: None,
            owner: method
                .provenance
                .alias_origin
                .clone()
                .or_else(|| method.owner_class.clone())
                .or_else(|| Some(Rc::clone(class))),
        });
        self.class_var_cref_stack.push(
            method
                .captured_nesting
                .first()
                .cloned()
                .or_else(|| method.provenance.captured_def_scope.last().cloned())
                .or_else(|| Some(Rc::clone(class))),
        );
    }

    /// Push the constant nesting a plain call of `method` reads.
    fn push_nesting(&mut self, method: &Method, from_a_block: bool) {
        // A body from a block reads constants as the block does, from
        // Object when it was written at the top level.
        if from_a_block {
            self.enter_block_nesting(method.captured_nesting.clone());
        } else {
            self.method_nesting_stack
                .push(method.captured_nesting.clone());
        }
    }

    /// Pop the nesting `push_nesting` pushed.
    fn pop_nesting(&mut self, from_a_block: bool) {
        if from_a_block {
            self.leave_block_nesting();
        } else {
            self.method_nesting_stack.pop();
        }
    }

    fn run_plain_body(
        &mut self,
        method: &Method,
        compiled: &Compiled,
        self_value: Object,
        arguments: Vec<Object>,
        passed: Option<PassedKeywords>,
        entry: PlainEntry,
    ) -> (Result<Object, MetorexError>, Option<Object>) {
        // A body from a block keeps the `block_given?` of the frame the
        // block was written in.
        let from_a_block = entry.from_a_block;
        let block = self.pending_block.take().filter(|_| !from_a_block);
        let bound_block = bound_block(method, &block);
        let layout = match compiled {
            Compiled::Unit(unit) => unit.frame_layout.as_ref(),
            Compiled::Refused(_) => None,
        };
        let PlainEntry {
            in_registers,
            frame_unpushed,
            running_unpushed,
            ..
        } = entry;
        // Keywords filling every keyword parameter are written into the
        // registers after the positional arguments, in the order the
        // method declares them.
        let keywords_in_registers = in_registers
            && passed
                .as_ref()
                .is_some_and(|held| held.sources.iter().all(Option::is_some));
        let unpushed = frame_unpushed && (passed.is_none() || keywords_in_registers);
        if unpushed {
            self.environment_mut()
                .enter_unpushed_method_frame(self_value, block, layout);
        } else {
            self.environment_mut()
                .enter_method_frame(self_value, block, layout);
        }
        if self.handed_literal.is_some()
            && let Some(handed) = self.handed_literal.take()
            && !from_a_block
        {
            self.environment_mut()
                .hold_handed_block(crate::vm::unmade_block::HandedBlock::Unmade(handed));
        }
        // Where the block was written is the lexical scope its body reads.
        let saved_def_scope = (!method.provenance.captured_def_scope.is_empty()).then(|| {
            std::mem::replace(
                &mut self.def_scope_stack,
                method.provenance.captured_def_scope.clone(),
            )
        });
        // A body that reads no class variable and makes no block needs
        // neither a class-variable home nor a frame id of its own.
        let saved_class_var_home =
            (!running_unpushed).then(|| std::mem::take(&mut self.class_var_home));
        let saved_file = self.enter_method_file(method);
        let opened = if running_unpushed {
            None
        } else if frame_unpushed {
            Some(self.open_homeless_method_frame(method))
        } else {
            Some(self.open_method_frame(method, method.definee.clone()))
        };
        let frame = opened
            .as_ref()
            .map_or(UNISSUED_FRAME, |opened| opened.frame);
        let result = (|| -> Result<Object, MetorexError> {
            let positional_end = arguments.len() - passed.as_ref().map_or(0, |held| held.count);
            let positional = &arguments[..positional_end];
            if !in_registers {
                bind_params(self, &method.parameters, positional, &[], &[], &None)?;
            }
            if keywords_in_registers && let Some(passed) = &passed {
                let in_declared_order = passed
                    .sources
                    .iter()
                    .enumerate()
                    .all(|(at, source)| *source == Some(at));
                if in_declared_order && bound_block.is_none() {
                    return self.run_plain_method_body(method, compiled, &arguments);
                }
                return self.run_with_keywords_declared_order(
                    method,
                    compiled,
                    &arguments,
                    passed,
                    bound_block,
                );
            }
            if let Some(passed) = &passed {
                self.bind_passed_keywords(
                    &method.signature.keyword_parameters,
                    &passed.sources,
                    &arguments[positional_end..],
                )
                .map_err(|error| self.keyword_error_in_callee(error, method))?;
            }
            if let (Some(name), Some(value)) = (&method.signature.block_parameter, bound_block) {
                if in_registers && passed.is_none() {
                    let mut with_block = Vec::with_capacity(positional.len() + 1);
                    with_block.extend_from_slice(positional);
                    with_block.push(value);
                    return self.run_plain_method_body(method, compiled, &with_block);
                }
                self.environment_mut().define(name.clone(), value);
            }
            self.run_plain_method_body(method, compiled, positional)
        })();
        if let Err(error) = &result {
            self.trace_error_leaving_frame(error);
        }
        self.leave_method_file(saved_file);
        if let Some(home) = saved_class_var_home {
            self.class_var_home = home;
        }
        if let Some(previous) = saved_def_scope {
            self.def_scope_stack = previous;
        }
        match opened {
            Some(opened) if frame_unpushed => self.close_homeless_method_frame(opened),
            Some(opened) => self.close_method_frame(opened),
            None => {}
        }
        // A trace the body switched on reads `binding` and `self` off the
        // `return` event, which sees the method's own locals.
        let traced_receiver = (!self.tracepoints.is_empty()).then(|| {
            self.traced_binding = self
                .call_native_function("binding_kernel", Vec::new(), Position::new(0, 0, 0))
                .ok();
            self.environment()
                .get(crate::scope::SELF)
                .unwrap_or(Object::Nil)
        });
        if unpushed {
            self.environment_mut().leave_unpushed_method_frame();
        } else {
            self.environment_mut().leave_frame();
        }
        (returned_to(frame, result), traced_receiver)
    }
}

/// Whether a call on `receiver` is made on a class or module itself, which
/// names its frame with a dot.
fn made_on_a_module(receiver: &Object) -> bool {
    matches!(receiver.view(), View::Class(_) | View::Module(_))
}

/// What `method`'s block parameter binds when it declares one: the call's
/// block, or nil for a call without one.
fn bound_block(method: &Method, block: &Option<Object>) -> Option<Object> {
    method
        .signature
        .block_parameter
        .is_some()
        .then(|| block.clone().unwrap_or(Object::Nil))
}

/// The frame id a body run without one hands `returned_to`, which no `return`
/// names as its home.
const UNISSUED_FRAME: u64 = u64::MAX;

/// What a method compiled to `compiled` lets a plain call of it leave out.
fn entry_from(compiled: &Compiled) -> PlainEntry {
    let Compiled::Unit(unit) = compiled else {
        return PlainEntry::default();
    };
    unit.plain_form()
        .local_registers
        .as_ref()
        .map_or(PlainEntry::default(), |locals| PlainEntry {
            in_registers: true,
            frame_unpushed: locals.frame_unpushed,
            records_unpushed: locals.records_unpushed,
            running_unpushed: locals.running_unpushed,
            from_a_block: false,
            lean: false,
        })
}
