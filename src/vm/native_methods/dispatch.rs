// Which native method a name stands for, and the receiver it runs
// against.

use super::*;
use crate::object::{OptionView, View};

/// Whether `receiver` is a value whose native methods only its owner's own
/// table answers: not an instance, a class, a module, a callable, a
/// binding, or a pattern, each of which other groups answer first.
fn answers_from_its_owner_alone(receiver: &Object) -> bool {
    matches!(
        receiver.view(),
        View::Nil
            | View::Bool(_)
            | View::Int(_)
            | View::BigInt(_)
            | View::Float(_)
            | View::String(_)
            | View::Symbol(_)
            | View::Array(_)
            | View::Dict(_)
            | View::Set(_)
            | View::Range { .. }
    )
}

/// Whether Symbol defines `method_name` or takes it from Comparable.
fn symbol_defines(method_name: &str) -> bool {
    static NAMES: std::sync::OnceLock<std::collections::HashSet<&'static str>> =
        std::sync::OnceLock::new();
    NAMES
        .get_or_init(|| {
            crate::vm::native_methods::core_method_names::CORE_METHODS
                .iter()
                .filter(|row| matches!(row.owner, "Symbol" | "Comparable"))
                .flat_map(|row| row.public.iter().copied())
                .collect()
        })
        .contains(method_name)
}

/// Whether Symbol answers `method_name` through its characters alone: a
/// name written in letters that Symbol defines and that neither Kernel nor
/// BasicObject does, nor Object's `to_proc`.
fn symbol_answers_through_its_characters(method_name: &str) -> bool {
    static NAMES: std::sync::OnceLock<std::collections::HashSet<&'static str>> =
        std::sync::OnceLock::new();
    NAMES
        .get_or_init(|| {
            let rows = crate::vm::native_methods::core_method_names::CORE_METHODS;
            let answered_for_any = |name: &str| {
                rows.iter()
                    .filter(|row| matches!(row.owner, "Kernel" | "BasicObject"))
                    .any(|row| row.public.contains(&name) || row.private.contains(&name))
            };
            rows.iter()
                .filter(|row| row.owner == "Symbol")
                .flat_map(|row| row.public.iter().copied())
                .filter(|name| name.starts_with(|first: char| first.is_ascii_alphabetic()))
                .filter(|name| *name != "to_proc" && !answered_for_any(name))
                .collect()
        })
        .contains(method_name)
}

impl VirtualMachine {
    /// `struct_members`, remembering a class that holds none. `Struct.new`
    /// defines the members' accessors as it records them, which moves the
    /// method state on, so such a class holds none while the state stands.
    fn struct_members_of(&mut self, class: &Rc<Class>) -> Option<Vec<String>> {
        let address = Rc::as_ptr(class) as usize;
        let state = crate::class::method_state();
        if self
            .classes_without_members
            .get(&address)
            .is_some_and(|(_, found_under)| *found_under == state)
        {
            return None;
        }
        let members = struct_methods::struct_members(class);
        if members.is_none() {
            self.classes_without_members
                .insert(address, (Rc::downgrade(class), state));
        }
        members
    }

    /// Attempt to execute a native (built-in) method implementation.
    ///
    /// Returns `Ok(Some(result))` if a native method was found and executed successfully,
    /// `Ok(None)` if no native method exists (allowing fallback to user-defined methods),
    /// or `Err` if the method call failed.
    /// `==` or `===` on the String or Array an instance of a subclass of
    /// one is backed by, or None for any other method.
    fn compare_backing(
        &mut self,
        backing: &Object,
        method_name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        let [other] = arguments else {
            return Ok(None);
        };
        if !matches!(method_name, "==" | "===") {
            return Ok(None);
        }
        let op = crate::ast::BinaryOp::Equal;
        self.evaluate_binary_operation(&op, backing.clone(), other.clone(), position)
            .map(Some)
    }

