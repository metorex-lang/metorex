// `super` expression: dispatch to the same method in the parent class.

use crate::error::MetorexError;
use crate::lexer::Position;
use crate::object::Object;
use crate::object::{OptionView, View};
use std::rc::Rc;

use crate::class::Class;
use crate::vm::core::VirtualMachine;
use crate::vm::utils::position_to_location;

/// What a `super` call was written as: the arguments it passes, and the
/// block it carries.
struct SuperCall<'a> {
    arguments: &'a SuperArguments,
    block: Option<Object>,
}

/// The arguments a `super` call passes: the running method's own, for a
/// bare `super`, or those written, evaluated before the parent method is
/// looked for, as CRuby evaluates them.
pub(crate) enum SuperArguments {
    Forwarded,
    Written {
        values: Vec<Object>,
        /// Whether one was `&block`, which named the block itself.
        block_argument: bool,
    },
}

impl SuperArguments {
    /// The values written, none for a bare `super`.
    fn values(&self) -> Vec<Object> {
        match self {
            SuperArguments::Forwarded => Vec::new(),
            SuperArguments::Written { values, .. } => values.clone(),
        }
    }
}

impl VirtualMachine {
    /// The block `super` hands on when none is written on it: the one this
    /// method was called with.
    pub(crate) fn block_super_passes(&self) -> Option<Object> {
        self.environment()
            .get("__block__")
            .filter(|held| matches!(held.view(), View::Block(_)))
    }

    /// Call the parent's method of the running method's name, with the
    /// arguments evaluated and the block the call carries. Walks the
    /// inheritance chain from the receiver's class to find the class
    /// defining the current method, then invokes the same-named method on
    /// that class's superclass.
    pub(crate) fn super_with(
        &mut self,
        arguments: &SuperArguments,
        super_block: Option<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        // A `method_missing` handed a bare name hands it on to the one
        // `super` reaches, which is handed the bare name in its turn.
        let handed_on = self
            .bare_names_missing
            .last()
            .filter(|(_, depth)| self.call_stack.len() == *depth + 1)
            .map(|(bare, _)| (bare.clone(), self.call_stack.len()));
        let carried = handed_on.is_some();
        if let Some(entry) = handed_on {
            self.bare_names_missing.push(entry);
        }
        // So is a name a call was refused for.
        let refused_on = self
            .refused_names_missing
            .last()
            .filter(|(_, depth, _)| self.call_stack.len() == *depth + 1)
            .map(|(refused, _, word)| (refused.clone(), self.call_stack.len(), *word));
        let carried_refusal = refused_on.is_some();
        if let Some(entry) = refused_on {
            self.refused_names_missing.push(entry);
        }
        let answered = self.super_from_running_method(arguments, super_block, position);
        if carried_refusal {
            self.refused_names_missing.pop();
        }
        if carried {
            self.bare_names_missing.pop();
        }
        answered
    }

    /// Run `super` for `receiver`, an instance backed by a core value,
    /// from the native methods of `core`, the core class it reached, and
    /// past them from the first ancestor above `core` that defines the name.
    fn super_into_native(
        &mut self,
        core: &Rc<Class>,
        receiver: Object,
        method_name: &str,
        evaluated_args: Vec<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        if let Some(result) =
            self.call_native_method(core, &receiver, method_name, &evaluated_args, position)?
        {
            return Ok(result);
        }
        if let Some((owner, method)) = walk_ancestors(core)
            .iter()
            .skip(1)
            .find_map(|held| {
                held.find_own_method(method_name)
                    .map(|found| (Rc::clone(held), found))
            })
            .filter(|(_, method)| !method.is_undefined)
        {
            return self.invoke_method(owner, method, receiver, evaluated_args, position);
        }
        self.super_past_every_ancestor(method_name, evaluated_args, position)
    }

