//! A block literal written on a call, handed to the method the call enters
//! before a `Block` is made of it. The `Block` is made the first time the
//! body reads its block other than through `block_given?`, with the stacks
//! the call pushed on set aside, so it is made as it would have been where
//! the call was written.

use std::rc::Rc;

use crate::bytecode::instruction::Instruction;
use crate::bytecode::unit::Unit;
use crate::class::Class;
use crate::error::MetorexError;
use crate::object::{BlockStatement, Method, Object};
use crate::vm::core::VirtualMachine;
use crate::vm::units::Compiled;

/// How deep each stack a call pushes on stood where the call was made, and
/// what the call replaces rather than pushes.
#[derive(Clone, Debug)]
pub(crate) struct CallerMark {
    entries: u32,
    calls: u32,
    running: u32,
    nestings: u32,
    class_variable_homes: u32,
    def_scopes: u32,
    refinements: u32,
    constant_homes: u32,
    file: Option<Rc<str>>,
    method_frame: Option<u64>,
    lexical_home: Option<Option<u64>>,
}

/// A block literal not made into a `Block` yet, and where the call it is
/// written on was made.
#[derive(Clone, Debug)]
pub(crate) struct UnmadeBlock {
    /// The unit the literal is written in. The run of that unit holds what
    /// it compiled to for as long as the call the literal is written on
    /// runs, and the literal is made or let go of before that call returns.
    unit: *const Unit,
    literal: usize,
    caller: CallerMark,
}

/// What a body handed a block literal unmade holds of it.
#[derive(Clone, Debug)]
pub(crate) enum HandedBlock {
    /// The literal, before the body has yielded to it.
    Unmade(UnmadeBlock),
    /// The block statement the first `yield` made of the literal, which
    /// each `yield` after it runs.
    Statement(BlockStatement),
}

/// A block literal set aside for the call after it, with the method the
/// call's site has cached for the receiver.
pub(crate) struct LiteralOnCall {
    pub(crate) block: UnmadeBlock,
    pub(crate) class: Rc<Class>,
    pub(crate) method: Rc<Method>,
}

/// What a `Block` made where a call was made sets aside of the stacks
/// above that call, kept between makings so setting aside allocates
/// nothing.
#[derive(Default)]
pub(crate) struct SetAside {
    entries: crate::environment::AsideEntries,
    calls: Vec<crate::vm::CallFrame>,
    running: Vec<crate::vm::core::RunningMethod>,
    nestings: Vec<crate::object::Nesting>,
    class_variable_homes: Vec<Option<Rc<Class>>>,
    def_scopes: Vec<Rc<Class>>,
    refinements: Vec<Vec<crate::vm::core::RefinementEntry>>,
    constant_homes: Vec<(usize, Option<Rc<Class>>)>,
}

/// The calls whose names reach the frame of the code calling them: they
/// read its locals, make its scope, or call any method by name.
const NAMES_REACHING_THE_FRAME: [&str; 13] = [
    "eval",
    "instance_eval",
    "instance_exec",
    "class_eval",
    "class_exec",
    "module_eval",
    "module_exec",
    "local_variables",
    "send",
    "__send__",
    "public_send",
    "method",
    "public_method",
];

/// Whether a body compiled to `unit` yields, and reads the block it was
/// called with only through `yield` and `block_given?`: it writes no block
/// of its own, opens no scope, defines nothing, calls no `super`, asks
/// nothing of `defined?`, and calls nothing that reaches its frame.
pub(crate) fn yields_only(unit: &Unit) -> bool {
    let mut yields = false;
    for instruction in &unit.instructions {
        match instruction {
            Instruction::FindBlock { .. } => yields = true,
            Instruction::MakeBlock { .. }
            | Instruction::PushScope
            | Instruction::Define { .. }
            | Instruction::CallSuper { .. }
            | Instruction::AttachSuperBlock { .. }
            | Instruction::IsDefined { .. }
            | Instruction::BodyStatement { .. }
            | Instruction::ModuleBlockStatement { .. }
            | Instruction::BeginBlockOnce { .. } => return false,
            _ => {}
        }
    }
    yields
        && unit
            .call_sites
            .iter()
            .map(|site| site.name.as_str())
            .chain(unit.names.iter().map(|name| name.text.as_str()))
            .all(|name| !NAMES_REACHING_THE_FRAME.contains(&name))
}

impl VirtualMachine {
    /// Where execution stands now, for a block literal made later to be
    /// made as it would be here.
    fn mark_caller(&self) -> CallerMark {
        CallerMark {
            entries: self.environment.entry_count() as u32,
            calls: self.call_stack.len() as u32,
            running: self.running_methods.len() as u32,
            nestings: self.method_nesting_stack.len() as u32,
            class_variable_homes: self.class_var_cref_stack.len() as u32,
            def_scopes: self.def_scope_stack.len() as u32,
            refinements: self.refinement_scopes.len() as u32,
            constant_homes: self.constant_homes.len() as u32,
            file: self.current_source_file.clone(),
            method_frame: self.current_method_frame,
            lexical_home: self.lexical_home_frame,
        }
    }

