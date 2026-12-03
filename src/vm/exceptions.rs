// Exception handling for the Metorex VM.
// This module handles raise and begin/rescue/else/ensure blocks.

use super::core::VirtualMachine;
use super::utils::*;
use crate::object::{OptionView, View};

use crate::error::MetorexError;
use crate::lexer::Position;
use crate::object::Object;
use std::rc::Rc;

impl VirtualMachine {
    /// The exception a `raise` statement raises, given what was written
    /// after it evaluated, or None for a bare `raise`.
    pub(crate) fn statement_raise(
        &mut self,
        written: Option<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        let written_one = written.is_some();
        let exception_obj = if let Some(value) = written {
            // If it's already an Exception object, use it directly
            // If it's a String, create a RuntimeError exception
            // If it's a Class (exception class), instantiate it
            match value.view() {
                View::Exception(_) => value,
                View::String(_) => runtime_error_from(&value),
                View::Class(class) => {
                    // Instantiated the way `raise` does it, so the class
                    // travels with the exception and a subclass that writes
                    // its own `initialize` or `to_s` is honored.
                    let built =
                        self.invoke_callable(Object::Class(Rc::clone(class)), vec![], position)?;
                    // An anonymous subclass records the nearest named
                    // ancestor, so `rescue StopIteration` still matches a
                    // `Class.new StopIteration`.
                    if class.ruby_name().is_empty()
                        && let View::Exception(details) = built.view()
                    {
                        let mut named = class.clone();
                        while named.ruby_name().is_empty() {
                            match named.superclass() {
                                Some(parent) => named = parent,
                                None => break,
                            }
                        }
                        details.borrow_mut().exception_type = named.name().to_string();
                    }
                    built
                }
                // Any other value is asked for an exception of its own, as
                // `Kernel#raise` asks it.
                _ => self.build_raise_exception(std::slice::from_ref(&value), position)?,
            }
        } else {
            // Bare `raise` re-raises `$!`. With nothing to re-raise Ruby
            // raises `RuntimeError: unhandled exception`, which is what
            // Kernel#raise called with no arguments does too.
            match self.environment().get("$!").view() {
                Some(View::Exception(_)) => self.environment().get("$!").unwrap(),
                _ => Object::exception("RuntimeError", ""),
            }
        };
        // Capture stack trace and add source location to exception
        let exception_obj = self.add_stack_trace_to_exception(exception_obj, position);
        if written_one {
            self.note_raise_spot(&exception_obj, position);
        }
        // The cause is settled where the exception is raised, so raising it
        // again leaves it with the one it was raised with the first time.
        if let View::Exception(cell) = exception_obj.view() {
            cell.borrow_mut().cause_settled = true;
        }
        // A trace sees the exception on its way up, before anything has had
        // the chance to handle it.
        self.fire_event(
            "raise",
            position,
            vec![("raised_exception", exception_obj.clone())],
        )?;
        Ok(exception_obj)
    }