    fn super_from_running_method(
        &mut self,
        arguments: &SuperArguments,
        super_block: Option<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        // Get the current method name from the call stack.
        // The call stack stores method names as "Class#method".
        // A block names the method it was written in, whichever method is
        // running it, and `super` there reaches that method's parent.
        let current_frame = match self.call_stack.last() {
            Some(top) if top.block_depth() > 0 => top.written_in().map(str::to_string),
            Some(top) => Some(top.name().to_string()),
            None => None,
        }
        .ok_or_else(|| {
            MetorexError::runtime_error(
                "super called outside of a method context".to_string(),
                position_to_location(position),
            )
        })?;

        // Extract the class name and method name. An instance method is
        // named `Class#method` and one on a class object `Class.method`,
        // which is how a backtrace writes each.
        let separator = current_frame
            .rfind('#')
            .into_iter()
            .chain(current_frame.rfind('.'))
            .max();
        let (class_name, method_name) = if let Some(pos) = separator {
            (
                current_frame[..pos].to_string(),
                current_frame[pos + 1..].to_string(),
            )
        } else {
            return Err(MetorexError::runtime_error(
                "super called in invalid context (no class information)".to_string(),
                position_to_location(position),
            ));
        };

        // Class-method super: `def self.foo; super; end` — walk self's
        // ancestor chain looking for a matching *class* method (stored under
        // the `__class__` prefix or on the class's singleton class). When the
        // method was mixed in (e.g. `class << F; include M; end`), the defining
        // class may not be self's class itself; walking from self's immediate
        // superclass handles that case.
        if let Some(self_object) = self.environment().get("self")
            && let View::Class(self_class) | View::Module(self_class) = self_object.view()
        {
            let self_class = self_class.clone();
            let self_class = Rc::clone(&self_class);
            let evaluated_args = self.super_arguments(arguments, &super_block, position)?;
            // A module extended with another module reaches that module's
            // copy through `super`: the extended copy sits just above the
            // receiver's own module-level method in the singleton chain. The
            // copy's own `super` goes on past it, below.
            // In a block, the method the block was written in is the one
            // whose owner `super` starts past.
            let block_owner = match self.call_stack.last() {
                Some(top) if top.block_depth() > 0 => top.owner_class().cloned(),
                _ => None,
            };
            let running_owner = block_owner.or_else(|| self.running_owner());
            // A module made by a subclass of Module runs the instance methods
            // that subclass and its modules define, and `super` from one goes
            // on through those ancestors, as it does for any other object.
            if let Some(made_from) = self_class.instance_of()
                && let Some(owner) = &running_owner
            {
                let chain = walk_ancestors(&made_from);
                if let Some(at) = chain.iter().position(|held| Rc::ptr_eq(held, owner)) {
                    if let Some((next, method)) = chain.iter().skip(at + 1).find_map(|held| {
                        held.find_own_method(&method_name)
                            .filter(|method| !method.is_undefined)
                            .map(|method| (Rc::clone(held), method))
                    }) {
                        return self.invoke_method(
                            next,
                            method,
                            self_object,
                            evaluated_args,
                            position,
                        );
                    }
                    // Module#initialize runs a block it is given as the
                    // module's body, and given none does nothing more.
                    if method_name == "initialize" {
                        if let Some(View::Block(body)) = super_block.view() {
                            self.apply_block_as_class_body_with_self(
                                &self_class,
                                body,
                                position,
                                self_object.clone(),
                            )?;
                            self_class.set_current_visibility("public");
                        }
                        return Ok(Object::Nil);
                    }
                    // BasicObject#method_missing raises NoMethodError.
                    if method_name == "method_missing" {
                        return self.super_past_every_ancestor(
                            &method_name,
                            evaluated_args,
                            position,
                        );
                    }
                }
            }
            // Only the receiver's own `def self.name` reaches the copy this
            // way. A method of an extended module goes on through the
            // singleton ancestors below, past the modules extended before it.
            // One a superclass wrote, running for this class, goes on past
            // that superclass rather than into what this class extended.
            // A subclass running a superclass's `def self.name` reaches what
            // that superclass extended the same way.
            let writes_running_class_method = |class: &Rc<crate::class::Class>| {
                self.running_methods
                    .last()
                    .map(|running| &running.method)
                    .is_some_and(|running| {
                        crate::vm::method_lookup::module_own_method(class, &method_name)
                            .is_some_and(|own| Rc::ptr_eq(&own, running))
                            && class
                                .find_own_method(&format!("__class__{}", method_name))
                                .is_some_and(|own| Rc::ptr_eq(&own, running))
                    })
            };
            let mut class_method_writer = Some(Rc::clone(&self_class));
            while let Some(class) = class_method_writer.clone() {
                if writes_running_class_method(&class) {
                    break;
                }
                class_method_writer = class.superclass();
            }
            let running_its_own_class_method = class_method_writer.is_some();
            let class_method_writer = class_method_writer.unwrap_or_else(|| Rc::clone(&self_class));
            if running_its_own_class_method
                && let Some(View::Method(extended)) = class_method_writer
                    .get_class_var(&format!("__ext__{}", method_name))
                    .view()
                && !self
                    .running_methods
                    .last()
                    .map(|running| &running.method)
                    .is_some_and(|running| Rc::ptr_eq(running, extended))
            {
                return self.invoke_method(
                    Rc::clone(&class_method_writer),
                    extended.clone(),
                    self_object,
                    evaluated_args,
                    position,
                );
            }
            // `extend` called as a method records no copy, and the module it
            // named sits among the singleton class's ancestors, past the
            // singleton class that holds the running method.
            if running_its_own_class_method
                && let Some(singleton) = class_method_writer.singleton_class_slot().clone()
                && let Some((next, method)) =
                    walk_ancestors(&singleton).iter().skip(1).find_map(|held| {
                        held.find_own_method(&method_name)
                            .map(|method| (Rc::clone(held), method))
                    })
            {
                return self.invoke_method(next, method, self_object, evaluated_args, position);
            }
            // A method written in a module a class extended sits among the
            // class's singleton ancestors, and `super` there reaches the next
            // one of them that defines the method.
            let mut holder = Some(Rc::clone(&self_class));
            // Whether the running method was found among those ancestors with
            // nothing past it defining the name, which leaves the core
            // library's method as the one `super` reaches.
            let mut past_every_module = false;
            while let (Some(owner), Some(class)) = (&running_owner, holder.clone()) {
                if let Some(singleton) = class.singleton_class_slot().clone() {
                    let chain = walk_ancestors(&singleton);
                    if let Some(at) = chain.iter().position(|held| Rc::ptr_eq(held, owner)) {
                        // The singleton class holds the class's own
                        // `def self.` methods, which are kept on the class.
                        let own_key = format!("__class__{}", method_name);
                        if let Some((next, method)) = chain.iter().skip(at + 1).find_map(|held| {
                            held.find_own_method(&method_name)
                                .map(|method| (Rc::clone(held), method))
                                .or_else(|| {
                                    Rc::ptr_eq(held, &singleton)
                                        .then(|| class.find_own_method(&own_key))
                                        .flatten()
                                        .map(|method| (Rc::clone(&class), method))
                                })
                                .or_else(|| attached_class_method(held, &own_key))
                        }) {
                            return self.invoke_method(
                                next,
                                method,
                                self_object.clone(),
                                evaluated_args,
                                position,
                            );
                        }
                        past_every_module = true;
                        break;
                    }
                }
                holder = class.superclass();
            }
            // A method Module or Class itself defines, running for a module
            // or class, goes on through the ancestors of the receiver's class.
            if !past_every_module && let Some(owner) = &running_owner {
                let receiver_class = if matches!(self_object.view(), View::Class(_)) {
                    "Class"
                } else {
                    "Module"
                };
                if let Some(View::Class(class_of_receiver)) =
                    self.globals().get(receiver_class).view()
                {
                    let chain = walk_ancestors(class_of_receiver);
                    if let Some(at) = chain.iter().position(|held| Rc::ptr_eq(held, owner))
                        && let Some((next, method)) = chain.iter().skip(at + 1).find_map(|held| {
                            held.find_own_method(&method_name)
                                .filter(|method| !method.is_undefined)
                                .map(|method| (Rc::clone(held), method))
                        })
                    {
                        return self.invoke_method(
                            next,
                            method,
                            self_object.clone(),
                            evaluated_args,
                            position,
                        );
                    }
                }
            }
            let class_method_key = format!("__class__{}", method_name);
            // The search starts above the class whose own class method is
            // running, so each override in a chain reaches the next one up
            // rather than itself.
            let running = self
                .running_methods
                .last()
                .map(|running| Rc::clone(&running.method));
            let own_class_method = |class: &Rc<crate::class::Class>| {
                class
                    .singleton_class_slot()
                    .clone()
                    .and_then(|singleton| singleton.find_own_method(&method_name))
                    .or_else(|| class.find_own_method(&class_method_key))
            };
            let mut defining = Some(Rc::clone(&self_class));
            // A block runs inside whichever method yielded to it, so the
            // class its frame names is the one whose class method it was
            // written in.
            let in_a_block = matches!(self.call_stack.last(), Some(top) if top.block_depth() > 0);
            if in_a_block {
                let mut probe = Some(Rc::clone(&self_class));
                while let Some(class) = probe {
                    if class.name() == class_name && own_class_method(&class).is_some() {
                        defining = Some(Rc::clone(&class));
                        break;
                    }
                    probe = class.superclass();
                }
            } else if let Some(running) = &running {
                let mut probe = Some(Rc::clone(&self_class));
                while let Some(class) = probe {
                    if own_class_method(&class).is_some_and(|own| Rc::ptr_eq(&own, running)) {
                        defining = Some(Rc::clone(&class));
                        break;
                    }
                    probe = class.superclass();
                }
            }
            let mut current = if past_every_module {
                None
            } else {
                defining.and_then(|class| class.superclass())
            };
            while let Some(cls) = current {
                let candidate = cls
                    .singleton_class_slot()
                    .clone()
                    .and_then(|sc| sc.find_method(&method_name))
                    .or_else(|| cls.find_method(&class_method_key));
                if let Some(method) = candidate {
                    return self.invoke_method(
                        Rc::clone(&cls),
                        method,
                        self_object.clone(),
                        evaluated_args,
                        position,
                    );
                }
                current = cls.superclass();
            }
            if let Some(result) = self.super_to_core_method(
                &self_class,
                &self_object,
                &method_name,
                evaluated_args.clone(),
                position,
            )? {
                return Ok(result);
            }
            // A module prepended to the class's singleton class stands ahead
            // of the class's native methods, and its `super` reaches them.
            if crate::vm::method_lookup::singleton_prepended_method(&self_class, &method_name)
                .is_some()
            {
                let native_class = self.builtins().class_of(&self_object);
                if let Some(result) = self.call_native_method(
                    &native_class,
                    &self_object,
                    &method_name,
                    &evaluated_args,
                    position,
                )? {
                    return Ok(result);
                }
            }
            return self.super_finds_nothing(&self_object, &method_name, evaluated_args, position);
        }

        // Get the current self (must be an instance)
        let instance = match self.environment().get("self").view() {
            Some(View::Instance(instance_rc)) => instance_rc.clone(),
            // An exception's `initialize_copy` has nothing left to reach. Its
            // `initialize` goes on to a parent's written in Ruby, and past
            // those to Exception#initialize, as any other built-in does.
            Some(View::Exception(_)) if method_name == "initialize_copy" => {
                return Ok(Object::Nil);
            }
            // `self` is a built-in value, so the running method was written
            // on a reopened core class or on a module prepended to one.
            Some(other) => {
                return self.eval_super_on_builtin(
                    other.to_object(),
                    &class_name,
                    &method_name,
                    SuperCall {
                        arguments,
                        block: super_block,
                    },
                    position,
                );
            }
            None => {
                return Err(MetorexError::runtime_error(
                    "super can only be called from within a method".to_string(),
                    position_to_location(position),
                ));
            }
        };

        // Get the instance's class to walk the inheritance chain
        let instance_borrowed = instance.borrow();
        let instance_class = &instance_borrowed.class;

        // Find the class that matches the current frame's class name. We walk
        // the full ancestor chain — own class, its mixins, its superclass (and
        // that superclass's mixins, recursively) — so that methods mixed in
        // via `include` are reachable as the defining class.
        // A singleton method's `super` reaches the class's own copy, so the
        // receiver's singleton class comes ahead of its class in the chain.
        let block_owner = match self.call_stack.last() {
            Some(top) if top.block_depth() > 0 => top.owner_class().cloned(),
            _ => None,
        };
        let running_owner = block_owner.or_else(|| self.running_owner());
        let singleton = instance_borrowed.singleton_class();
        let cache_key = singleton.is_none().then(|| SuperKey {
            class: Rc::as_ptr(instance_class) as usize,
            owner: running_owner
                .as_ref()
                .map_or(0, |owner| Rc::as_ptr(owner) as usize),
            frame: current_frame.into_boxed_str(),
        });
        let backed = || {
            crate::vm::native_methods::subclasses::subclass_backing(&Object::Instance(Rc::clone(
                &instance,
            )))
            .is_some()
        };
        if let Some(key) = &cache_key
            && let Some((owner, method)) = cached_super(key, instance_class, &running_owner)
            && (method.is_some() || backed())
        {
            let evaluated_args = self.super_arguments(arguments, &super_block, position)?;
            drop(instance_borrowed);
            let receiver = Object::Instance(Rc::clone(&instance));
            return match method {
                Some(method) => {
                    self.invoke_method(owner, method, receiver, evaluated_args, position)
                }
                None => {
                    self.super_into_native(&owner, receiver, &method_name, evaluated_args, position)
                }
            };
        }
        let mut chain = Vec::new();
        let class_ancestors = self.super_ancestors(instance_class);
        if let Some(singleton) = &singleton {
            // The modules prepended to the singleton class stand ahead of it,
            // and the ones the object was extended with, or that its
            // singleton class includes, between it and the class.
            for ancestor in walk_ancestors(singleton) {
                if !chain.iter().any(|c| Rc::ptr_eq(c, &ancestor))
                    && !class_ancestors.iter().any(|c| Rc::ptr_eq(c, &ancestor))
                {
                    chain.push(ancestor);
                }
            }
        }
        for ancestor in class_ancestors {
            if !chain.iter().any(|c| Rc::ptr_eq(c, &ancestor)) {
                chain.push(ancestor);
            }
        }
        // The running method records the module it was defined in, which is
        // the only way to place a method from an anonymous module or from one
        // of two modules that share a name. Matching the frame's class name
        // covers the cases where no owner was recorded.
        // In a block, the method the block was written in is the one whose
        // owner `super` starts past, whichever method is running the block.
        let cached_owner = running_owner.clone();
        // A method a refinement holds stands in front of the class it
        // refines, so `super` from it starts at that class's own method.
        let refined_at = running_owner
            .as_ref()
            .and_then(|owner| owner.get_class_var(crate::vm::native_methods::REFINEMENT_TARGET_KEY))
            .and_then(|target| match target.view() {
                View::Class(refined) | View::Module(refined) => {
                    chain.iter().position(|c| Rc::ptr_eq(c, refined))
                }
                _ => None,
            });
        let recorded_owner =
            running_owner.filter(|owner| chain.iter().any(|c| Rc::ptr_eq(c, owner)));
        // A method bound into a hierarchy its own module is not part of has
        // no place in the chain. `super` from it reaches whatever the
        // receiver's own ancestors define, so the search starts at the top.
        let placed = recorded_owner.or_else(|| {
            // A class made with `Class.new` and named afterwards answers
            // to the name it was given, which is the one a frame shows.
            chain
                .iter()
                .find(|c| c.name() == class_name || c.ruby_name() == class_name)
                .cloned()
        });
        let defining_class = match &placed {
            Some(found) => Rc::clone(found),
            None => Rc::clone(&chain[0]),
        };

        // Locate the method in the ancestor chain AFTER the defining class.
        // In Ruby, `super` looks up the next method in the chain — that may
        // live on the defining class's superclass, OR on a mixin that the
        // defining class brings in, OR on a class/module further up.
        // A Hash, Array, or String subclass's instance answers what its core
        // class writes natively, from that class's place in the chain.
        let backed = backed();
        let mut native_at: Option<Rc<Class>> = None;
        let next_in_chain: Option<(Rc<Class>, Rc<crate::object::Method>)> = {
            let mut found = None;
            // How much of the chain the defining class stands above, which
            // is the whole of it when the method belongs nowhere in it.
            let start_at = match &placed {
                _ if refined_at.is_some() => refined_at,
                Some(found) => chain
                    .iter()
                    .position(|c| Rc::ptr_eq(c, found))
                    .map(|at| at + 1),
                None => Some(0),
            };
            if let Some(idx) = start_at {
                // The chain is already linearized, so each ancestor is asked
                // only for its own method. Walking its mixins and prepends
                // again would hand back the method `super` was called from.
                // A method written `def object.name` is kept on the object,
                // and answers for its singleton class.
                for anc in chain.iter().skip(idx) {
                    let own = anc.find_own_method(&method_name).or_else(|| {
                        singleton
                            .as_ref()
                            .filter(|singleton| Rc::ptr_eq(singleton, anc))
                            .and_then(|_| instance_borrowed.find_singleton_method(&method_name))
                    });
                    if let Some(method) = own {
                        found = Some((Rc::clone(anc), method));
                        break;
                    }
                    if backed && matches!(anc.name(), "Hash" | "Array" | "String") {
                        native_at = Some(Rc::clone(anc));
                        break;
                    }
                }
            }
            found
        };
        if let Some(core) = native_at {
            if let Some(key) = cache_key
                && refined_at.is_none()
            {
                remember_super(key, instance_class, &cached_owner, &core, None);
            }
            let evaluated_args = self.super_arguments(arguments, &super_block, position)?;
            drop(instance_borrowed);
            let receiver = Object::Instance(Rc::clone(&instance));
            return self.super_into_native(&core, receiver, &method_name, evaluated_args, position);
        }
        if let Some((owner, method)) = next_in_chain {
            if let Some(key) = cache_key
                && refined_at.is_none()
                && !method.is_undefined
            {
                remember_super(key, instance_class, &cached_owner, &owner, Some(&method));
            }
            let evaluated_args = self.super_arguments(arguments, &super_block, position)?;
            drop(instance_borrowed);
            // An ancestor that undefined the method ends the search there.
            if method.is_undefined {
                let self_val = Object::Instance(Rc::clone(&instance));
                return self.super_finds_nothing(&self_val, &method_name, evaluated_args, position);
            }
            return self.invoke_method(
                owner,
                method,
                Object::Instance(Rc::clone(&instance)),
                evaluated_args,
                position,
            );
        }

        // Get the parent class of the defining class. If there's no superclass,
        // fall back to Object semantics for well-known methods.
        let parent_class = match defining_class.superclass() {
            Some(p) => p,
            None => {
                // Object#<=> returns 0 if self.equal?(other), else nil
                if method_name == "<=>" {
                    drop(instance_borrowed);
                    let evaluated_args = arguments.values();
                    let self_val = self.environment().get("self").unwrap_or(Object::Nil);
                    if let Some(other) = evaluated_args.first() {
                        let same = matches!(
                            (self_val.view(), other.view()),
                            (View::Instance(a), View::Instance(b)) if Rc::ptr_eq(a, b)
                        );
                        return Ok(if same { Object::Int(0) } else { Object::Nil });
                    }
                    return Ok(Object::Nil);
                }
                if method_name == "initialize" {
                    drop(instance_borrowed);
                    let evaluated_args = arguments.values();
                    return self.super_initialize(&evaluated_args, position);
                }
                // A module has no superclass of its own, so what answers
                // next is what every object answers.
                drop(instance_borrowed);
                let evaluated_args = self.super_arguments(arguments, &super_block, position)?;
                return self.super_past_every_ancestor(&method_name, evaluated_args, position);
            }
        };

        // Look up the method in the parent class. If not found and the method
        // is one of the well-known Object-level fallbacks (e.g. `<=>`), mirror
        // the None-superclass branch above so e.g. `super` in a user class's
        // `<=>` still degrades to `self.equal?(other) ? 0 : nil`.
        let method = match parent_class.find_method(&method_name) {
            Some(m) => m,
            None if method_name == "<=>" => {
                drop(instance_borrowed);
                let evaluated_args = arguments.values();
                let self_val = self.environment().get("self").unwrap_or(Object::Nil);
                if let Some(other) = evaluated_args.first() {
                    let same = matches!(
                        (self_val.view(), other.view()),
                        (View::Instance(a), View::Instance(b)) if Rc::ptr_eq(a, b)
                    );
                    return Ok(if same { Object::Int(0) } else { Object::Nil });
                }
                return Ok(Object::Nil);
            }
            None => {
                // Kernel's methods live in the native dispatch tables rather
                // than in any class's method map, so `super` inside a class
                // that overrides one (a `def load` calling `super`) has to
                // reach them here.
                drop(instance_borrowed);
                let evaluated_args = self.super_arguments(arguments, &super_block, position)?;
                return self.super_past_every_ancestor(&method_name, evaluated_args, position);
            }
        };

        // Evaluate the arguments (or forward the enclosing method's args for
        // bare `super`).
        let evaluated_args = self.super_arguments(arguments, &super_block, position)?;

        // Drop the borrow before invoking the method
        drop(instance_borrowed);

        // Invoke the parent method with self as the receiver
        self.invoke_method(
            parent_class,
            method,
            Object::Instance(Rc::clone(&instance)),
            evaluated_args,
            position,
        )
    }