    /// The method the `Call` after the `MakeBlock` at `at` enters with the
    /// literal unmade: the one its site has cached for the receiver, when
    /// the call enters it plainly and its body reads its block only through
    /// `yield` and `block_given?`.
    fn unmade_on_call(
        &self,
        unit: &Unit,
        registers: &[Object],
        at: usize,
        to: usize,
    ) -> Option<(Rc<Class>, Rc<Method>)> {
        let Some(Instruction::Call { base, site }) = unit.instructions.get(at + 1) else {
            return None;
        };
        let site = &unit.call_sites[usize::from(*site)];
        let base = usize::from(*base);
        if !site.has_block
            || site.arguments_in_list
            || site.keywords.is_some()
            || site.sends_literal_name
            || matches!(site.receiver, crate::bytecode::unit::Receiver::Sent)
            || base + site.block_offset() != to
        {
            return None;
        }
        let receiver = &registers[base];
        let class = self.class_deciding_dispatch(receiver)?;
        let method = match site.cache.peek(&class) {
            Some(method) => method,
            None => {
                let method = own_method_reached(site, &class)?;
                self.note_native_miss_by_name(&method, receiver);
                method
            }
        };
        let arguments = &registers[base + 1..base + 1 + site.argument_count];
        let enters = self.enters_plainly(&method, receiver, arguments, None)
            && method.signature.block_parameter.is_none()
            && method
                .body_facts
                .yields_only(|| match &*self.compiled_method(&method) {
                    Compiled::Unit(unit) => yields_only(unit),
                    Compiled::Refused(_) => false,
                });
        enters.then_some((class, method))
    }

    /// Run the `MakeBlock` at `at`, which makes the block literal into the
    /// register `to`, or sets it aside unmade for the call after it, when
    /// that call enters a body that only yields to it.
    pub(crate) fn make_block_at(
        &mut self,
        unit: &Unit,
        registers: &mut [Object],
        at: usize,
        closure: Option<&crate::vm::block_reuse::ClosureCache>,
    ) -> Result<(), MetorexError> {
        let Instruction::MakeBlock { to, literal } = unit.instructions[at] else {
            unreachable!("a block is made for a MakeBlock instruction")
        };
        let (to, literal) = (usize::from(to), usize::from(literal));
        if let Some((class, method)) = self.unmade_on_call(unit, registers, at, to) {
            registers[to] = Object::Nil;
            self.literal_on_call = Some(LiteralOnCall {
                block: UnmadeBlock {
                    unit,
                    literal,
                    caller: self.mark_caller(),
                },
                class,
                method,
            });
            return Ok(());
        }
        registers[to] = self.evaluate_block_literal(
            &unit.blocks[literal],
            &unit.block_bodies[literal],
            closure,
        )?;
        Ok(())
    }

    /// Call the method `literal` was set aside for, on `receiver`, handing
    /// it the literal unmade. A `break` in the block, once made, returns
    /// from this call, as it does from a call a block is attached to.
    pub(crate) fn call_with_unmade_block(
        &mut self,
        receiver: Object,
        arguments: Vec<Object>,
        literal: LiteralOnCall,
        position: crate::lexer::Position,
    ) -> Result<Object, MetorexError> {
        let calling_frame = self.calling_frame();
        crate::vm::counters::count_literal_handed_unmade();
        self.handed_literal = Some(literal.block);
        let result = self.invoke_plain_method(
            literal.class,
            literal.method,
            receiver,
            arguments,
            None,
            position,
        );
        debug_assert!(
            self.handed_literal.is_none(),
            "a method a literal was set aside for enters plainly"
        );
        match result {
            Err(MetorexError::BlockBreak {
                value, home_frame, ..
            }) if home_frame == calling_frame => Ok(value),
            other => other,
        }
    }

    /// Run the block literal the body execution stands in was handed
    /// unmade with `arguments`, from the block statement the running
    /// method holds of it, made the first time as it would have been where
    /// the call was made.
    pub(crate) fn yield_to_handed_literal(
        &mut self,
        arguments: Vec<Object>,
        position: crate::lexer::Position,
    ) -> Result<Object, MetorexError> {
        let statement = match self.take_handed_block() {
            HandedBlock::Statement(statement) => statement,
            HandedBlock::Unmade(unmade) => self.statement_of_unmade(&unmade),
        };
        let answer = crate::vm::program::enter_nesting(position).and_then(|()| {
            let answer = self.execute_block_callable(&statement, arguments, position);
            crate::vm::program::leave_nesting();
            answer
        });
        self.environment
            .hold_handed_block(HandedBlock::Statement(statement));
        answer
    }