    /// Build the exception `raise`/`fail` was handed. A String becomes a
    /// RuntimeError, a class is instantiated, and any other receiver is asked
    /// for one through `#exception`. With no arguments the current `$!` is
    /// re-raised, or a bare RuntimeError when there is none.
    pub(crate) fn build_raise_exception(
        &mut self,
        arguments: &[Object],
        position: Position,
    ) -> Result<Object, MetorexError> {
        // `cause:` names the exception this one is being raised on top of,
        // and it is not one of the positional arguments.
        let mut named_cause = None;
        let mut cause_settled = false;
        let mut arguments = arguments;
        let without_keywords: Vec<Object>;
        if let Some(View::Dict(pairs)) = arguments.last().view()
            && pairs.borrow().contains_key("__MX_KWARGS__")
        {
            cause_settled = pairs.borrow().contains_key(":cause");
            named_cause = pairs.borrow().get(":cause").cloned();
            // Ruby leaves every other keyword alone: they belong to the
            // exception's own constructor, which is handed the hash.
            let named_anything_else = pairs
                .borrow()
                .keys()
                .any(|key| key != ":cause" && key != "__MX_KWARGS__");
            let mut rest = arguments[..arguments.len() - 1].to_vec();
            if named_anything_else {
                let held = pairs.borrow().clone();
                let carried: crate::object::HashEntries = held
                    .into_iter()
                    .filter(|(key, _)| key != ":cause" && key != "__MX_KWARGS__")
                    .collect();
                rest.push(Object::Dict(Rc::new(std::cell::RefCell::new(carried))));
            }
            without_keywords = rest;
            arguments = &without_keywords;
        }
        // `cause:` on its own names nothing to raise.
        if cause_settled && arguments.is_empty() {
            let msg = "only cause is given with no arguments".to_string();
            return Err(MetorexError::UncaughtException {
                exception: Object::exception("ArgumentError", msg.clone()),
                location: position_to_location(position),
                message: msg,
            });
        }
        // A message reads as one only when it stands alone. Anything after it
        // means the first argument was meant to name the exception.
        if arguments.len() > 1 && matches!(arguments.first().view(), Some(View::String(_))) {
            let msg = "exception class/object expected".to_string();
            return Err(MetorexError::UncaughtException {
                exception: Object::exception("TypeError", msg.clone()),
                location: position_to_location(position),
                message: msg,
            });
        }
        // The cause names an exception, or nothing at all.
        if !matches!(
            named_cause.view(),
            None | Some(View::Nil) | Some(View::Exception(_))
        ) {
            let msg = "exception object expected".to_string();
            return Err(MetorexError::UncaughtException {
                exception: Object::exception("TypeError", msg.clone()),
                location: position_to_location(position),
                message: msg,
            });
        }
        let message = arguments.get(1).cloned();
        // Whether the exception being raised is one that was raised before,
        // which keeps the cause it was raised with then.
        let mut re_raised = false;
        let exception = match arguments.first().view() {
            None => match self.environment().get("$!").view() {
                // An exception raised again keeps the cause it was raised
                // with the first time, and takes on no other.
                Some(View::Exception(cell)) => {
                    re_raised = true;
                    cell.borrow_mut().cause_settled = true;
                    Object::Exception(cell.clone())
                }
                _ => Object::exception("RuntimeError", ""),
            },
            // An exception is asked for the one to raise through its own
            // `exception`, handed the message when there is one, which is
            // where a copy carrying that message comes from.
            Some(View::Exception(cell)) => {
                let existing = Object::Exception(Rc::clone(cell));
                let handed: Vec<Object> = message.into_iter().collect();
                let answered = self.send_to_object(existing, "exception", handed, position)?;
                let View::Exception(answered_cell) = answered.view() else {
                    let msg = "exception object expected".to_string();
                    return Err(MetorexError::UncaughtException {
                        exception: Object::exception("TypeError", msg.clone()),
                        location: position_to_location(position),
                        message: msg,
                    });
                };
                // An exception raised before keeps the cause it was raised
                // with, where one never raised takes the cause named here.
                re_raised = answered_cell.borrow().cause_settled;
                answered
            }
            Some(given @ View::String(_)) => runtime_error_from(&given.to_object()),
            // An instance of a String subclass is a message too.
            Some(View::Instance(_))
                if let Some(text) =
                    crate::vm::native_methods::subclasses::string_subclass_value(&arguments[0]) =>
            {
                let made = runtime_error_from(&text);
                if let View::Exception(details) = made.view() {
                    details
                        .borrow_mut()
                        .instance_vars
                        .insert(crate::vm::MESSAGE_STRING_KEY.into(), arguments[0].clone());
                }
                made
            }
            // An exception class is instantiated with the message.
            Some(value @ View::Class(_)) => {
                let call_arguments = message.into_iter().collect();
                self.invoke_callable(value.to_object(), call_arguments, position)?
            }
            Some(value) => {
                // Any other receiver is asked for an exception of its own,
                // which one answering through `method_missing` gives too.
                let call_arguments = message.into_iter().collect();
                let receiver = value.to_object();
                match self.lookup_method(&receiver, "exception") {
                    Some((class, method)) => {
                        self.invoke_method(class, method, receiver, call_arguments, position)?
                    }
                    None if self.responds_via_missing(
                        &receiver,
                        "exception",
                        true,
                        position,
                    )? =>
                    {
                        self.send_to_object(receiver, "exception", call_arguments, position)?
                    }
                    None => {
                        let msg = "exception class/object expected".to_string();
                        return Err(MetorexError::UncaughtException {
                            exception: Object::exception("TypeError", msg.clone()),
                            location: position_to_location(position),
                            message: msg,
                        });
                    }
                }
            }
        };
        if !matches!(exception.view(), View::Exception(_)) {
            let msg = "exception object expected".to_string();
            return Err(MetorexError::UncaughtException {
                exception: Object::exception("TypeError", msg.clone()),
                location: position_to_location(position),
                message: msg,
            });
        }
        let written_trace = arguments.get(2).cloned();
        let traced_before =
            matches!(exception.view(), View::Exception(held) if held.borrow().backtrace.is_some());
        let exception = self.add_stack_trace_to_exception(exception, position);
        // A program's own `set_backtrace` is handed the backtrace named in
        // the call, or the one the call stack gave an exception that held
        // none.
        let mut written_trace = written_trace;
        if written_trace.is_none()
            && !traced_before
            && let View::Exception(held) = exception.view()
            && self
                .lookup_method(&exception, "set_backtrace")
                .is_some_and(|(_, method)| {
                    crate::vm::method_execution::written_by_the_program(&method)
                })
        {
            let lines = held.borrow().backtrace.clone().unwrap_or_default();
            written_trace = Some(Object::array(
                lines.into_iter().map(Object::string).collect(),
            ));
        }
        if let Some(trace @ View::Array(_)) = written_trace.view()
            && matches!(exception.view(), View::Exception(_))
            && let Some((_, method)) = self.lookup_method(&exception, "set_backtrace")
            && crate::vm::method_execution::written_by_the_program(&method)
        {
            self.send_to_object(
                exception.clone(),
                "set_backtrace",
                vec![trace.to_object()],
                position,
            )?;
            written_trace = None;
        }
        // A third argument names the backtrace the exception carries, in
        // place of the one the call stack would give it.
        if let Some(View::Array(entries)) = written_trace.view()
            && let View::Exception(cell) = exception.view()
        {
            // A list of Locations names where the exception came from the way
            // `caller_locations` does, and the exception hands those back
            // rather than lines of text.
            let all_locations = !entries.borrow().is_empty()
                && entries
                    .borrow()
                    .iter()
                    .all(|held| matches!(held.view(), View::Instance(_)));
            if all_locations {
                let listed: Vec<String> = entries
                    .borrow()
                    .iter()
                    .map(|held| self.backtrace_location_text(held))
                    .collect();
                let mut held = cell.borrow_mut();
                held.backtrace = Some(listed);
                held.backtrace_locations_array = Some(Object::Array(Rc::clone(entries)));
            } else {
                let listed: Vec<String> = entries
                    .borrow()
                    .iter()
                    .map(|held| match held.view() {
                        View::String(text) => text.as_str().to_string(),
                        other => other.to_string(),
                    })
                    .collect();
                cell.borrow_mut().backtrace = Some(listed);
            }
        }
        if let View::Exception(cell) = exception.view() {
            if cause_settled {
                cell.borrow_mut().cause_settled = true;
            }
            match named_cause.view() {
                // An exception is not its own cause, so naming itself names
                // nothing.
                Some(View::Exception(held)) if Rc::ptr_eq(held, cell) => {
                    cell.borrow_mut().cause = None;
                }
                Some(View::Exception(held)) => {
                    if causes_run_in_a_circle(held, cell) {
                        let msg = "circular causes".to_string();
                        return Err(MetorexError::UncaughtException {
                            exception: Object::exception("ArgumentError", msg.clone()),
                            location: position_to_location(position),
                            message: msg,
                        });
                    }
                    cell.borrow_mut().cause = Some(Box::new(Object::Exception(held.clone())));
                }
                // `cause: nil` asks for no cause to be set. An exception
                // raised before keeps the one it already had.
                Some(_) if !re_raised => {
                    cell.borrow_mut().cause = None;
                }
                Some(_) | None => {}
            }
            // An exception raised for the first time takes the one being
            // handled where it is raised as its cause, never itself.
            let unsettled = !cell.borrow().cause_settled && cell.borrow().cause.is_none();
            if unsettled
                && let Some(active @ View::Exception(_)) = self.globals().get("!").view()
                && let View::Exception(active_cell) = active
                && !Rc::ptr_eq(active_cell, cell)
            {
                cell.borrow_mut().cause = Some(Box::new(active.to_object()));
            }
        }
        if let View::Exception(cell) = exception.view() {
            cell.borrow_mut().cause_settled = true;
        }
        Ok(exception)
    }