    /// What `super` from a class or module method reaches once no
    /// ancestor's method table holds the name: the core library's hooks and
    /// the class, module, and Kernel methods it writes natively. `None` when
    /// none of them answers.
    pub(crate) fn super_to_core_method(
        &mut self,
        self_class: &Rc<Class>,
        self_object: &Object,
        method_name: &str,
        evaluated_args: Vec<Object>,
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        // The mixin hooks have real default implementations rather than
        // no-op ones: `super` from an override performs the default.
        match method_name {
            "append_features" | "prepend_features" => {
                if let Some(View::Class(target) | View::Module(target)) =
                    evaluated_args.first().view()
                {
                    let target = Rc::clone(target);
                    if method_name == "prepend_features" {
                        self.default_prepend_features(&target, self_class, position)?;
                    } else {
                        self.default_append_features(&target, self_class, position)?;
                    }
                    return Ok(Some(Object::Module(Rc::clone(self_class))));
                }
            }
            "extend_object" => {
                if let Some(target) = evaluated_args.first() {
                    let target = target.clone();
                    self.default_extend_object(&target, self_class, position)?;
                    return Ok(Some(Object::Module(Rc::clone(self_class))));
                }
            }
            _ => {}
        }
        // The Module and Class hooks have silent no-op default
        // implementations, so `super` from an override of one of them
        // returns nil.
        if matches!(
            method_name,
            "inherited"
                | "included"
                | "extended"
                | "prepended"
                | "const_added"
                | "method_added"
                | "method_removed"
                | "method_undefined"
                | "singleton_method_added"
                | "singleton_method_removed"
                | "singleton_method_undefined"
        ) {
            return Ok(Some(Object::Nil));
        }
        // An override of `allocate` reaches the core library's, which
        // makes the instance.
        if method_name == "allocate" {
            return self.allocate_instance(self_class, position).map(Some);
        }
        // An override of `new` on a class reaches the core library's,
        // which allocates the instance and runs `initialize`.
        if method_name == "new" && matches!(self_object.view(), View::Class(_)) {
            return self
                .invoke_class(Rc::clone(self_class), evaluated_args, position)
                .map(Some);
        }
        // BasicObject#method_missing raises NoMethodError for the name.
        if method_name == "method_missing" {
            return self
                .super_past_every_ancestor(method_name, evaluated_args, position)
                .map(Some);
        }
        if method_name == "const_missing"
            && let [View::Symbol(name) | View::String(name)] = evaluated_args
                .iter()
                .map(Object::view)
                .collect::<Vec<_>>()
                .as_slice()
        {
            let name = name.as_str().to_string();
            return self
                .default_const_missing(self_class, &name, position)
                .map(Some);
        }
        // Any other class method the core library writes natively
        // answers a `super` from an override of it, and so does a module
        // method, such as the `Process._fork` a prepended module wraps.
        if matches!(self_object.view(), View::Module(_))
            && let Some(result) = self.call_module_methods(
                self_class,
                self_object,
                method_name,
                &evaluated_args,
                position,
            )?
        {
            return Ok(Some(result));
        }
        if let Some(result) =
            self.call_class_methods(self_class, method_name, &evaluated_args, position)?
        {
            return Ok(Some(result));
        }
        if matches!(self_object.view(), View::Class(_))
            && let Some(result) = self.call_inherited_class_methods(
                self_class,
                method_name,
                &evaluated_args,
                position,
            )?
        {
            return Ok(Some(result));
        }
        // Past Module and Object a class object's ancestors end in
        // Kernel, whose methods metorex writes natively, among the
        // methods every object has or as functions.
        let is_function = matches!(
            self.globals().get(method_name).view(),
            Some(View::NativeFunction(_))
        );
        if !is_function
            && let Some(result) =
                self.call_object_method(self_object, method_name, &evaluated_args, position)?
        {
            return Ok(Some(result));
        }
        if crate::vm::native_methods::is_native_kernel_method(method_name) {
            if method_name == "warn" {
                return self
                    .kernel_warn_for(Some(self_object), evaluated_args, position)
                    .map(Some);
            }
            return self
                .call_native_function(method_name, evaluated_args, position)
                .map(Some);
        }
        Ok(None)
    }