    pub(crate) fn call_native_method(
        &mut self,
        class: &Class,
        receiver: &Object,
        method_name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        let counted = crate::vm::counters::enabled().then(|| {
            (
                self.enclosing_scope_label(),
                crate::vm::counters::allocations_so_far(),
            )
        });
        let traced = self.begin_native_trace(receiver, method_name, position)?;
        let entered = self.enter_native_frame(Some(receiver), method_name, position);
        // What the method calls of the core library itself is Ruby's C code
        // calling on, which fires no events.
        let before = self.native_calls_running;
        self.native_calls_running = before + 1;
        let answered =
            self.call_native_method_body(class, receiver, method_name, arguments, position);
        self.native_calls_running = before;
        self.leave_native_call(entered, position, &answered);
        self.end_native_trace(traced, receiver, method_name, &answered, position)?;
        // A native method answers None for a name it does not have, which
        // is a lookup rather than a call.
        if let (Some((caller, allocations_before)), Ok(Some(_))) = (counted, &answered) {
            let made = crate::vm::counters::allocations_so_far() - allocations_before;
            let callee = format!("{}#{} (native)", class.name(), method_name);
            crate::vm::counters::count_call(&caller, &callee, made);
        }
        answered
    }

    /// Fire `c_call` for a call the program made of a method Ruby writes
    /// in C, answering whether it fired, so `end_native_trace` fires the
    /// `c_return`. The calls the method makes itself fire neither.
    pub(crate) fn begin_native_trace(
        &mut self,
        receiver: &Object,
        method_name: &str,
        position: Position,
    ) -> Result<bool, MetorexError> {
        let traced = std::mem::take(&mut self.program_call_pending)
            && !self.tracepoints.is_empty()
            && self.written_in_c(receiver, method_name);
        // A call the receiver's own native methods missed has had its
        // `c_call` fired already.
        let fired_already = self
            .unanswered_native_call
            .take()
            .is_some_and(|held| held == method_name);
        if traced && !fired_already {
            self.fire_native_event("c_call", method_name, receiver, None, position)?;
        }
        Ok(traced)
    }

    /// Fire the `c_return` of a call `begin_native_trace` fired `c_call` for.
    pub(crate) fn end_native_trace(
        &mut self,
        traced: bool,
        receiver: &Object,
        method_name: &str,
        answered: &Result<Option<Object>, MetorexError>,
        position: Position,
    ) -> Result<(), MetorexError> {
        if !traced {
            return Ok(());
        }
        match answered {
            Ok(Some(value)) => {
                self.fire_native_event("c_return", method_name, receiver, Some(value), position)?;
            }
            // The type's own native methods did not have the name, and what
            // answers next is the call the program made, whose `c_call` has
            // fired.
            Ok(None) => {
                self.unanswered_native_call = Some(method_name.to_string());
                self.program_call_pending = true;
            }
            Err(_) => {}
        }
        Ok(())
    }

    /// Whether Ruby's core defines `method_name` in C for `receiver`: in its
    /// class, a module that class mixes in, or a class above it.
    fn written_in_c(&self, receiver: &Object, method_name: &str) -> bool {
        let mut owners: Vec<String> = Vec::new();
        match receiver.view() {
            View::Class(_) => owners.extend(["Class".to_string(), "Module".to_string()]),
            View::Module(_) => owners.push("Module".to_string()),
            _ => {}
        }
        if let Some(named) = crate::builtin_classes::value_class_name(receiver) {
            owners.push(named.to_string());
        }
        let mut cursor = Some(self.builtins().class_of(receiver));
        while let Some(current) = cursor {
            owners.push(current.name().to_string());
            owners.extend(
                current
                    .transitive_mixins()
                    .iter()
                    .map(|mixin| mixin.name().to_string()),
            );
            cursor = current.superclass();
        }
        owners.extend(["Kernel".to_string(), "BasicObject".to_string()]);
        crate::vm::native_methods::object_methods::nearest_core_owner(&owners, method_name)
            .is_some()
    }