    /// How a Location writes itself, which is the line a backtrace shows for
    /// it.
    fn backtrace_location_text(&mut self, held: &Object) -> String {
        match self
            .send_to_object(held.clone(), "to_s", Vec::new(), Position::new(0, 0, 0))
            .as_ref()
            .map(Object::view)
        {
            Ok(View::String(text)) => text.as_str().to_string(),
            _ => held.to_string(),
        }
    }

    /// Add stack trace and source location to an exception object
    pub(crate) fn add_stack_trace_to_exception(
        &mut self,
        exception: Object,
        position: Position,
    ) -> Object {
        // The native methods running are listed between the frames of the
        // Ruby code around them, each named as MRI names it.
        let flagged = match exception.view() {
            View::Exception(held) if held.borrow().backtrace.is_none() => {
                self.frames_with_native_flags()
            }
            _ => Vec::new(),
        };
        // Ruby records no backtrace for an exception whose own `backtrace`
        // answers something when it is first raised.
        let answers_its_own_backtrace = matches!(
            exception.view(),
            View::Exception(held) if held.borrow().backtrace.is_none()
        ) && self
            .lookup_method(&exception, "backtrace")
            .is_some_and(|(_, method)| {
                crate::vm::method_execution::written_by_the_program(&method)
            })
            && self
                .send_to_object(exception.clone(), "backtrace", Vec::new(), position)
                .is_ok_and(|answer| !matches!(answer.view(), View::Nil));
        let native_flags: Vec<bool> = flagged.iter().rev().map(|(_, native)| *native).collect();
        let merged: Vec<crate::vm::CallFrame> =
            flagged.into_iter().map(|(frame, _)| frame).collect();
        if let View::Exception(exc_ref) = exception.view() {
            let mut exc = exc_ref.borrow_mut();

            // Ruby sets `#cause` from the exception a rescue clause is
            // handling, once, and never to the exception itself.
            if exc.cause.is_none()
                && !exc.cause_settled
                && let Some(active) = self.globals().get("!")
                && let View::Exception(active_ref) = active.view()
                && !Rc::ptr_eq(exc_ref, active_ref)
            {
                exc.cause = Some(Box::new(active));
            }

            // Add source location if not already set
            if exc.location.is_none() {
                exc.location = Some(crate::object::SourceLocation::new(
                    "script".to_string(),
                    position.line as usize,
                    position.column as usize,
                ));
            }

            // An exception that already carries a backtrace, from being
            // raised before or from `set_backtrace`, keeps it.
            if exc.backtrace.is_some() || answers_its_own_backtrace {
                drop(exc);
                return Object::Exception(exc_ref.clone());
            }
            // Generate stack trace from call stack
            // Ruby's entries read `file:line:in 'label'`, so a backtrace is
            // usable for locating the code that raised.
            let entry = |path: &str, line: i64, label: &str| -> String {
                match (line, label.is_empty()) {
                    (_, true) => format!("{}:{}", path, line),
                    // Code counted from line 0, as `eval` and ERB allow,
                    // names no line for that one.
                    (0, false) => format!("{}:in '{}'", path, label),
                    _ => format!("{}:{}:in '{}'", path, line, label),
                }
            };
            // The place the exception says it came from names the file the
            // raising code was written in, which is not the file that caught
            // it. Only a location with no file of its own falls back to where
            // the program stands now.
            // A raise in the core library written in Ruby stands where its
            // caller does, which the `<internal:` sites below are moved to.
            let raise_file = if position.prelude {
                Some("<internal:prelude>".to_string())
            } else {
                None
            };
            let raise_file = raise_file
                .or_else(|| exc.location.as_ref().map(|held| held.file.clone()))
                .filter(|named| named != "script")
                .or_else(|| self.file_for_frames())
                .unwrap_or_default();
            let (sites, columns) = backtrace_sites(merged, &native_flags, raise_file, position);
            // The raise site reads as the line the source says it is on,
            // which for code counted from a line of its own is shifted from
            // the one the lexer counted.
            let shift = self.source_line_shift;
            exc.backtrace = Some(
                sites
                    .iter()
                    .enumerate()
                    .map(|(at, (path, line, label))| {
                        let counted = if at == 0 {
                            *line as i64 + shift
                        } else {
                            *line as i64
                        };
                        entry(path, counted, label)
                    })
                    .collect(),
            );
            exc.backtrace_sites = Some(sites);
            exc.site_columns = columns;

            drop(exc); // Release the borrow before returning
            Object::Exception(exc_ref.clone())
        } else {
            exception
        }
    }