    /// `super` from a method whose `self` is a built-in value rather than an
    /// instance: `class Integer; def +(o); super; end; end`, or the same
    /// method written on a module prepended to Integer. Walks the receiver's
    /// ancestors past the defining class, then falls through to the native
    /// implementation the core class carries.
    /// The arguments a `super` call hands on, with the block it carries made
    /// pending. A written `&arg` names the block itself, so the one the
    /// enclosing method was called with stands in only when there is none.
    fn super_arguments(
        &mut self,
        arguments: &SuperArguments,
        super_block: &Option<Object>,
        position: Position,
    ) -> Result<Vec<Object>, MetorexError> {
        // The block `super` hands on was given to the method making the call,
        // which is the one that answers for whether it is used.
        match arguments {
            SuperArguments::Forwarded => {
                self.pending_block_from_ampersand = super_block.is_some();
                self.pending_block = super_block.clone();
                self.implicit_super_arguments(position)
            }
            // A written `&arg` named the block itself as it was evaluated.
            SuperArguments::Written {
                values,
                block_argument: true,
            } => Ok(values.clone()),
            SuperArguments::Written { values, .. } => {
                self.pending_block_from_ampersand = super_block.is_some();
                self.pending_block = super_block.clone();
                Ok(values.clone())
            }
        }
    }