    fn call_native_method_body(
        &mut self,
        class: &Class,
        receiver: &Object,
        method_name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        // Of the groups of native methods, only the String slicing group
        // answers these names for a String.
        if let View::String(string_value) = receiver.view()
            && matches!(method_name, "[]" | "slice")
        {
            return self.call_string_slice(
                receiver,
                string_value,
                method_name,
                arguments,
                position,
            );
        }
        // No group ahead of the owner's own table answers for a core value,
        // but `define_singleton_method`, which works on any receiver.
        if answers_from_its_owner_alone(receiver) && method_name != "define_singleton_method" {
            return self.call_native_by_owner(class, receiver, method_name, arguments, position);
        }
        if let View::Binding(binding) = receiver.view()
            && let Some(answered) =
                self.call_binding_methods(binding, method_name, arguments, position)?
        {
            return Ok(Some(answered));
        }

        // `define_singleton_method` works on any receiver, so it is handled
        // before the per-type tables.
        if method_name == "define_singleton_method" {
            return self
                .object_define_singleton_method(receiver, arguments, position)
                .map(Some);
        }

        // Constant visibility and deprecation apply to any class or module
        // receiver, so they are handled before the per-type tables.
        if let Some(result) =
            self.call_constant_visibility_methods(receiver, method_name, arguments, position)?
        {
            return Ok(Some(result));
        }

        // An instance of a Proc subclass answers a callable's methods,
        // applied to the block it stands for.
        if !matches!(
            method_name,
            "class" | "instance_variables" | "is_a?" | "kind_of?"
        ) && let Some(backing @ View::Block(_)) = proc_subclass_value(receiver).view()
            && let Some(result) = self.call_native_method(
                class,
                &backing.to_object(),
                method_name,
                arguments,
                position,
            )?
        {
            return Ok(Some(result));
        }

        // Block/Lambda methods
        if let View::Block(block) = receiver.view() {
            match method_name {
                "call" | "[]" | "===" | "yield" => {
                    return Ok(Some(block.call(self, arguments.to_vec(), position)?));
                }
                // A callable is already the block it stands for.
                "to_proc" => return Ok(Some(receiver.clone())),
                "binding" => {
                    // A curried callable is built by the library rather than
                    // written in the program, so there is no scope behind it.
                    if self.carried_variable(receiver, "__curried").is_some() {
                        return Err(crate::vm::errors::simple_exception(
                            "ArgumentError",
                            "Can't create Binding from C level Proc",
                            position,
                        ));
                    }
                    // The block's `self` is the one where it was written,
                    // which at file scope is `main`.
                    let receiver = block
                        .captured()
                        .get("self")
                        .map(|cell| cell.borrow().clone())
                        .or_else(|| match self.globals().get("TOPLEVEL_BINDING").view() {
                            Some(View::Binding(top)) => top.receiver.clone(),
                            _ => None,
                        })
                        .unwrap_or(Object::Nil);
                    let binding = crate::object::Binding::with_receiver(
                        block
                            .captured()
                            .iter()
                            .map(|(name, cell)| (name.to_string(), Rc::clone(cell)))
                            .collect(),
                        receiver,
                    );
                    *binding.home_frame.borrow_mut() = Some(block.home_frame);
                    // Code evaluated in it finds the constants of the
                    // modules the block was written in.
                    *binding.nesting.borrow_mut() = block.captured_nesting.to_vec();
                    // It stands where the block was written.
                    if let (Some(file), Some(line)) = (&block.source_file, block.opened_at) {
                        *binding.source.borrow_mut() = Some((file.to_string(), line));
                    }
                    return Ok(Some(Object::Binding(Rc::new(binding))));
                }
                _ => {}
            }
        }

        // Module-specific methods (refine, module_eval, stdlib stubs). Falls
        // through to call_class_methods afterwards so Class/Module share the
        // same table for things like `name`, `extend`, `remove_const`, etc.
        if let View::Module(module_rc) = receiver.view() {
            if let Some(result) =
                self.call_module_methods(module_rc, receiver, method_name, arguments, position)?
            {
                return Ok(Some(result));
            }
            // What only a class answers, a module does not.
            let class_only = matches!(
                method_name,
                "new" | "allocate" | "superclass" | "subclasses"
            );
            if !class_only
                && let Some(result) =
                    self.call_class_methods(module_rc, method_name, arguments, position)?
            {
                return Ok(Some(result));
            }
        }

        // Class-specific methods (File/Dir dispatch first, then general class methods)
        if let View::Class(class_rc) = receiver.view() {
            if let Some(result) =
                self.call_struct_class_methods(class_rc, method_name, arguments, position)?
            {
                return Ok(Some(result));
            }
            if let Some(result) =
                self.call_file_dir_methods(class_rc, method_name, arguments, position)?
            {
                return Ok(Some(result));
            }
            if let Some(result) =
                self.call_complex_class_method(class_rc, method_name, arguments, position)?
            {
                return Ok(Some(result));
            }
            if let Some(result) =
                self.call_class_methods(class_rc, method_name, arguments, position)?
            {
                return Ok(Some(result));
            }
            if let Some(result) =
                self.call_inherited_class_methods(class_rc, method_name, arguments, position)?
            {
                return Ok(Some(result));
            }
        }

        // An instance of a Module subclass is a module: give it the Module
        // method table, backed by its singleton class so constants and
        // methods defined on it are stored and read back per object.
        if let View::Instance(instance) = receiver.view()
            && instance.borrow().class.find_method(method_name).is_none()
            && self.is_module_subclass_instance(receiver)
        {
            let backing = self.singleton_class_of(receiver);
            if let Some(result) =
                self.call_class_methods(&backing, method_name, arguments, position)?
            {
                return Ok(Some(result));
            }
        }

        // Method/Block object introspection
        if let Some(result) =
            self.call_method_object_methods(receiver, method_name, arguments, position)?
        {
            return Ok(Some(result));
        }

        // An instance of a String subclass answers String's methods, backed
        // by the characters it was built with.
        if let Some(text) = string_subclass_value(receiver) {
            // `to_s` and `to_str` answer the characters themselves; String
            // implements neither natively because a String already is one.
            if matches!(method_name, "to_s" | "to_str") {
                return Ok(Some(text));
            }
            // A copy of a subclass instance is one of the same class, which
            // the general rules make rather than the characters behind it.
            if matches!(method_name, "clone" | "dup") {
                return self.call_object_method(receiver, method_name, arguments, position);
            }
            // String's `==` compares the characters, which is what `super`
            // from a subclass's own `==` reaches.
            if let Some(answered) = self.compare_backing(&text, method_name, arguments, position)? {
                return Ok(Some(answered));
            }
            // A method that changes the string reaches the characters the
            // instance is backed by, and answers the instance itself.
            if let Some(result) =
                self.call_string_mutation(&text, method_name, arguments, position)?
            {
                if let (View::String(answered), View::String(backing)) =
                    (result.view(), text.view())
                    && Rc::ptr_eq(answered, backing)
                {
                    return Ok(Some(receiver.clone()));
                }
                return Ok(Some(result));
            }
            if let Some(result) =
                self.call_string_method(&text, method_name, arguments, position)?
            {
                // A method that answers the string it was called on answers
                // the subclass instance, not the characters behind it.
                if let (View::String(answered), View::String(backing)) =
                    (result.view(), text.view())
                    && Rc::ptr_eq(answered, backing)
                {
                    return Ok(Some(receiver.clone()));
                }
                return Ok(Some(result));
            }
        }

        // An instance of an Array subclass answers Array's methods, backed
        // by the elements it holds.
        if let Some(elements) = array_subclass_value(receiver) {
            // Array's `==` compares the elements, which is what `super` from
            // a subclass's own `==` reaches.
            if let Some(answered) =
                self.compare_backing(&elements, method_name, arguments, position)?
            {
                return Ok(Some(answered));
            }
            // Array implements neither `to_a` nor `to_ary` natively, because
            // an Array already is one. From a subclass they answer a plain
            // Array and the instance itself.
            match method_name {
                "to_a" | "entries" => {
                    let View::Array(storage) = elements.view() else {
                        return Ok(None);
                    };
                    let copied = storage.borrow().to_vec();
                    return Ok(Some(Object::array(copied)));
                }
                "to_ary" => return Ok(Some(receiver.clone())),
                _ => {}
            }
            if let Some(result) =
                self.call_array_method(&elements, method_name, arguments, position)?
            {
                // A method that changes the elements in place answers the
                // instance it changed, as `map!` does.
                if let (View::Array(answered), View::Array(backing)) =
                    (result.view(), elements.view())
                    && Rc::ptr_eq(answered, backing)
                {
                    return Ok(Some(receiver.clone()));
                }
                // A copy of a subclass instance is one of the same class,
                // which is what `clone` and `dup` answer in Ruby.
                if matches!(method_name, "clone" | "dup")
                    && let View::Array(_) = result.view()
                    && let View::Instance(instance) = receiver.view()
                {
                    let class = Rc::clone(&instance.borrow().class);
                    let made = crate::object::Instance::new(class);
                    made.borrow_mut()
                        .set_var(ARRAY_SUBCLASS_VAR.to_string(), result);
                    return Ok(Some(Object::Instance(made)));
                }
                return Ok(Some(result));
            }
        }

        // An instance of a Range subclass answers Range's methods, backed by
        // the ends it was built with.
        if let Some(ends) = range_subclass_value(receiver)
            && let Some(result) = self.call_range_method(&ends, method_name, arguments, position)?
        {
            return Ok(Some(result));
        }

        // An instance of a Hash subclass answers Hash's methods, backed by
        // the entries it holds.
        if let Some(entries) = hash_subclass_value(receiver) {
            // Hash implements `to_hash` nowhere else, because a Hash already
            // is one, and from a subclass it answers the instance itself.
            if method_name == "to_hash" {
                return Ok(Some(receiver.clone()));
            }
            // `to_h` answers a plain Hash, which is what a subclass instance
            // converts into.
            if method_name == "to_h" && arguments.is_empty() && self.pending_block.is_none() {
                let View::Dict(stored) = entries.view() else {
                    return Ok(None);
                };
                let copied = stored.borrow().clone();
                return Ok(Some(Object::Dict(Rc::new(std::cell::RefCell::new(copied)))));
            }
            // A subclass that writes its own `each` is what Enumerable is
            // written over, so the walking methods go through that body
            // rather than through the native table.
            // Hash writes `to_a`, `select`, `filter`, and `reject` itself,
            // over the pairs it holds.
            if let View::Instance(instance) = receiver.view()
                && enumerable_walks_through_each(method_name)
                && !matches!(method_name, "to_a" | "select" | "filter" | "reject")
                && instance
                    .borrow()
                    .class
                    .find_own_method("each")
                    .is_some_and(|held| !held.body.is_empty())
            {
                if method_name == "entries"
                    && let Some(View::Module(enumerable) | View::Class(enumerable)) =
                        self.globals().get("Enumerable").view()
                    && let Some(method) = enumerable.find_own_method(method_name)
                {
                    return self
                        .execute_method_body(&method, receiver.clone(), arguments.to_vec())
                        .map(Some);
                }
                return Ok(None);
            }
            // A subclass that writes its own `default` decides what a missing
            // key reads as, and the backing hash knows nothing of it.
            if method_name == "[]"
                && arguments.len() == 1
                && let View::Dict(dict_rc) = entries.view()
                && let Some((owner, method)) = self.lookup_method(receiver, "default")
                && !method.is_undefined
                && self
                    .hash_find_key(dict_rc, &arguments[0], position)?
                    .is_none()
            {
                return self
                    .invoke_method(
                        owner,
                        method,
                        receiver.clone(),
                        vec![arguments[0].clone()],
                        position,
                    )
                    .map(Some);
            }
            let holder = match entries.view() {
                View::Dict(backing) => Some((Rc::clone(backing), receiver.clone())),
                _ => None,
            };
            let outer = std::mem::replace(&mut self.hash_subclass_holder, holder);
            // A frozen instance refuses the writes its backing hash would
            // take, so the backing reads as frozen while it answers.
            let frozen_for_the_call =
                self.object_is_frozen(receiver) && !self.object_is_frozen(&entries);
            if frozen_for_the_call {
                self.freeze_object(&entries);
            }
            let answered = self.call_hash_method(&entries, method_name, arguments, position);
            if frozen_for_the_call {
                self.thaw_object(&entries);
            }
            self.hash_subclass_holder = outer;
            if let Some(result) = answered? {
                // A method that answers the hash itself answers the instance.
                if let (View::Dict(answer), View::Dict(backing)) = (result.view(), entries.view())
                    && Rc::ptr_eq(answer, backing)
                {
                    return Ok(Some(receiver.clone()));
                }
                // `merge` answers a hash of the receiver's own class, where
                // the rest of the table answers a plain one.
                if method_name == "merge"
                    && let View::Dict(_) = result.view()
                    && let View::Instance(instance) = receiver.view()
                {
                    let class = std::rc::Rc::clone(&instance.borrow().class);
                    let made = crate::object::Instance::new(class);
                    made.borrow_mut()
                        .set_var(HASH_SUBCLASS_VAR.to_string(), result);
                    return Ok(Some(Object::Instance(made)));
                }
                // An Enumerator over the backing hash walks the instance, so
                // its walk reaches a method the subclass wrote over Hash's.
                if let View::Instance(made) = result.view() {
                    let walks_backing = {
                        let held = made.borrow();
                        held.class.name() == "Enumerator"
                            && matches!(
                                (held.get_var("receiver").view(), entries.view()),
                                (Some(View::Dict(walked)), View::Dict(backing))
                                    if Rc::ptr_eq(walked, backing)
                            )
                    };
                    if walks_backing {
                        made.borrow_mut()
                            .set_var("receiver".to_string(), receiver.clone());
                    }
                }
                return Ok(Some(result));
            }
        }

        // An instance of a Set subclass answers Set's methods, applied to the
        // set it is backed by.
        if let Some(backing @ View::Set(_)) = set_subclass_value(receiver).view()
            && let Some(result) =
                self.call_set_method(&backing.to_object(), method_name, arguments, position)?
        {
            // A subclass names itself around its members in braces, where
            // Set writes `Set[...]`.
            if matches!(method_name, "inspect" | "to_s")
                && let View::String(written) = result.view()
            {
                let written = written.as_str().to_string();
                let body = written
                    .strip_prefix("Set[")
                    .and_then(|rest| rest.strip_suffix(']'))
                    .unwrap_or(&written);
                let named = self.builtins().class_of(receiver).ruby_name();
                return Ok(Some(Object::string(format!("#<{}: {{{}}}>", named, body))));
            }
            // A method that answers the set itself answers the instance.
            return Ok(Some(match result.view() {
                View::Set(inner) if matches!(backing, View::Set(outer) if Rc::ptr_eq(inner, outer)) => {
                    receiver.clone()
                }
                _ => result.clone(),
            }));
        }

        // A pattern written as a literal is frozen where it stands. One
        // built by `Regexp.new` is not until it is frozen, so a program may
        // still change it.
        if method_name == "frozen?"
            && let View::Regex(pattern, _) = receiver.view()
        {
            return Ok(Some(Object::Bool(
                !self.pattern_was_built(pattern) || self.object_is_frozen(receiver),
            )));
        }
        if method_name == "freeze"
            && arguments.is_empty()
            && let View::Regex(..) = receiver.view()
        {
            self.freeze_object(receiver);
            return Ok(Some(receiver.clone()));
        }
        // The encoding a pattern is read in is settled from the pattern's own
        // address, which is where the encoding of the string it was built
        // from was recorded.
        // The source a pattern was written from is tagged with the encoding
        // the pattern is read in.
        if method_name == "source"
            && let View::Regex(pattern, flags) = receiver.view()
            && arguments.is_empty()
        {
            let named = self.pattern_encoding_name(pattern, flags);
            // A pattern in an encoding other than UTF-8 holds a character
            // to each of its bytes, which the source holds as those bytes.
            if !matches!(named, "UTF-8" | "US-ASCII")
                && pattern.chars().all(|held| (held as u32) < 0x100)
            {
                let made = crate::object::StringValue::from_bytes(pattern.to_string());
                made.set_encoding(named);
                return Ok(Some(Object::String(Rc::new(made))));
            }
            let made = crate::object::StringValue::with_encoding(pattern.to_string(), named);
            return Ok(Some(Object::String(Rc::new(made))));
        }
        if method_name == "fixed_encoding?"
            && let View::Regex(pattern, flags) = receiver.view()
        {
            return Ok(Some(Object::Bool(
                self.pattern_fixes_encoding(pattern, flags),
            )));
        }
        if method_name == "encoding"
            && let View::Regex(pattern, flags) = receiver.view()
        {
            if !arguments.is_empty() {
                return Err(crate::vm::errors::method_argument_error(
                    method_name,
                    0,
                    arguments.len(),
                    position,
                ));
            }
            let named = self.pattern_encoding_name(pattern, flags);
            return Ok(Some(self.encoding_object(named)));
        }
        // A Regexp is a primitive rather than an instance, so its methods are
        // dispatched before the class-name table below.
        if let View::Regex(pattern, flags) = receiver.view()
            && let Some(result) =
                self.call_regexp_method(pattern, flags, method_name, arguments, position)?
        {
            return Ok(Some(result));
        }

        // An instance of a Regexp subclass answers Regexp's methods, backed
        // by the pattern it was built with.
        if let Some(View::Regex(pattern, flags)) = regexp_subclass_value(receiver).view() {
            if matches!(method_name, "clone" | "dup" | "frozen?") {
                return self.call_object_method(receiver, method_name, arguments, position);
            }
            if method_name == "fixed_encoding?" {
                return Ok(Some(Object::Bool(
                    self.pattern_fixes_encoding(pattern, flags),
                )));
            }
            // The encoding and the source it is tagged in are the pattern's,
            // which the Regexp the instance holds answers for.
            if matches!(method_name, "encoding" | "source") {
                let pattern = Object::Regex(pattern.clone(), flags.clone());
                let class = self.builtins().class_of(&pattern);
                return self.call_native_method(&class, &pattern, method_name, arguments, position);
            }
            if let Some(result) =
                self.call_regexp_method(pattern, flags, method_name, arguments, position)?
            {
                return Ok(Some(result));
            }
        }

        // A Regexp allocated and never given a pattern matches in no
        // encoding, which Ruby reports as BINARY.
        if method_name == "encoding"
            && arguments.is_empty()
            && let View::Instance(instance) = receiver.view()
            && regexp_subclass_value(receiver).is_none()
            && super::class_methods::class_named_in_chain(&instance.borrow().class, "Regexp")
        {
            return Ok(Some(self.encoding_object("ASCII-8BIT")));
        }

        // Instances of a generated struct class get Struct's instance methods.
        if let View::Instance(instance) = receiver.view() {
            let instance_class = Rc::clone(&instance.borrow().class);
            if let Some(members) = self.struct_members_of(&instance_class)
                && let Some(result) = self.call_struct_instance_method(
                    &instance_class,
                    &members,
                    receiver,
                    method_name,
                    arguments,
                    position,
                )?
            {
                return Ok(Some(result));
            }
        }

        // A fiber carries the number naming its coroutine, so an instance of
        // a subclass answers the same methods as one of Fiber itself.
        if let View::Instance(instance) = receiver.view()
            && instance.borrow().get_var("__fiber__").is_some()
            && let Some(result) =
                self.call_fiber_method(receiver, method_name, arguments, position)?
        {
            return Ok(Some(result));
        }

        // A thread carries the block it runs, so an instance of a subclass
        // answers the same methods as one of Thread itself.
        if let View::Instance(instance) = receiver.view()
            && instance.borrow().get_var("__thread_block").is_some()
            && class.name() != "Thread"
            && let Some(result) =
                self.call_thread_method(receiver, method_name, arguments, position)?
        {
            return Ok(Some(result));
        }

        // An instance of a subclass of Mutex answers the same methods as one
        // of Mutex itself.
        if let View::Instance(instance) = receiver.view()
            && class.name() != "Thread::Mutex"
            && super::class_methods::class_named_in_chain(&instance.borrow().class, "Thread::Mutex")
            && let Some(result) =
                self.call_mutex_method(receiver, method_name, arguments, position)?
        {
            return Ok(Some(result));
        }

        // An instance of a subclass of Queue or SizedQueue answers the same
        // methods as one of the class it was made from, as concurrent-ruby's
        // TimeoutQueue does.
        if let View::Instance(instance) = receiver.view()
            && !matches!(class.name(), "Thread::Queue" | "Thread::SizedQueue")
            && super::class_methods::class_named_in_chain(&instance.borrow().class, "Thread::Queue")
            && let Some(result) =
                self.call_queue_method(receiver, method_name, arguments, position)?
        {
            return Ok(Some(result));
        }

        self.call_native_by_owner(class, receiver, method_name, arguments, position)
    }