    /// The call stack with the native frames set in, each frame paired with
    /// whether it is one of them.
    pub(crate) fn frames_with_native_flags(&mut self) -> Vec<(crate::vm::CallFrame, bool)> {
        let call_stack = self.call_stack.clone();
        let natives = self.native_frames.clone();
        self.frames_with_native_flags_of(&call_stack, &natives)
    }

    /// `call_stack` with the native frames of `natives` set in, each frame
    /// paired with whether it is one of them.
    pub(crate) fn frames_with_native_flags_of(
        &mut self,
        call_stack: &[crate::vm::CallFrame],
        natives: &[crate::vm::NativeFrame],
    ) -> Vec<(crate::vm::CallFrame, bool)> {
        // A deep stack repeats a few methods many times over, so each label
        // is worked out once for the class and method it names.
        let mut labels: std::collections::HashMap<(u8, usize, Rc<str>), Option<String>> =
            std::collections::HashMap::new();
        let mut natives: Vec<(usize, crate::vm::CallFrame)> = natives
            .iter()
            .filter_map(|native| {
                let key = match native.receiver.view() {
                    None => (0, 0, Rc::clone(&native.name)),
                    Some(View::Class(class)) => {
                        (1, Rc::as_ptr(class) as usize, Rc::clone(&native.name))
                    }
                    Some(View::Module(module)) => {
                        (2, Rc::as_ptr(module) as usize, Rc::clone(&native.name))
                    }
                    Some(receiver) => {
                        let class = self.builtins().class_of(&receiver.to_object());
                        (3, Rc::as_ptr(&class) as usize, Rc::clone(&native.name))
                    }
                };
                let label = match labels.get(&key) {
                    Some(known) => known.clone(),
                    None => {
                        let label = self.native_frame_label(native);
                        labels.insert(key, label.clone());
                        label
                    }
                }?;
                let frame = crate::vm::CallFrame::boundary(label)
                    .with_location(Some(format!("{}:{}", native.line, native.column)))
                    .with_source_file(native.file.clone());
                Some((native.depth, frame))
            })
            .collect();
        // Stable, so natives at one depth keep the order they were entered in.
        natives.sort_by_key(|(depth, _)| *depth);
        let mut merged = Vec::with_capacity(call_stack.len() + natives.len());
        let mut pending = natives.into_iter().peekable();
        for (index, frame) in call_stack.iter().enumerate() {
            while let Some((_, native)) = pending.next_if(|(depth, _)| *depth <= index) {
                merged.push((native, true));
            }
            merged.push((frame.clone(), false));
        }
        merged.extend(pending.map(|(_, native)| (native, true)));
        merged
    }