    /// The method every object answers that `super` reaches past the
    /// receiver's ancestors, as a C method's `rb_call_super` does too.
    /// `None` when there is none.
    pub(crate) fn super_to_object_method(
        &mut self,
        self_val: &Object,
        method_name: &str,
        evaluated_args: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        // A struct's own methods come before the ones every object has, so
        // `super` from a struct subclass's `==` compares the members rather
        // than the two objects.
        if let View::Instance(instance) = self_val.view()
            && crate::vm::native_methods::struct_members(&instance.borrow().class).is_some()
            && !matches!(method_name, "method_missing" | "initialize")
        {
            let backing = self.builtins().class_of(self_val);
            if let Some(result) = self.call_native_method(
                backing.as_ref(),
                self_val,
                method_name,
                evaluated_args,
                position,
            )? {
                return Ok(Some(result));
            }
        }
        // `method_missing` reached through `super` reports the method as one
        // nothing defines, which the caller writes.
        if method_name == "method_missing" {
            return Ok(None);
        }
        self.call_object_method(self_val, method_name, evaluated_args, position)
    }

    /// What `super` reaches once no ancestor defines the method: the
    /// methods every object answers, which live in the native tables.
    fn super_past_every_ancestor(
        &mut self,
        method_name: &str,
        evaluated_args: Vec<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        let self_val = self.environment().get("self").unwrap_or(Object::Nil);
        if let Some(result) =
            self.super_to_object_method(&self_val, method_name, &evaluated_args, position)?
        {
            return Ok(result);
        }
        if matches!(
            self.globals().get(method_name).view(),
            Some(View::NativeFunction(_))
        ) {
            return self.call_native_function(method_name, evaluated_args, position);
        }
        // `super` from an override of `method_missing` reaches
        // BasicObject's, whose whole job is to raise NoMethodError
        // naming the method that was called.
        if method_name == "method_missing" {
            let missing = match evaluated_args.first().view() {
                Some(View::Symbol(name)) => name.as_str().to_string(),
                Some(View::String(name)) => name.as_str().to_string(),
                Some(other) => other.to_string(),
                None => "method_missing".to_string(),
            };
            // A name written bare reached `method_missing`, and Ruby reports
            // it as a name that is neither a local nor a method. Only a
            // `method_missing` the name was handed to says so, through
            // `super` from the one before it, and one that `__send__`
            // reached from there was handed a call. `super_with` marked
            // this frame when the name was handed to it.
            let written_bare = self
                .bare_names_missing
                .last()
                .is_some_and(|(bare, depth)| *bare == missing && self.call_stack.len() == *depth);
            if written_bare && evaluated_args.len() == 1 {
                // Traced here, while `method_missing`'s own file is the one
                // running, so its frame names that file.
                let error = self.undefined_name_error(&missing, position);
                self.trace_error_leaving_frame(&error);
                return Err(error);
            }
            let wording = self.receiver_wording_for(&self_val, position);
            let refused_as = self
                .refused_names_missing
                .last()
                .filter(|(refused, depth, _)| {
                    *refused == missing && self.call_stack.len() == *depth
                })
                .map(|(_, _, word)| *word);
            let message = match refused_as {
                Some(word) => format!("{word} method '{missing}' called for {wording}"),
                None => format!("undefined method '{}' for {}", missing, wording),
            };
            let error = MetorexError::UncaughtException {
                exception: crate::vm::errors::no_method_error(
                    &message,
                    &missing,
                    &self_val,
                    evaluated_args.get(1..).unwrap_or(&[]),
                ),
                location: position_to_location(position),
                message,
            };
            self.trace_error_leaving_frame(&error);
            return Err(error);
        }
        // `super` from an `initialize` that nothing above defines
        // reaches Object's, which takes no arguments and does
        // nothing at all.
        if method_name == "initialize" {
            return self.super_initialize(&evaluated_args, position);
        }
        // A collection the program subclassed answers the methods of
        // the collection it is backed by, and those live in the
        // native table rather than in any method map above. Only an
        // instance is backed that way, and a class reaching its own
        // native method through here would find this same method
        // again.
        let backing = self.builtins().class_of(&self_val);
        if matches!(self_val.view(), View::Instance(_))
            && let Some(result) = self.call_native_method(
                backing.as_ref(),
                &self_val,
                method_name,
                &evaluated_args,
                position,
            )?
        {
            return Ok(result);
        }
        self.super_finds_nothing(&self_val, method_name, evaluated_args, position)
    }