    /// The native method of the class `method_name` was found on, run for
    /// `receiver`.
    fn call_native_by_owner(
        &mut self,
        class: &Class,
        receiver: &Object,
        method_name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        match class.name() {
            "Object" | "Proc" | "Method" => {
                self.call_object_method(receiver, method_name, arguments, position)
            }
            "String" => {
                if let Some(answer) =
                    self.call_string_mutation(receiver, method_name, arguments, position)?
                {
                    return Ok(Some(answer));
                }
                let answer = self.call_string_method(receiver, method_name, arguments, position)?;
                Ok(carry_string_encoding(receiver, method_name, answer))
            }
            // Symbol shares String's character-level methods (`length`,
            // `upcase`, `start_with?`, comparison). Object's come first so
            // `class`, `inspect`, and friends report Symbol.
            "Symbol" => {
                // The names a symbol answers for itself come first, since
                // Object answers `to_s` for anything at all.
                let View::Symbol(text) = receiver.view() else {
                    return Ok(None);
                };
                // The names a Symbol answers for itself: `id2name` and `name`
                // give its characters, and `intern` and `to_sym` give it back.
                // A symbol named in ASCII is written in ASCII, and one with
                // any other character is written in UTF-8. A symbol in an
                // encoding that is not ASCII-compatible keeps its encoding
                // whatever it spells.
                let named_in = || {
                    let ascii_compatible =
                        crate::vm::native_methods::string_methods::wide_encoding(
                            text.encoding_name(),
                        )
                        .is_none();
                    if ascii_compatible && text.as_str().is_ascii() {
                        "US-ASCII".to_string()
                    } else {
                        text.encoding_name().to_string()
                    }
                };
                match method_name {
                    // `name` answers one frozen string per symbol, where
                    // `id2name` hands back a fresh one each time.
                    "name" => {
                        let slot = format!("__symbol_name_{}", text.as_str());
                        let held = self.memoized_text(&slot, &text.as_str());
                        if let View::String(made) = held.view() {
                            made.set_encoding(named_in());
                            made.freeze();
                        }
                        return Ok(Some(held));
                    }
                    "id2name" | "to_s" => {
                        let spelled =
                            crate::object::StringValue::with_encoding(text.to_text(), named_in());
                        // A name standing for the bytes an encoding spells it
                        // with keeps standing for them.
                        if text.holds_bytes() {
                            spelled.mark_bytes();
                        }
                        // Ruby 3.4 hands this string back with notice that a
                        // later release will freeze it, so the first change
                        // made to it says so.
                        spelled.chill(format!(
                            "warning: string returned by :{}.to_s will be frozen in the future",
                            text.as_str()
                        ));
                        return Ok(Some(Object::String(Rc::new(spelled))));
                    }
                    "encoding" => {
                        let named = Object::String(Rc::new(
                            crate::object::StringValue::with_encoding(text.to_text(), named_in()),
                        ));
                        return self.call_string_method(&named, method_name, arguments, position);
                    }
                    "intern" | "to_sym" => return Ok(Some(receiver.clone())),
                    // A Symbol compares its case only against another Symbol,
                    // where a String compares against anything that reads as
                    // one.
                    "casecmp" | "casecmp?" if arguments.len() == 1 => {
                        let View::Symbol(other) = arguments[0].view() else {
                            return Ok(Some(Object::Nil));
                        };
                        let left = Object::String(Rc::clone(text));
                        let right = Object::String(Rc::clone(other));
                        return self.call_string_method(&left, method_name, &[right], position);
                    }
                    _ => {}
                }
                if !symbol_answers_through_its_characters(method_name)
                    && let Some(result) =
                        self.call_object_method(receiver, method_name, arguments, position)?
                {
                    return Ok(Some(result));
                }
                // Only the names Symbol defines or takes from Comparable are
                // answered through its characters, so `-@` and the rest of
                // String's are not.
                if !symbol_defines(method_name) {
                    return Ok(None);
                }
                let as_string = Object::String(Rc::clone(text));
                let answered =
                    self.call_string_method(&as_string, method_name, arguments, position)?;
                // The methods that answer a name answer a Symbol from a
                // Symbol, where String's own answer a String.
                let answers_a_symbol = matches!(
                    method_name,
                    "upcase" | "downcase" | "capitalize" | "swapcase" | "succ" | "next"
                );
                Ok(match answered.view() {
                    Some(View::String(text)) if answers_a_symbol => {
                        Some(Object::Symbol(text.clone()))
                    }
                    other => other.map(View::to_object),
                })
            }
            "Integer" => self.call_int_method(receiver, method_name, arguments, position),
            "Array" => self.call_array_method(receiver, method_name, arguments, position),
            "Hash" => self.call_hash_method(receiver, method_name, arguments, position),
            "Float" => self.call_float_method(receiver, method_name, arguments, position),
            "Range" => self.call_range_method(receiver, method_name, arguments, position),
            "Rational" => self.call_rational_method(receiver, method_name, arguments, position),
            "Complex" => self.call_complex_method(receiver, method_name, arguments, position),
            "Set" => self.call_set_method(receiver, method_name, arguments, position),
            "Exception" => self.call_exception_method(receiver, method_name, arguments, position),
            "Thread" => self.call_thread_method(receiver, method_name, arguments, position),
            "Fiber" => self.call_fiber_method(receiver, method_name, arguments, position),
            "Thread::Queue" | "Thread::SizedQueue" => {
                self.call_queue_method(receiver, method_name, arguments, position)
            }
            "Thread::Mutex" => self.call_mutex_method(receiver, method_name, arguments, position),
            "Thread::ConditionVariable" => {
                self.call_condition_variable_method(receiver, method_name, arguments, position)
            }
            "Process::Status" => {
                self.call_process_status_method(receiver, method_name, arguments, position)
            }
            _ => Ok(None),
        }
    }
}