    /// The name a backtrace gives a native frame: the module that defines
    /// the method and the method's name, `Integer.sqrt` for one called on a
    /// class, and nothing for a function that is no Kernel method.
    pub(crate) fn native_frame_label(&mut self, native: &crate::vm::NativeFrame) -> Option<String> {
        use crate::vm::native_methods::object_methods::nearest_core_owner;
        match native.receiver.view() {
            None => nearest_core_owner(&["Kernel".to_string()], &native.name)
                .map(|owner| format!("{owner}#{}", native.name)),
            // A method a class answers as an object, such as `class_eval`,
            // is named by the module defining it, and one of its own, such
            // as `Integer.sqrt`, by the class.
            Some(receiver @ (View::Class(class) | View::Module(class))) => {
                let owners: Vec<String> = match receiver {
                    View::Class(_) => ["Class", "Module", "Object", "Kernel", "BasicObject"],
                    _ => ["Module", "Object", "Kernel", "BasicObject", ""],
                }
                .iter()
                .filter(|owner| !owner.is_empty())
                .map(|owner| owner.to_string())
                .collect();
                // MRI runs `Class#new` without a frame of its own.
                if matches!(receiver, View::Class(_)) && &*native.name == "new" {
                    return None;
                }
                match nearest_core_owner(&owners, &native.name) {
                    Some(owner) => Some(format!("{owner}#{}", native.name)),
                    None => Some(format!("{}.{}", class.ruby_name(), native.name)),
                }
            }
            Some(receiver) => {
                let class = Object::Class(self.builtins().class_of(&receiver.to_object()));
                let owners = self.ancestor_names(class, Position::default()).ok()?;
                let owner = nearest_core_owner(&owners, &native.name)
                    .map(str::to_string)
                    .or_else(|| owners.first().cloned())?;
                // MRI writes `yield_self` in Ruby as an alias of `then`, and
                // a frame of an alias written that way reads as the original.
                let name = match &*native.name {
                    "yield_self" => "then",
                    other => other,
                };
                Some(format!("{owner}#{name}"))
            }
        }
    }