    /// Nothing answers a `super`: a `method_missing` the program defined is
    /// asked, and without one Ruby reports a NoMethodError naming the method.
    fn super_finds_nothing(
        &mut self,
        self_val: &Object,
        method_name: &str,
        evaluated_args: Vec<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        if let Some((owner, missing)) = self.lookup_method(self_val, "method_missing")
            && !missing.is_undefined
        {
            let mut handed = vec![Object::symbol(method_name.to_string())];
            handed.extend(evaluated_args);
            return self.invoke_method(owner, missing, self_val.clone(), handed, position);
        }
        let receiver = match self_val.view() {
            View::Class(class) => format!("class {}", class.ruby_name()),
            View::Module(module) => format!("module {}", module.ruby_name()),
            _ => format!(
                "an instance of {}",
                self.builtins().class_of(self_val).name()
            ),
        };
        let message = format!("super: no superclass method '{method_name}' for {receiver}");
        Err(MetorexError::UncaughtException {
            exception: crate::vm::errors::no_method_error(
                &message,
                method_name,
                self_val,
                &evaluated_args,
            ),
            location: position_to_location(position),
            message,
        })
    }

    /// What a `super` written without arguments hands on: the running
    /// method's parameters as they stand now, so a value the body changed
    /// goes along changed and a default the call left out goes along too.
    pub(crate) fn implicit_super_arguments(
        &mut self,
        position: Position,
    ) -> Result<Vec<Object>, MetorexError> {
        // Inside a block the arguments are those of the method the block was
        // written in, whichever method is running the block.
        let in_block = self
            .call_stack
            .last()
            .is_some_and(|top| top.block_depth() > 0);
        let at = match (in_block, self.lexical_home_frame.flatten()) {
            (true, Some(home)) => self
                .running_methods
                .iter()
                .rposition(|running| running.frame == Some(home)),
            _ => None,
        };
        // A block run after the method it was written in returned finds that
        // method by the name its frame carries. Its parameters are locals
        // the block closed over.
        let outlived = if in_block && at.is_none() {
            self.method_a_block_was_written_in()
        } else {
            None
        };
        let at = if outlived.is_some() {
            None
        } else {
            at.or_else(|| self.running_methods.len().checked_sub(1))
        };
        let Some(method) = outlived.or_else(|| {
            at.and_then(|at| self.running_methods.get(at))
                .map(|running| Rc::clone(&running.method))
        }) else {
            return Ok(Vec::new());
        };
        let given = at
            .and_then(|at| self.running_methods.get(at))
            .map(|running| running.arguments.clone())
            .unwrap_or_default();
        // A method built from a block has a block's parameters, which Ruby
        // does not hand on for it.
        if method.lambda_body {
            return Err(crate::vm::errors::simple_exception(
                "RuntimeError",
                "implicit argument passing of super from method defined by define_method() is not supported. Specify all arguments explicitly.",
                position,
            ));
        }
        // A parameter that takes its argument apart has no one local holding
        // it, so the arguments go along as they were given.
        if method
            .parameters
            .iter()
            .any(|name| name.starts_with(crate::object::DESTRUCTURED_GROUP_PREFIX))
        {
            return Ok(given);
        }
        let mut handed = Vec::new();
        let mut tail_from_splat = false;
        for index in 0..method.parameters.len() {
            let local = crate::vm::param_binding::parameter_local(&method.parameters, index);
            let value = self.environment().get(&local);
            match (&method.signature.variadic_param, value) {
                (Some((at, _)), value) if *at == index => match value.view() {
                    Some(View::Array(items)) => {
                        tail_from_splat =
                            index + 1 == method.parameters.len() && !items.borrow().is_empty();
                        handed.extend(items.borrow().iter().cloned())
                    }
                    Some(other) => handed.push(other.to_object()),
                    None => {}
                },
                (_, value) => handed.push(value.unwrap_or(Object::Nil)),
            }
        }
        // The keyword rest goes first and the named keywords after it, the
        // order Ruby hands them on in.
        let mut keywords: crate::object::HashEntries = Default::default();
        if let Some(rest) = &method.signature.keyword_rest_parameter
            && let Some(View::Dict(held)) = self.environment().get(rest).view()
        {
            for (key, value) in held.borrow().iter() {
                if key != crate::vm::param_binding::KWARGS_MARKER {
                    keywords.insert(key.clone(), value.clone());
                }
            }
        }
        for (name, _) in &method.signature.keyword_parameters {
            let value = self.environment().get(name).unwrap_or(Object::Nil);
            keywords.insert(format!(":{name}").into(), value);
        }
        // A hash `ruby2_keywords` marked, last among what the rest parameter
        // gathered, goes on as the keywords it was gathered from.
        if keywords.is_empty()
            && tail_from_splat
            && let Some(View::Dict(entries)) = handed.last().view()
            && entries
                .borrow()
                .contains_key(crate::vm::native_methods::hash_methods::RUBY2_KEYWORDS_KEY)
        {
            keywords = entries
                .borrow()
                .iter()
                .filter(|(key, _)| {
                    key.as_str() != crate::vm::native_methods::hash_methods::RUBY2_KEYWORDS_KEY
                })
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            handed.pop();
        }
        if !keywords.is_empty() {
            keywords.shift_insert(
                0,
                crate::vm::param_binding::KWARGS_MARKER.into(),
                Object::Bool(true),
            );
            handed.push(Object::Dict(Rc::new(std::cell::RefCell::new(keywords))));
        }
        Ok(handed)
    }

    /// The method the running block was written in, found by the
    /// `Class#method` name its frame carries among the ancestors of self.
    fn method_a_block_was_written_in(&self) -> Option<Rc<crate::object::Method>> {
        let written_in = self.call_stack.last()?.written_in()?.to_string();
        let (class_name, method_name) = written_in.rsplit_once('#')?;
        let receiver = self.environment().get("self")?;
        let mut chain: Vec<Rc<Class>> = self
            .existing_singleton_class(&receiver)
            .into_iter()
            .collect();
        let receiver_class = match receiver.view() {
            View::Instance(instance) => Rc::clone(&instance.borrow().class),
            _ => self.builtins().class_of(&receiver),
        };
        chain.extend(walk_ancestors(&receiver_class));
        chain
            .iter()
            .find(|held| held.name() == class_name)
            .and_then(|held| held.find_own_method(method_name))
            .filter(|method| !method.is_undefined)
    }

    fn eval_super_on_builtin(
        &mut self,
        receiver: Object,
        class_name: &str,
        method_name: &str,
        call: SuperCall<'_>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        let SuperCall {
            arguments,
            block: super_block,
        } = call;
        let receiver_class = self
            .exception_class(&receiver)
            .unwrap_or_else(|| self.builtins().class_of(&receiver));
        let mut chain = Vec::new();
        if let Some(singleton) = self.existing_singleton_class(&receiver) {
            chain.push(singleton);
        }
        for ancestor in self.super_ancestors(&receiver_class) {
            if !chain.iter().any(|c| Rc::ptr_eq(c, &ancestor)) {
                chain.push(ancestor);
            }
        }
        let defining_class = self
            .running_owner()
            .filter(|owner| chain.iter().any(|c| Rc::ptr_eq(c, owner)))
            .or_else(|| chain.iter().find(|c| c.name() == class_name).cloned());