    /// The `Block` the body execution stands in was handed unmade, made
    /// now as it would have been where the call was made, which the body
    /// holds from here on. None when the body holds none unmade.
    pub(crate) fn make_unmade_block(&mut self) -> Result<Option<Object>, MetorexError> {
        if !self.environment.bare_block_unmade() {
            return Ok(None);
        }
        let statement = match self.take_handed_block() {
            HandedBlock::Statement(statement) => statement,
            HandedBlock::Unmade(unmade) => self.statement_of_unmade(&unmade),
        };
        let made = Object::Block(Rc::new(statement));
        crate::vm::counters::count_block_built();
        self.environment.hold_made_block(made.clone());
        Ok(Some(made))
    }

    /// What the body execution stands in holds of the literal it was
    /// handed unmade, taken out of its frame.
    fn take_handed_block(&mut self) -> HandedBlock {
        self.environment
            .take_handed_block()
            .expect("a body handed a literal unmade holds it in its frame")
    }

    /// The block statement `unmade` makes where the call it was written on
    /// was made, attached to that call while it runs.
    fn statement_of_unmade(&mut self, unmade: &UnmadeBlock) -> BlockStatement {
        // SAFETY: the unit the literal is written in is held by the run
        // making the call this body runs for, which has not returned.
        let unit = unsafe { &*unmade.unit };
        let statement = self.as_caller(&unmade.caller, |vm| {
            vm.block_statement_of_literal(
                &unit.blocks[unmade.literal],
                &unit.block_bodies[unmade.literal],
                None,
            )
        });
        statement.flags.attached_call_running.set(true);
        self.attached_block_flags.push(Rc::clone(&statement.flags));
        statement
    }

    /// Run `make` with every stack cut back to where `caller` marks and
    /// what calls replace put back as it was there, then restore them.
    fn as_caller<T>(&mut self, caller: &CallerMark, make: impl FnOnce(&mut Self) -> T) -> T {
        let mut aside = std::mem::take(&mut self.set_aside);
        self.environment
            .set_aside_above(caller.entries as usize, &mut aside.entries);
        aside
            .calls
            .extend(above(&mut self.call_stack, caller.calls as usize));
        aside
            .running
            .extend(above(&mut self.running_methods, caller.running as usize));
        aside.nestings.extend(above(
            &mut self.method_nesting_stack,
            caller.nestings as usize,
        ));
        aside.class_variable_homes.extend(above(
            &mut self.class_var_cref_stack,
            caller.class_variable_homes as usize,
        ));
        aside
            .def_scopes
            .extend(above(&mut self.def_scope_stack, caller.def_scopes as usize));
        aside.refinements.extend(above(
            &mut self.refinement_scopes,
            caller.refinements as usize,
        ));
        aside.constant_homes.extend(above(
            &mut self.constant_homes,
            caller.constant_homes as usize,
        ));
        let file = std::mem::replace(&mut self.current_source_file, caller.file.clone());
        let method_frame = std::mem::replace(&mut self.current_method_frame, caller.method_frame);
        let lexical_home = std::mem::replace(&mut self.lexical_home_frame, caller.lexical_home);
        let made = make(self);
        self.current_source_file = file;
        self.current_method_frame = method_frame;
        self.lexical_home_frame = lexical_home;
        self.environment.restore_aside(&mut aside.entries);
        self.call_stack.append(&mut aside.calls);
        self.running_methods.append(&mut aside.running);
        self.method_nesting_stack.append(&mut aside.nestings);
        self.class_var_cref_stack
            .append(&mut aside.class_variable_homes);
        self.def_scope_stack.append(&mut aside.def_scopes);
        self.refinement_scopes.append(&mut aside.refinements);
        self.constant_homes.append(&mut aside.constant_homes);
        self.set_aside = aside;
        made
    }
}

/// The method a call at `site` on an instance of `class` reaches, when
/// `class` defines it itself and the call may reach it as written, kept in
/// the site's cache as the lookup a call makes would keep it.
fn own_method_reached(
    site: &crate::bytecode::unit::CallSite,
    class: &Rc<Class>,
) -> Option<Rc<Method>> {
    let name = site.name.as_str();
    let method = class.find_own_method(name)?;
    let written_as_self = !matches!(site.receiver, crate::bytecode::unit::Receiver::Other);
    let callable = written_as_self
        || class.has_public_override(name)
        || !(class.is_method_private(name) || class.is_method_protected(name));
    let reached = !method.is_undefined
        && callable
        && class
            .find_method(name)
            .is_some_and(|found| Rc::ptr_eq(&found, &method));
    if !reached {
        return None;
    }
    site.cache.store(class, &method);
    Some(method)
}

/// The part of `stack` above its first `count`, taken off it.
fn above<T>(stack: &mut Vec<T>, count: usize) -> std::vec::Drain<'_, T> {
    let from = count.min(stack.len());
    stack.drain(from..)
}