    /// What a rescue clause does as it takes `exception`: a `rescue` event
    /// for a trace, and the name it is given bound the way `=` binds it, so
    /// a variable of an enclosing scope is the one set. The statement form
    /// of `begin` binds a `$global` named there as the global.
    pub(crate) fn enter_rescue(
        &mut self,
        rescue_clause: &crate::ast::RescueClause,
        exception: Object,
        expression_form: bool,
    ) -> Result<(), MetorexError> {
        self.fire_event(
            "rescue",
            rescue_clause.position,
            vec![("raised_exception", exception.clone())],
        )?;
        if let Some(var_name) = &rescue_clause.variable_name {
            match var_name.strip_prefix('$').filter(|_| !expression_form) {
                Some(global) => {
                    self.globals_mut().set(global, exception);
                }
                None => {
                    if !self.environment_mut().set(var_name, exception.clone()) {
                        self.environment_mut().define(var_name.clone(), exception);
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether a rescue clause handles this exception, with the values of
    /// the classes it names with a splat evaluated.
    pub(crate) fn rescue_clause_takes(
        &mut self,
        rescue_clause: &crate::ast::RescueClause,
        spreads: Vec<Object>,
        exception: &Object,
        position: Position,
    ) -> Result<bool, MetorexError> {
        // The word that a thread or fiber is stopping is no exception the
        // program can rescue, whatever its handlers answer for `===`.
        if let View::Exception(details) = exception.view()
            && details.borrow().exception_type == crate::vm::fibers::FIBER_KILLED
        {
            return Ok(false);
        }
        for spread in spreads {
            // Ruby asks a splatted value for its Array form, which is what
            // lets anything answering `to_a` name the classes.
            let listed = match self.splat_through_to_a(spread, position)? {
                Ok(items) => items,
                Err(held) => vec![held],
            };
            for held in listed {
                if self.rescue_handler_matches(&held, exception, position)? {
                    return Ok(true);
                }
            }
        }
        for name in &rescue_clause.exception_types {
            // A name the program bound reaches whatever it holds, which may
            // be a class of its own with a `===` written for it.
            let held = self
                .environment()
                .get(name)
                .or_else(|| self.resolve_constant_in_scope(name))
                .or_else(|| self.resolve_qualified_constant(name));
            if let Some(held) = &held {
                if !matches!(held.view(), View::Class(_) | View::Module(_)) {
                    return Err(crate::vm::errors::simple_exception(
                        "TypeError",
                        "class or module required for rescue clause",
                        position,
                    ));
                }
                if self.rescue_handler_has_own_case_equality(held) {
                    let held = held.clone();
                    if self.rescue_handler_matches(&held, exception, position)? {
                        return Ok(true);
                    }
                    continue;
                }
            }
            // A path none of those reach may still name a class through a
            // module's `const_missing`, which reading it as a constant asks.
            if held.is_none()
                && name.contains("::")
                && let Some(object) = self.globals().get("Object")
                && let Ok(found) = self.send_to_object(
                    object,
                    "const_get",
                    vec![Object::string(name.clone())],
                    position,
                )
                && matches!(found.view(), View::Class(_) | View::Module(_))
            {
                if self.rescue_handler_matches(&found, exception, position)? {
                    return Ok(true);
                }
                continue;
            }
            if self.exception_matches(exception, std::slice::from_ref(name))? {
                return Ok(true);
            }
        }
        if rescue_clause.exception_types.is_empty() && rescue_clause.splatted_types.is_empty() {
            return self.exception_matches(exception, &[]);
        }
        Ok(false)
    }

    /// Whether one rescue handler takes this exception. Only a class or a
    /// module may stand there, and one carrying a `===` of its own decides
    /// for itself.
    fn rescue_handler_matches(
        &mut self,
        handler: &Object,
        exception: &Object,
        position: Position,
    ) -> Result<bool, MetorexError> {
        let (named, class) = match handler.view() {
            View::Class(class) | View::Module(class) => {
                (class.name().to_string(), Rc::clone(class))
            }
            _ => {
                return Err(crate::vm::errors::simple_exception(
                    "TypeError",
                    "class or module required for rescue clause",
                    position,
                ));
            }
        };
        if self.rescue_handler_has_own_case_equality(handler) {
            let answered =
                self.send_to_object(handler.clone(), "===", vec![exception.clone()], position)?;
            return Ok(answered.is_truthy());
        }
        // The handler is the class itself, so the exception is placed by
        // its own class chain rather than by a name read again here, which
        // a class of the same name in the enclosing module would answer.
        if let View::Exception(details) = exception.view() {
            let (carried, type_name) = {
                let details = details.borrow();
                (details.class.clone(), details.exception_type.clone())
            };
            if let Some(raised) = self.raised_class(carried, &type_name) {
                return Ok(raised.has_ancestor(&class));
            }
        }
        self.exception_matches(exception, &[named])
    }

    /// Whether the program wrote a `===` for this class rather than leaving
    /// it the one every class answers with.
    fn rescue_handler_has_own_case_equality(&self, handler: &Object) -> bool {
        let (View::Class(class) | View::Module(class)) = handler.view() else {
            return false;
        };
        if class
            .singleton_class_slot()
            .as_ref()
            .is_some_and(|singleton| singleton.find_own_method("===").is_some())
        {
            return true;
        }
        class.find_own_method("__class__===").is_some()
    }

    /// Check if an exception matches the given exception type list.
    pub(crate) fn exception_matches(
        &self,
        exception: &Object,
        exception_types: &[String],
    ) -> Result<bool, MetorexError> {
        // A bare `rescue` catches StandardError, not everything: an Exception
        // that is not one of its descendants goes past it.
        if exception_types.is_empty() {
            return self.exception_matches(exception, &["StandardError".to_string()]);
        }

        // Get the exception's type name, and the class it carries when it has
        // one. An anonymous or namespaced class has no name to look up later,
        // so the carried class is the only way to place it.
        let (exception_type_name, exception_class) = match exception.view() {
            View::Exception(ex) => {
                let details = ex.borrow();
                (details.exception_type.clone(), details.class.clone())
            }
            _ => return Ok(false),
        };

        // Check if the exception's type matches any of the specified types
        for type_name in exception_types {
            // `rescue Object` / `rescue BasicObject` catch everything (Ruby semantics).
            if type_name == "Object" || type_name == "BasicObject" {
                return Ok(true);
            }
            // Otherwise place the exception by its class chain.
            // A name in a rescue clause is read where it was written, so one
            // naming a class of the enclosing module is found by its simple
            // name the way any other constant reference is.
            // A module catches an exception whose class includes it.
            let viewed = self.resolve_constant_in_scope(type_name);
            let target_class = match viewed.view() {
                Some(View::Class(class) | View::Module(class)) => Some(class.clone()),
                _ => match self.environment().get(type_name).view() {
                    Some(View::Class(class) | View::Module(class)) => Some(class.clone()),
                    _ => match self.resolve_qualified_constant(type_name).view() {
                        Some(View::Class(class) | View::Module(class)) => Some(class.clone()),
                        _ => None,
                    },
                },
            };
            // A name that reaches no class can only be compared as written.
            let Some(target_class) = target_class else {
                if type_name == &exception_type_name {
                    return Ok(true);
                }
                continue;
            };
            let raised_class = self.raised_class(exception_class.clone(), &exception_type_name);
            match &raised_class {
                Some(raised) if raised.has_ancestor(&target_class) => return Ok(true),
                None if type_name == &exception_type_name => return Ok(true),
                _ => {}
            }
            // An exception extended with a module carries it on its
            // singleton class.
            if self
                .existing_singleton_class(exception)
                .is_some_and(|singleton| singleton.has_ancestor(&target_class))
            {
                return Ok(true);
            }
        }

        Ok(false)
    }

    /// The class an exception was raised as: the one it carries, or else
    /// the class its type name reaches. A type name with no class carried
    /// beside it is a core class's, so it is read from the top level before
    /// the scope, where a module may hold a class of the same name.
    fn raised_class(
        &self,
        carried: Option<Rc<crate::class::Class>>,
        type_name: &str,
    ) -> Option<Rc<crate::class::Class>> {
        carried
            .or_else(|| match self.globals().get(type_name).view() {
                Some(View::Class(class)) => Some(class.clone()),
                _ => None,
            })
            .or_else(|| match self.resolve_constant_in_scope(type_name).view() {
                Some(View::Class(class)) => Some(class.clone()),
                _ => None,
            })
            .or_else(|| match self.environment().get(type_name).view() {
                Some(View::Class(class)) => Some(class.clone()),
                _ => None,
            })
            // A name written with its namespace, as `Errno::ENOENT` is,
            // is not a name the environment holds on its own.
            .or_else(|| match self.resolve_qualified_constant(type_name).view() {
                Some(View::Class(class)) => Some(class.clone()),
                _ => None,
            })
    }
}

/// Whether naming `cause` as the cause of `raised` would make the chain of
/// causes run back to `raised` itself.
fn causes_run_in_a_circle(
    cause: &Rc<std::cell::RefCell<crate::object::Exception>>,
    raised: &Rc<std::cell::RefCell<crate::object::Exception>>,
) -> bool {
    let mut walked = Some(Rc::clone(cause));
    while let Some(held) = walked {
        if Rc::ptr_eq(&held, raised) {
            return true;
        }
        walked = match held.borrow().cause.as_deref().view() {
            Some(View::Exception(next)) => Some(Rc::clone(next)),
            _ => None,
        };
    }
    false
}

/// The RuntimeError `raise` makes of a String, keeping the String as it
/// was, encoding and all, for `message` to answer.
fn runtime_error_from(given: &Object) -> Object {
    let made = Object::exception("RuntimeError", given.to_string());
    if let View::Exception(details) = made.view() {
        details
            .borrow_mut()
            .instance_vars
            .insert(crate::vm::MESSAGE_STRING_KEY.into(), given.clone());
    }
    made
}

/// A backtrace's entries as file, line and label, with the column of each
/// entry's call alongside.
pub(crate) type BacktraceSites = (Vec<(String, usize, String)>, Vec<Option<usize>>);

/// The entries of a backtrace taken at `position`, each with the column of
/// the call it stands at: the raise site first, in `raise_file`, then the
/// place each of `merged`'s frames was called from, innermost first.
/// `native_flags` says which of the frames, innermost first, are native.
pub(crate) fn backtrace_sites(
    merged: Vec<crate::vm::CallFrame>,
    native_flags: &[bool],
    raise_file: String,
    position: Position,
) -> BacktraceSites {
    let frames: Vec<_> = merged.iter().rev().collect();
    let raising_method = crate::vm::native_functions::frame_label_at(&frames, 0);
    // The raise site comes first, then each frame's own call site. A
    // frame records where it was called from, so its location pairs
    // with the name of the frame below it: the method that made the
    // call. The outermost one is the file body itself.
    let mut sites = vec![(raise_file.clone(), position.line as usize, raising_method)];
    let mut columns = vec![Some(position.column.saturating_sub(1) as usize)];
    for (index, frame) in frames.iter().enumerate() {
        // A frame with no call site was entered from nowhere, such
        // as a fiber's own block, so it names no place of its own.
        if frame.location().is_none() {
            continue;
        }
        let line = frame
            .location()
            .and_then(|location| {
                location
                    .rsplit(':')
                    .nth(1)
                    .and_then(|line| line.parse::<usize>().ok())
            })
            .unwrap_or(0);
        // The outermost frame called from line 0 was started by the
        // interpreter, as an `at_exit` handler is once the program ends,
        // so it too names no place of its own.
        if line == 0 && index + 1 == frames.len() {
            continue;
        }
        let path = frame
            .source_file()
            .map(|file| file.to_string())
            .unwrap_or_else(|| raise_file.clone());
        let label = crate::vm::native_functions::frame_label_at(&frames, index + 1);
        sites.push((path, line, label));
        columns.push(frame.location().and_then(|location| {
            location
                .rsplit(':')
                .next()
                .and_then(|column| column.parse::<usize>().ok())
                .map(|column| column.saturating_sub(1))
        }));
    }

    // Code the core library is written in Ruby shows only as the
    // method the program called: a frame it entered is left out
    // when the frame is native or runs more of that code, while a
    // block of the program's, such as `tap` runs, stays. A site's
    // file is that of the code running there, and the site after
    // it is the frame's caller.
    let internal = |site: &(String, usize, String)| site.0.starts_with("<internal:");
    let native_at = |at: usize| native_flags.get(at).copied().unwrap_or(false);
    let entered_from_core = |at: usize| sites.get(at + 1).is_some_and(internal);
    let mut kept: Vec<bool> = (0..sites.len())
        .map(|at| native_at(at) || !(entered_from_core(at) && internal(&sites[at])))
        .collect();
    // A native method entered from that code stays when it runs a
    // block of the program's, as `each` does for `each_slice`: the
    // nearest frame above it that stays runs the program's code.
    for at in 0..sites.len() {
        if native_at(at) && entered_from_core(at) {
            let above = (0..at).rev().find(|above| kept[*above]);
            kept[at] = above.is_some_and(|above| !internal(&sites[above]));
        }
    }
    let mut kept_columns = kept.clone().into_iter();
    columns.retain(|_| kept_columns.next().unwrap_or(true));
    let mut kept = kept.into_iter();
    sites.retain(|_| kept.next().unwrap_or(true));
    // A thread the core library started, as a Ractor runs in, has
    // no caller below its block in MRI.
    while sites.len() > 1 && sites.last().is_some_and(internal) {
        sites.pop();
        columns.pop();
    }
    // A frame running code MRI compiles in, such as `Kernel#tap`,
    // reads at the place its caller stands, the way MRI shows it.
    for at in (0..sites.len().saturating_sub(1)).rev() {
        if sites[at].0.starts_with("<internal:") {
            let (caller_path, caller_line) = (sites[at + 1].0.clone(), sites[at + 1].1);
            sites[at].0 = caller_path;
            sites[at].1 = caller_line;
            columns[at] = columns[at + 1];
        }
    }
    (sites, columns)
}

/// The exception a `rescue` catches for an error, and where it was raised,
/// or None for an error no `rescue` catches, such as a `break` or a
/// `throw` on its way out. In Ruby every error the interpreter raises, an
/// undefined method or a wrong type among them, can be rescued.
pub(crate) fn rescuable_exception(error: &MetorexError) -> Option<(Object, Position)> {
    let at = |location: &crate::error::SourceLocation| Position {
        line: location.line as u32,
        column: location.column as u32,
        offset: 0,
        prelude: false,
    };
    match error {
        MetorexError::UncaughtException {
            exception,
            location,
            ..
        } => Some((exception.clone(), at(location))),
        MetorexError::RuntimeError {
            message, location, ..
        } => Some((
            Object::exception("RuntimeError", message.clone()),
            at(location),
        )),
        MetorexError::TypeError {
            message, location, ..
        } => Some((
            Object::exception("TypeError", message.clone()),
            at(location),
        )),
        _ => None,
    }
}