        let evaluated_args = self.super_arguments(arguments, &super_block, position)?;

        if let Some(defining_class) = &defining_class
            && let Some(index) = chain.iter().position(|c| Rc::ptr_eq(c, defining_class))
        {
            for ancestor in chain.iter().skip(index + 1) {
                // The value's own class answers natively ahead of the
                // modules it includes, as Range#include? stands ahead of
                // Enumerable's.
                if Rc::ptr_eq(ancestor, &receiver_class)
                    && ancestor.find_own_method(method_name).is_none_or(|own| {
                        own.body.is_empty() && own.provenance.c_function.is_none()
                    })
                {
                    let native_class = self.builtins().class_of(&receiver);
                    if let Some(result) = self.call_native_method(
                        &native_class,
                        &receiver,
                        method_name,
                        &evaluated_args,
                        position,
                    )? {
                        return Ok(result);
                    }
                }
                if let Some(method) = ancestor.find_own_method(method_name)
                    && (!method.body.is_empty() || method.provenance.c_function.is_some())
                {
                    return self.invoke_method(
                        Rc::clone(ancestor),
                        method,
                        receiver.clone(),
                        evaluated_args,
                        position,
                    );
                }
            }
        }

        // The native methods are reached through the record the value is
        // built from, which for an exception the interpreter raised is not
        // the class its name resolves to.
        let native_class = self.builtins().class_of(&receiver);
        if let Some(result) = self.call_native_method(
            &native_class,
            &receiver,
            method_name,
            &evaluated_args,
            position,
        )? {
            return Ok(result);
        }

        // An operator written in syntax rather than in a method table: the
        // core arithmetic lives in the binary-operator evaluator, so `super`
        // from an override of `+` reaches it there.
        if evaluated_args.len() == 1
            && let Some(op) = crate::vm::native_methods::binary_op_for_method_name(method_name)
        {
            return self.evaluate_binary_operation(
                &op,
                receiver.clone(),
                evaluated_args[0].clone(),
                position,
            );
        }

        if method_name == "initialize" {
            return self.super_initialize(&evaluated_args, position);
        }
        // Past the class's own natives are those every object has.
        if let Some(result) =
            self.call_object_method(&receiver, method_name, &evaluated_args, position)?
        {
            return Ok(result);
        }

        let message = format!(
            "super: no superclass method '{}' for an instance of {}",
            method_name,
            receiver_class.name()
        );
        Err(MetorexError::UncaughtException {
            exception: crate::vm::errors::no_method_error(
                &message,
                method_name,
                &receiver,
                &evaluated_args,
            ),
            location: position_to_location(position),
            message,
        })
    }

    /// What `super` from a constructor with nothing above it reaches. A
    /// String subclass takes the characters it was given, and everything else
    /// reaches Object's own, which takes no arguments at all.
    fn super_initialize(
        &mut self,
        arguments: &[Object],
        position: crate::lexer::Position,
    ) -> Result<Object, MetorexError> {
        let receiver = self.environment().get("self").unwrap_or(Object::Nil);
        if let View::Instance(instance) = receiver.view()
            && instance
                .borrow()
                .instance_vars
                .contains_key(crate::vm::native_methods::STRING_SUBCLASS_VAR)
        {
            let spelled = self.string_from_new_arguments(arguments, position)?;
            instance.borrow_mut().set_var(
                crate::vm::native_methods::STRING_SUBCLASS_VAR.to_string(),
                spelled,
            );
            return Ok(Object::Nil);
        }
        if matches!(receiver.view(), View::Exception(_)) {
            return self.exception_initialize(&receiver, arguments, position);
        }
        Self::object_initialize(arguments, position)
    }

    /// Exception#initialize, which a subclass's own `initialize` reaches
    /// through `super`. The argument it is handed is the message.
    pub(crate) fn exception_initialize(
        &mut self,
        receiver: &Object,
        arguments: &[Object],
        position: crate::lexer::Position,
    ) -> Result<Object, MetorexError> {
        let View::Exception(details) = receiver.view() else {
            return Ok(Object::Nil);
        };
        match arguments.first().view() {
            None => {}
            Some(View::Nil) => {
                let mut held = details.borrow_mut();
                held.message = String::new();
                held.message_given = false;
            }
            Some(given) => {
                let spelled = match self.coerce_name_argument(&given.to_object(), position) {
                    Ok(spelled) => spelled,
                    Err(_) if !matches!(given, View::String(_)) => {
                        let mut held = details.borrow_mut();
                        held.message = String::new();
                        held.message_given = true;
                        held.instance_vars
                            .insert(crate::vm::MESSAGE_OBJECT_KEY.into(), given.to_object());
                        return Ok(Object::Nil);
                    }
                    Err(error) => return Err(error),
                };
                let mut held = details.borrow_mut();
                held.message = spelled;
                held.message_given = true;
                if matches!(given, View::String(_)) {
                    held.instance_vars
                        .insert(crate::vm::MESSAGE_STRING_KEY.into(), given.to_object());
                }
            }
        }
        Ok(Object::Nil)
    }

    /// Object#initialize, which every `super` from a constructor with nothing
    /// above it reaches. It takes no arguments and answers nil.
    fn object_initialize(
        arguments: &[Object],
        position: crate::lexer::Position,
    ) -> Result<Object, MetorexError> {
        if arguments.is_empty() {
            return Ok(Object::Nil);
        }
        let message = format!(
            "wrong number of arguments (given {}, expected 0)",
            arguments.len()
        );
        Err(MetorexError::UncaughtException {
            exception: Object::exception("ArgumentError", message.clone()),
            location: position_to_location(position),
            message,
        })
    }
}

/// The ancestors of `class` in lookup order: its prepended modules, the class
/// itself, its included modules, then the same for each superclass.
/// The `def self.` method a superclass keeps on itself under `own_key`,
/// with that class, when `held` is the superclass's singleton class.
fn attached_class_method(
    held: &Rc<Class>,
    own_key: &str,
) -> Option<(Rc<Class>, Rc<crate::object::Method>)> {
    if !held.is_singleton_class() {
        return None;
    }
    match held.get_class_var("__attached__").view() {
        Some(View::Class(attached) | View::Module(attached)) => attached
            .find_own_method(own_key)
            .map(|method| (Rc::clone(attached), method)),
        _ => None,
    }
}

pub(crate) fn walk_ancestors(class: &Rc<Class>) -> Vec<Rc<Class>> {
    let mut out = Vec::new();
    // A prepended module sits ahead of the class, so `super` from it
    // reaches the class's own copy of the method.
    for prepended in class.prepend_chain() {
        for anc in walk_ancestors(&prepended) {
            if !out.iter().any(|c| Rc::ptr_eq(c, &anc)) {
                out.push(anc);
            }
        }
    }
    if !out.iter().any(|c| Rc::ptr_eq(c, class)) {
        out.push(Rc::clone(class));
    }
    for anc in class.linear_mixins().iter() {
        if !out.iter().any(|c| Rc::ptr_eq(c, anc)) {
            out.push(Rc::clone(anc));
        }
    }
    if let Some(sc) = class.superclass() {
        for anc in walk_ancestors(&sc) {
            if !out.iter().any(|c| Rc::ptr_eq(c, &anc)) {
                out.push(anc);
            }
        }
    }
    out
}

impl VirtualMachine {
    /// The ancestors `super` walks for a class. A builtin class descends
    /// from the interpreter's own record of Object, while what a program
    /// includes into Object lands on the Object in globals, so the chain
    /// goes on from that one.
    fn super_ancestors(&self, class: &Rc<Class>) -> Vec<Rc<Class>> {
        let mut ancestors = walk_ancestors(class);
        if let Some(View::Class(global_object)) = self.globals().get("Object").view()
            && let Some(at) = ancestors
                .iter()
                .position(|c| c.name() == "Object" && !Rc::ptr_eq(c, global_object))
        {
            ancestors.truncate(at);
            for ancestor in walk_ancestors(global_object) {
                if !ancestors.iter().any(|c| Rc::ptr_eq(c, &ancestor)) {
                    ancestors.push(ancestor);
                }
            }
        }
        ancestors
    }

    /// Whether `super` written in the running method would reach a method,
    /// which is what `defined?(super)` reports. A method an ancestor undefined
    /// is not reached.
    pub(crate) fn super_method_defined(&self) -> bool {
        // A block names the method it was written in, whichever method is
        // running it.
        let (frame, in_a_block) = match self.call_stack.last() {
            Some(top) if top.block_depth() > 0 => match top.written_in() {
                Some(written) => (written.to_string(), true),
                None => return false,
            },
            Some(top) => (top.name().to_string(), false),
            None => return false,
        };
        let Some(separator) = frame.rfind('#').into_iter().chain(frame.rfind('.')).max() else {
            return false;
        };
        let (class_name, method_name) = (&frame[..separator], &frame[separator + 1..]);
        match self.environment().get("self").view() {
            Some(View::Class(self_class) | View::Module(self_class)) => {
                let class_method_key = format!("__class__{}", method_name);
                // A method written in a module a class or its superclass
                // extended reaches the singleton ancestors past that module,
                // as `super` does.
                let running_owner = self
                    .running_owner()
                    .filter(|owner| !in_a_block && !owner.is_singleton_class());
                let mut holder = running_owner.as_ref().map(|_| Rc::clone(self_class));
                while let (Some(owner), Some(class)) = (&running_owner, holder.clone()) {
                    if let Some(singleton) = class.singleton_class_slot().clone() {
                        let chain = walk_ancestors(&singleton);
                        if let Some(at) = chain.iter().position(|held| Rc::ptr_eq(held, owner)) {
                            return chain
                                .iter()
                                .skip(at + 1)
                                .find_map(|held| {
                                    held.find_own_method(method_name).or_else(|| {
                                        attached_class_method(held, &class_method_key)
                                            .map(|(_, method)| method)
                                    })
                                })
                                .is_some_and(|method| !method.is_undefined);
                        }
                    }
                    holder = class.superclass();
                }
                let mut current = self_class.superclass();
                while let Some(class) = current {
                    let candidate = class
                        .singleton_class_slot()
                        .clone()
                        .and_then(|singleton| singleton.find_method(method_name))
                        .or_else(|| class.find_method(&class_method_key));
                    if let Some(method) = candidate {
                        return !method.is_undefined;
                    }
                    current = class.superclass();
                }
                false
            }
            Some(View::Instance(instance)) => {
                let borrowed = instance.borrow();
                let mut chain = Vec::new();
                if let Some(singleton) = borrowed.singleton_class() {
                    chain.push(singleton);
                }
                for ancestor in walk_ancestors(&borrowed.class) {
                    if !chain.iter().any(|held| Rc::ptr_eq(held, &ancestor)) {
                        chain.push(ancestor);
                    }
                }
                let running_owner = self
                    .running_owner()
                    .filter(|_| !in_a_block)
                    .filter(|owner| chain.iter().any(|held| Rc::ptr_eq(held, owner)));
                let placed = running_owner
                    .or_else(|| chain.iter().find(|held| held.name() == class_name).cloned());
                let start = match &placed {
                    Some(found) => chain
                        .iter()
                        .position(|held| Rc::ptr_eq(held, found))
                        .map_or(0, |at| at + 1),
                    None => 0,
                };
                chain
                    .iter()
                    .skip(start)
                    .find_map(|ancestor| ancestor.find_own_method(method_name))
                    .is_some_and(|method| !method.is_undefined)
            }
            _ => false,
        }
    }
}

/// What a `super` from an instance with no singleton class depends on: the
/// instance's class, the module the running method was defined in, and the
/// frame naming the method.
#[derive(PartialEq, Eq, Hash)]
struct SuperKey {
    class: usize,
    owner: usize,
    frame: Box<str>,
}

/// The method a `super` reached, or None when it reached the native
/// methods of the core class it was reached in, kept while no method table
/// or mixin chain has changed since.
struct SuperAnswer {
    class: std::rc::Weak<Class>,
    owner: Option<std::rc::Weak<Class>>,
    state: u64,
    reached_in: Rc<Class>,
    method: Option<Rc<crate::object::Method>>,
}

thread_local! {
    static SUPER_ANSWERS: std::cell::RefCell<std::collections::HashMap<SuperKey, SuperAnswer>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The class and method a `super` keyed by `key` reached before, while the
/// classes it was keyed by are the same ones and no method changed.
fn cached_super(
    key: &SuperKey,
    class: &Rc<Class>,
    owner: &Option<Rc<Class>>,
) -> Option<(Rc<Class>, Option<Rc<crate::object::Method>>)> {
    SUPER_ANSWERS.with(|answers| {
        let answers = answers.borrow();
        let answer = answers.get(key)?;
        let same_class =
            answer.class.upgrade().map(|held| Rc::as_ptr(&held)) == Some(Rc::as_ptr(class));
        let held_owner = answer.owner.as_ref().and_then(std::rc::Weak::upgrade);
        let same_owner = held_owner.as_ref().map(Rc::as_ptr) == owner.as_ref().map(Rc::as_ptr);
        (same_class && same_owner && answer.state == crate::class::method_state())
            .then(|| (Rc::clone(&answer.reached_in), answer.method.clone()))
    })
}

/// Keep what a `super` keyed by `key` reached.
fn remember_super(
    key: SuperKey,
    class: &Rc<Class>,
    owner: &Option<Rc<Class>>,
    reached_in: &Rc<Class>,
    method: Option<&Rc<crate::object::Method>>,
) {
    SUPER_ANSWERS.with(|answers| {
        answers.borrow_mut().insert(
            key,
            SuperAnswer {
                class: Rc::downgrade(class),
                owner: owner.as_ref().map(Rc::downgrade),
                state: crate::class::method_state(),
                reached_in: Rc::clone(reached_in),
                method: method.cloned(),
            },
        );
    });
}
