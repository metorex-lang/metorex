//! Running a compiled unit: one loop dispatching each instruction by
//! `match`, over a register file the unit's size. An instruction that needs
//! the interpreter, to call a method, read a constant, or raise, calls a
//! `VirtualMachine` function.

use crate::ast::{BinaryOp, Expression, Statement, UnaryOp};
use crate::bytecode::instruction::{
    BINARY_OPERATORS, Instruction, Operand, RANGE_EXCLUSIVE, RANGE_LITERAL_ENDS,
};
use crate::bytecode::unit::{
    CallSite, Definition, HandlerKind, HashEntry, HashShape, KeywordArguments, OpenAtHandler,
    Piece, Receiver, StartKind, StatementStart, Target, Unit,
};
use crate::error::MetorexError;
use crate::lexer::Position;
use crate::object::shape::SlotCache;
use crate::object::{Object, View};
use crate::vm::errors::loop_control_error;
use crate::vm::eval::{CallRoute, SuperArguments};
use crate::vm::expression::{HashLiteral, Interpolation, WrittenPair};
use crate::vm::method_lookup::WrittenReceiver;
use crate::vm::program::ArgumentList;
use crate::vm::statement::{PreparedTarget, ReceiverTarget};
use crate::vm::{ControlFlow, VirtualMachine};
use std::cell::RefCell;
use std::rc::Rc;

/// A call on `self` whose method a lookup was found to reach.
pub(crate) struct KnownCall {
    pub(crate) receiver: Object,
    pub(crate) class: Rc<crate::class::Class>,
    pub(crate) method: Rc<crate::object::Method>,
}

/// The operands an `Extend` supplies the high bits of.
#[derive(Default, Clone, Copy)]
struct Extension {
    high: usize,
    wide: usize,
}

impl Extension {
    fn register(self, operand: u8) -> usize {
        self.high * 256 + usize::from(operand)
    }

    fn index(self, operand: u16) -> usize {
        (self.wide << 16) | usize::from(operand)
    }
}

/// Where the loop goes after an instruction.
pub(crate) enum Next {
    Step,
    JumpTo(usize),
    Finish(ControlFlow),
}

/// One run of a unit: what it runs, the registers and state it runs over,
/// and the high operand bits an `Extend` left for the next instruction.
pub(crate) struct UnitRun<'a> {
    unit: &'a Unit,
    state: &'a mut RunState,
    registers: &'a mut [Object],
    base: OpenAtHandler,
    extension: Extension,
}

impl<'a> UnitRun<'a> {
    /// Where the registers start, which machine code reads and writes
    /// through.
    pub(crate) fn registers_pointer(&mut self) -> *mut Object {
        self.registers.as_mut_ptr()
    }

    /// Where the cells of the unit's locals start, which machine code reads
    /// through.
    pub(crate) fn cells_pointer(&self) -> *const usize {
        self.state.cells.as_ptr().cast()
    }

    pub(crate) fn unit(&self) -> &'a Unit {
        self.unit
    }

    pub(crate) fn register(&self, register: usize) -> Object {
        self.registers[register].clone()
    }

    pub(crate) fn set_register(&mut self, register: usize, value: Object) {
        self.registers[register] = value;
    }
}

/// How many emptied register lists the machine keeps for the next units it
/// runs.
const SPARE_REGISTER_LISTS: usize = 64;

/// What one run of a unit keeps besides its registers.
#[derive(Default)]
pub(crate) struct RunState {
    /// The cells the unit's locals are held in, shared with the scope the
    /// unit runs in, so `binding`, `local_variables`, and `eval` read and
    /// write them too. A slot holds its cell from the unit's first write of
    /// the local on.
    cells: Vec<Option<Rc<RefCell<Object>>>>,
    /// For each local, one more than the scope depth an `Unhoist` of it
    /// last ran at, or 0 before one runs. A local stops being hoisted the
    /// first time, so another at that depth has nothing to do.
    unhoisted: Vec<usize>,
    /// The argument lists being gathered, the innermost call's last.
    arguments: Vec<ArgumentList>,
    /// The errors handlers keep while a `rescue` or an `ensure` deals with
    /// them, by slot.
    errors: Vec<Option<MetorexError>>,
    /// The routes decided for calls whose arguments are being evaluated,
    /// the innermost call's last, each with whether the call was written
    /// with no receiver.
    routes: Vec<(CallRoute, bool)>,
}

impl VirtualMachine {
    /// Run `unit`, answering what its `Return` hands back. A `break`,
    /// `next`, or `redo` that ends the unit is refused, as at the top level.
    pub fn run_unit(&mut self, unit: &Unit) -> Result<Object, MetorexError> {
        match self.run_unit_flow(unit)? {
            ControlFlow::Value(value) => Ok(value),
            ControlFlow::Break { position, .. } => Err(loop_control_error("break", position)),
            ControlFlow::Continue { position, .. } => Err(loop_control_error("next", position)),
            ControlFlow::Redo { position } => Err(loop_control_error("redo", position)),
            _ => Ok(Object::Nil),
        }
    }

    /// Run `unit`, answering how it ended: with the value its `Return`
    /// hands back, or with a `break`, `next`, or `redo` written outside any
    /// loop of the unit, which the body the unit is decides what to do
    /// with.
    pub(crate) fn run_unit_flow(&mut self, unit: &Unit) -> Result<ControlFlow, MetorexError> {
        let mut state = self.spare_run_states.pop().unwrap_or_default();
        state.cells.resize(unit.locals.len(), None);
        state.unhoisted.resize(unit.locals.len(), 0);
        state.errors.resize_with(unit.error_slots, || None);
        let ran = self.run_unit_flow_with(unit, &mut state);
        state.cells.clear();
        state.unhoisted.clear();
        state.arguments.clear();
        state.routes.clear();
        state.errors.clear();
        if self.spare_run_states.len() < SPARE_REGISTER_LISTS {
            self.spare_run_states.push(state);
        }
        ran
    }

    /// Run a block body compiled to `unit`, as `run_unit_flow` does, with
    /// each local it assigns that the block closed over held in its slot
    /// from the start, and each other local it assigns reserved in the
    /// scope first. A parameter the body reads as a local is held in its
    /// slot from the start too.
    pub(crate) fn run_block_unit_flow(
        &mut self,
        unit: &Unit,
        kept_places: &crate::vm::units::ClosedOverPlaces,
    ) -> Result<ControlFlow, MetorexError> {
        let mut state = self.spare_run_states.pop().unwrap_or_default();
        state.cells.resize(unit.locals.len(), None);
        state.unhoisted.resize(unit.locals.len(), 0);
        state.errors.resize_with(unit.error_slots, || None);
        let depth = self.environment().current_depth() + 1;
        let assigned = unit.parameter_slots_from.unwrap_or(unit.locals.len());
        if assigned > 0 {
            let kept = kept_places.borrow().clone();
            let seeded = |places: &[Option<u32>], state: &mut RunState| {
                self.environment().closed_over_cells(places, |slot, cell| {
                    state.cells[slot] = Some(cell);
                    state.unhoisted[slot] = depth;
                })
            };
            let seeded_with = kept.and_then(|(identity, places)| {
                (seeded(&places, &mut state) == Some(identity)).then_some(())
            });
            if seeded_with.is_none() {
                state.cells[..assigned].fill(None);
                state.unhoisted[..assigned].fill(0);
                let found = self
                    .environment()
                    .closed_over_places(unit.locals[..assigned].iter().map(|local| &*local.text));
                if let Some((_, places)) = &found {
                    seeded(places, &mut state);
                }
                *kept_places.borrow_mut() = found;
            }
            for (slot, local) in unit.locals[..assigned].iter().enumerate() {
                if state.cells[slot].is_none()
                    && self
                        .environment()
                        .assignment_introduces_a_local(&local.text)
                {
                    self.environment_mut().hoist(&local.text);
                }
            }
        }
        for (slot, local) in unit.locals.iter().enumerate().skip(assigned) {
            state.cells[slot] = self.environment().bound_cell(&local.text);
        }
        let ran = self.run_unit_flow_with(unit, &mut state);
        state.cells.clear();
        state.unhoisted.clear();
        state.arguments.clear();
        state.routes.clear();
        state.errors.clear();
        if self.spare_run_states.len() < SPARE_REGISTER_LISTS {
            self.spare_run_states.push(state);
        }
        ran
    }

    /// Run the body of a method entered plainly, compiled to `unit`, as
    /// `run_unit_flow` does, with the run state, the registers, and the
    /// statement mark a continuation jumps back to taken once for the call.
    /// A parameter whose local the unit holds in a register is read from
    /// `arguments` when it is positional there, and from the method's frame
    /// otherwise.
    pub(crate) fn run_method_unit(
        &mut self,
        unit: &Unit,
        arguments: &[Object],
    ) -> Result<ControlFlow, MetorexError> {
        let mut state = self.spare_run_states.pop().unwrap_or_default();
        state.cells.resize(unit.locals.len(), None);
        state.unhoisted.resize(unit.locals.len(), 0);
        state.errors.resize_with(unit.error_slots, || None);
        let mut registers = self.spare_registers.pop().unwrap_or_default();
        registers.resize(unit.register_count, Object::Nil);
        if let Some(locals) = &unit.local_registers {
            for &(slot, parameter) in &locals.parameters {
                registers[locals.first + slot] = match arguments.get(parameter) {
                    Some(argument) => argument.clone(),
                    None => self.local_from_frame(unit, slot),
                };
            }
            let held = crate::scope::HeldRegisters {
                first: registers[locals.first..].as_ptr(),
                count: unit.locals.len(),
            };
            self.environment_mut().hold_registers(Some(held));
        }
        let serial = self.push_statement_mark();
        let scopes = self.environment().current_depth();
        let loops = self.running_block_breaks.len();
        let mut start = 0;
        let ran = loop {
            let ran = self.run_unit_in(unit, &mut state, start, &mut registers);
            while self.environment().current_depth() > scopes {
                self.environment_mut().pop_scope();
            }
            self.running_block_breaks.truncate(loops);
            match crate::vm::native_functions::resumed_at(serial, &ran) {
                Some(statement) => {
                    start = unit.statement_at(statement).unwrap_or(0);
                    registers[..unit.temporary_count()].fill(Object::Nil);
                }
                None => break ran,
            }
        };
        self.pop_statement_mark(serial);
        if let Some(locals) = &unit.local_registers {
            self.environment_mut().hold_registers(None);
            // A trace switched on in the body reads the method's locals
            // through `binding` as it returns.
            if !self.tracepoints.is_empty() {
                for (slot, value) in registers[locals.first..].iter().enumerate() {
                    let _ = self.assign_by_place(unit, slot, value.clone());
                }
            }
        }
        registers.clear();
        if self.spare_registers.len() < SPARE_REGISTER_LISTS {
            self.spare_registers.push(registers);
        }
        state.cells.clear();
        state.unhoisted.clear();
        state.arguments.clear();
        state.routes.clear();
        state.errors.clear();
        if self.spare_run_states.len() < SPARE_REGISTER_LISTS {
            self.spare_run_states.push(state);
        }
        ran
    }

    /// `run_unit_flow` with the state the run keeps.
    fn run_unit_flow_with(
        &mut self,
        unit: &Unit,
        state: &mut RunState,
    ) -> Result<ControlFlow, MetorexError> {
        // A continuation taken in the unit runs it again from the statement
        // its `callcc` was written in.
        self.run_restartable(|vm, statement| {
            // The first run starts ahead of the first statement, where the
            // unit's `BEGIN` bodies are.
            let at = match statement {
                0 => 0,
                _ => unit.statement_at(statement).unwrap_or(0),
            };
            // A loop or a `case` arm the run leaves early, by an error or a
            // jump, leaves what it opened for the run to close.
            let scopes = vm.environment().current_depth();
            let loops = vm.running_block_breaks.len();
            let ran = vm.run_unit_from(unit, state, at);
            while vm.environment().current_depth() > scopes {
                vm.environment_mut().pop_scope();
            }
            vm.running_block_breaks.truncate(loops);
            ran
        })
    }

    fn run_unit_from(
        &mut self,
        unit: &Unit,
        state: &mut RunState,
        start: usize,
    ) -> Result<ControlFlow, MetorexError> {
        let mut registers = self.spare_registers.pop().unwrap_or_default();
        registers.resize(unit.register_count, Object::Nil);
        let ran = self.run_unit_in(unit, state, start, &mut registers);
        registers.clear();
        if self.spare_registers.len() < SPARE_REGISTER_LISTS {
            self.spare_registers.push(registers);
        }
        ran
    }

    fn run_unit_in(
        &mut self,
        unit: &Unit,
        state: &mut RunState,
        start: usize,
        registers: &mut [Object],
    ) -> Result<ControlFlow, MetorexError> {
        // What the run had open as it began, which a handler goes back to
        // with what was open where its instructions begin added.
        let base = OpenAtHandler {
            lists: state.arguments.len(),
            routes: state.routes.len(),
            scopes: self.environment().current_depth(),
            loops: self.running_block_breaks.len(),
        };
        let mut run = UnitRun {
            unit,
            state,
            registers,
            base,
            extension: Extension::default(),
        };
        let observing = crate::vm::jit::observing(unit);
        let mut at = start;
        let mut code = crate::vm::jit::code_for(self, unit);
        loop {
            if let Some(compiled) = code.take() {
                match crate::vm::jit::run(self, &compiled, &mut run, at) {
                    crate::vm::jit::Ran::Finished(ended) => return ended,
                    crate::vm::jit::Ran::Deoptimized(resume) => at = resume,
                }
            }
            match self.step(&mut run, at, observing)? {
                Next::Step => at += 1,
                Next::JumpTo(target) => {
                    // A loop going back counts as a run of its unit, so a
                    // loop in a unit run once is compiled too, and goes on
                    // in machine code from where it goes back to.
                    if observing && target <= at {
                        code = crate::vm::jit::code_for(self, unit);
                    }
                    at = target;
                }
                Next::Finish(flow) => return Ok(flow),
            }
        }
    }

    /// Run the instruction at `at`, with the statement it starts, if any,
    /// and the handler that takes an error it raises. When `observing`, an
    /// arithmetic instruction's operands are recorded for the JIT.
    #[inline(always)]
    pub(crate) fn step(
        &mut self,
        run: &mut UnitRun,
        at: usize,
        observing: bool,
    ) -> Result<Next, MetorexError> {
        let unit = run.unit;
        let instruction = unit.instructions[at];
        let position = unit.positions.at(at);
        if crate::vm::counters::enabled() {
            crate::vm::counters::count_instruction(instruction.name());
        }
        if let Instruction::Extend { high, wide } = instruction {
            run.extension = Extension {
                high: usize::from(high),
                wide: usize::from(wide),
            };
            return Ok(Next::Step);
        }
        let extension = std::mem::take(&mut run.extension);
        if observing {
            crate::vm::jit::observe(unit, at, instruction, run.registers, extension.high);
        }
        if matches!(instruction, Instruction::MakeBlock { .. })
            && unit.statement_starts[at].is_none()
        {
            let made = self
                .make_block_at(unit, run.registers, at, None)
                .map(|()| Next::Step);
            return self.settle_instruction(run, at, made);
        }
        let ran = match unit.statement_starts[at] {
            Some(statement) => self
                .begin_unit_statement(&mut run.registers[..unit.temporary_count()], statement)
                .and_then(|()| {
                    self.execute_instruction(
                        unit,
                        run.registers,
                        run.state,
                        instruction,
                        extension,
                        position,
                    )
                }),
            None => self.execute_instruction(
                unit,
                run.registers,
                run.state,
                instruction,
                extension,
                position,
            ),
        };
        self.settle_instruction(run, at, ran)
    }

    /// What starting the statement whose first instruction is about to run
    /// does before that instruction.
    #[inline(always)]
    fn begin_unit_statement(
        &mut self,
        temporaries: &mut [Object],
        statement: StatementStart,
    ) -> Result<(), MetorexError> {
        // No temporary lives from one statement to the next, and one left
        // holding a value would keep it from being freed. `temporaries`
        // ends ahead of the registers holding locals.
        for register in temporaries.iter_mut().skip(statement.live as usize) {
            *register = Object::Nil;
        }
        if let Some(index) = statement.index {
            self.mark_statement(index as usize);
        }
        self.start_statement(statement)
    }

    /// Where the run goes after the instruction at `at` ran, handing an
    /// error it raised to the handler that takes it.
    #[inline(always)]
    pub(crate) fn settle_instruction(
        &mut self,
        run: &mut UnitRun,
        at: usize,
        ran: Result<Next, MetorexError>,
    ) -> Result<Next, MetorexError> {
        match ran {
            Err(error) => {
                let unit = run.unit;
                if let Some(spot) = unit.error_spots.get(at) {
                    self.note_compiled_error_spot(&error, &spot, unit.error_spots.name_of(&spot));
                }
                match self.handle_error(unit, at, error, run.registers, run.state, run.base)? {
                    Some(target) => Ok(Next::JumpTo(target)),
                    None => unreachable!("an error no handler took is answered above"),
                }
            }
            other => other,
        }
    }

    /// Start the statement that the instruction at `at` starts, for
    /// machine code that runs the instruction itself afterwards.
    #[inline(always)]
    pub(crate) fn step_statement(
        &mut self,
        run: &mut UnitRun,
        at: usize,
    ) -> Result<Next, MetorexError> {
        let statement = run.unit.statement_starts[at]
            .expect("machine code starts a statement only where one starts");
        let ran = self
            .begin_unit_statement(&mut run.registers[..run.unit.temporary_count()], statement)
            .map(|()| Next::Step);
        self.settle_instruction(run, at, ran)
    }

    /// Run the instruction at `at` without the statement it starts, which
    /// machine code has started already. It never follows an `Extend`.
    #[inline(always)]
    pub(crate) fn step_instruction(
        &mut self,
        run: &mut UnitRun,
        at: usize,
    ) -> Result<Next, MetorexError> {
        let unit = run.unit;
        let ran = self.execute_instruction(
            unit,
            run.registers,
            run.state,
            unit.instructions[at],
            Extension::default(),
            unit.positions.at(at),
        );
        self.settle_instruction(run, at, ran)
    }

    /// Run the `GetLocal` at `at`, reading its cell when the run holds one.
    #[inline(always)]
    pub(crate) fn step_get_local(
        &mut self,
        run: &mut UnitRun,
        at: usize,
    ) -> Result<Next, MetorexError> {
        if let Instruction::GetLocal { to, slot } = run.unit.instructions[at]
            && let Some(cell) = &run.state.cells[usize::from(slot)]
        {
            run.registers[usize::from(to)] = cell.borrow().clone();
            return Ok(Next::Step);
        }
        self.step_instruction(run, at)
    }

    /// Run the `SetLocal` at `at`, writing its cell when the run holds one.
    #[inline(always)]
    pub(crate) fn step_set_local(
        &mut self,
        run: &mut UnitRun,
        at: usize,
    ) -> Result<Next, MetorexError> {
        if let Instruction::SetLocal { from, slot } = run.unit.instructions[at]
            && let Some(cell) = &run.state.cells[usize::from(slot)]
        {
            let value = run.registers[usize::from(from)].clone();
            *cell.borrow_mut() = value;
            return Ok(Next::Step);
        }
        self.step_instruction(run, at)
    }

    /// Run the `Unhoist` at `at`.
    #[inline(always)]
    pub(crate) fn step_unhoist(
        &mut self,
        run: &mut UnitRun,
        at: usize,
    ) -> Result<Next, MetorexError> {
        if let Instruction::Unhoist { slot } = run.unit.instructions[at] {
            self.unhoist_local(run.unit, run.state, usize::from(slot));
            return Ok(Next::Step);
        }
        self.step_instruction(run, at)
    }

    /// The cell of the parameter the local in `slot` stands for, when it
    /// is one and holds a plain value. A Method or a native function held
    /// under the name may be called when named bare, which reading the
    /// name decides.
    fn parameter_cell(&self, unit: &Unit, slot: usize) -> Option<Rc<RefCell<Object>>> {
        if unit.parameter_slots_from.is_none_or(|from| slot < from) {
            return None;
        }
        let by_place = unit.frame_layout.as_ref().and_then(|layout| {
            self.environment()
                .frame_cell(layout, layout.place_for_slot(slot)?)
        });
        let cell = match by_place {
            Some(cell) => cell,
            None => self.environment().get_ref(&unit.locals[slot].text)?,
        };
        let plain = !matches!(
            cell.borrow().view(),
            View::NativeFunction(_) | View::Method(_)
        );
        plain.then_some(cell)
    }

    /// The value the method frame `unit` runs in holds for the local in
    /// `slot`, or nil when it holds none.
    fn local_from_frame(&self, unit: &Unit, slot: usize) -> Object {
        let by_place = unit.frame_layout.as_ref().and_then(|layout| {
            self.environment()
                .frame_cell(layout, layout.place_for_slot(slot)?)
        });
        by_place
            .or_else(|| self.environment().get_ref(&unit.locals[slot].text))
            .map_or(Object::Nil, |cell| cell.borrow().clone())
    }

    /// Write `value` to the local in `slot` through the method scope that
    /// holds `unit`'s locals by place, answering the local's cell, or the
    /// value back when no scope holds them.
    fn assign_by_place(
        &mut self,
        unit: &Unit,
        slot: usize,
        value: Object,
    ) -> Result<Rc<RefCell<Object>>, Object> {
        let Some(layout) = &unit.frame_layout else {
            return Err(value);
        };
        let Some(place) = layout.place_for_slot(slot) else {
            return Err(value);
        };
        self.environment_mut()
            .assign_frame_local(layout, place, value)
    }

    /// Unhoist the local in `slot` through the scope execution stands in
    /// when it holds `unit`'s locals by place, answering whether it does.
    fn unhoist_by_place(&mut self, unit: &Unit, slot: usize) -> bool {
        let Some(layout) = &unit.frame_layout else {
            return false;
        };
        let Some(place) = layout.place_for_slot(slot) else {
            return false;
        };
        self.environment_mut().unhoist_frame_local(layout, place)
    }

    /// Say that the assignment of the local in `slot` has begun, unless
    /// this run already said so at the scope depth it stands at.
    #[inline(always)]
    fn unhoist_local(&mut self, unit: &Unit, state: &mut RunState, slot: usize) {
        let depth = self.environment().current_depth() + 1;
        if state.unhoisted[slot] != depth {
            state.unhoisted[slot] = depth;
            if !self.unhoist_by_place(unit, slot) {
                self.environment_mut().unhoist(&unit.locals[slot].text);
            }
        }
    }

    /// Run the `GetIdentifier` at `at`.
    #[inline(always)]
    pub(crate) fn step_get_identifier(
        &mut self,
        run: &mut UnitRun,
        at: usize,
    ) -> Result<Next, MetorexError> {
        if let Instruction::GetIdentifier { to, name } = run.unit.instructions[at] {
            let held = &run.unit.names[usize::from(name)];
            self.reading_before_assignment = held.read_before_assignment;
            let ran = self
                .read_identifier(&held.text, run.unit.positions.at(at))
                .map(|value| {
                    run.registers[usize::from(to)] = value;
                    Next::Step
                });
            return self.settle_instruction(run, at, ran);
        }
        self.step_instruction(run, at)
    }

    /// Run the `GetConstant` at `at`, from its cache while that answers.
    pub(crate) fn step_read_constant(
        &mut self,
        run: &mut UnitRun,
        at: usize,
    ) -> Result<Next, MetorexError> {
        let (to, name) = run.unit.instructions[at]
            .constant_read()
            .expect("a constant is read only at a GetConstant");
        let held = &run.unit.names[usize::from(name)].text;
        let cache = &run.unit.constant_caches[usize::from(name)];
        let read = match self.constant_kept(held, cache) {
            Some(value) => Ok(value),
            None => self.look_up_constant(held, cache, run.unit.positions.at(at)),
        };
        let ran = read.map(|value| {
            run.registers[usize::from(to)] = value;
            Next::Step
        });
        self.settle_instruction(run, at, ran)
    }

    /// Run the `CallResolved` at `at`.
    #[inline(always)]
    pub(crate) fn step_call_resolved(
        &mut self,
        run: &mut UnitRun,
        at: usize,
    ) -> Result<Next, MetorexError> {
        if let Instruction::CallResolved { base, site } = run.unit.instructions[at] {
            let ran = self
                .call_resolved(
                    run.unit,
                    run.registers,
                    run.state,
                    usize::from(base),
                    usize::from(site),
                    run.unit.positions.at(at),
                    None,
                )
                .map(|()| Next::Step);
            return self.settle_instruction(run, at, ran);
        }
        self.step_instruction(run, at)
    }

    /// Run the `MakeBlock` at `at`, taking what `closure` keeps for the
    /// scopes open here.
    pub(crate) fn step_make_block(
        &mut self,
        run: &mut UnitRun,
        at: usize,
        closure: &crate::vm::block_reuse::ClosureCache,
    ) -> Result<Next, MetorexError> {
        if !matches!(run.unit.instructions[at], Instruction::MakeBlock { .. }) {
            return self.step_instruction(run, at);
        }
        let made = self
            .make_block_at(run.unit, run.registers, at, Some(closure))
            .map(|()| Next::Step);
        self.settle_instruction(run, at, made)
    }

    /// Run the `CallResolved` at `at`, calling the method `reached` answers
    /// for the call's name when the route decided is a call on `self`: the
    /// receiver, its class, and the method a lookup there reaches.
    pub(crate) fn step_call_resolved_reaching(
        &mut self,
        run: &mut UnitRun,
        at: usize,
        reached: impl FnOnce(&Self, &str) -> Option<KnownCall>,
    ) -> Result<Next, MetorexError> {
        let Instruction::CallResolved { base, site } = run.unit.instructions[at] else {
            return self.step_instruction(run, at);
        };
        let position = run.unit.positions.at(at);
        let known = match run.state.routes.last() {
            Some((CallRoute::OnSelf, _)) => {
                reached(self, &run.unit.call_sites[usize::from(site)].name)
            }
            _ => None,
        };
        if known.is_none() {
            return self.step_call_resolved(run, at);
        }
        let ran = self
            .call_resolved(
                run.unit,
                run.registers,
                run.state,
                usize::from(base),
                usize::from(site),
                position,
                known,
            )
            .map(|()| Next::Step);
        self.settle_instruction(run, at, ran)
    }

    /// Run the `ResolveCall` at `at`, deciding a call on `self` without
    /// `resolve_bare_call` when `on_self` says its site makes one.
    #[inline(always)]
    pub(crate) fn step_resolve_call_deciding(
        &mut self,
        run: &mut UnitRun,
        at: usize,
        on_self: impl FnOnce(&Self, &CallSite) -> bool,
    ) -> Result<Next, MetorexError> {
        if let Instruction::ResolveCall { site } = run.unit.instructions[at]
            && on_self(self, &run.unit.call_sites[usize::from(site)])
        {
            run.state.routes.push((CallRoute::OnSelf, true));
            return Ok(Next::Step);
        }
        self.step_instruction(run, at)
    }

    /// Run the `CallResolved` at `at`, whose `ResolveCall` machine code
    /// left out, deciding its route here: a call of the method `reached`
    /// answers when `on_self` says the site makes a call on `self`, or
    /// otherwise the call the route decided now stands for.
    pub(crate) fn step_call_deciding_route(
        &mut self,
        run: &mut UnitRun,
        at: usize,
        on_self: impl FnOnce(&Self, &CallSite) -> bool,
        reached: impl FnOnce(&Self, &str) -> Option<KnownCall>,
    ) -> Result<Next, MetorexError> {
        let unit = run.unit;
        let (base, site) = unit.instructions[at]
            .resolved_call()
            .expect("a call deciding its own route is a CallResolved");
        let site = &unit.call_sites[usize::from(site)];
        let position = unit.positions.at(at);
        if !on_self(self, site) {
            let resolve_at = (0..at)
                .rev()
                .find(|&before| {
                    matches!(unit.instructions[before], Instruction::ResolveCall { .. })
                })
                .expect("a CallResolved follows its ResolveCall");
            let decided = self.step_instruction(run, resolve_at)?;
            debug_assert!(
                matches!(decided, Next::Step),
                "deciding a bare call's route raises nothing"
            );
            return self.step_call_resolved(run, at);
        }
        let Some(known) = reached(self, &site.name) else {
            run.state.routes.push((CallRoute::OnSelf, true));
            return self.step_call_resolved(run, at);
        };
        let base = usize::from(base);
        let ran = self
            .call_known_on_self(run, site, base, position, known)
            .map(|value| {
                run.registers[base] = value;
                Next::Step
            });
        self.settle_instruction(run, at, ran)
    }

    /// Make the call `site` writes with its arguments after register
    /// `base`, of `known` on `self`, entering the method plainly when the
    /// call can.
    fn call_known_on_self(
        &mut self,
        run: &mut UnitRun,
        site: &CallSite,
        base: usize,
        position: Position,
        known: KnownCall,
    ) -> Result<Object, MetorexError> {
        let KnownCall {
            receiver,
            class,
            method,
        } = known;
        let pending =
            std::mem::replace(&mut self.program_call_pending, !self.tracepoints.is_empty());
        let result = self
            .resolved_call_inputs(
                run.unit,
                site,
                base,
                run.registers,
                run.state,
                position,
                Some(&method),
            )
            .and_then(|(passed, arguments, block)| {
                debug_assert!(
                    block.is_none(),
                    "a call deciding its own route passes no block"
                );
                self.refuse_moved_receiver(&receiver, position)
                    .and_then(|()| {
                        self.invoke_kept_method(
                            class, method, receiver, arguments, passed, position,
                        )
                    })
            });
        self.program_call_pending = pending;
        self.note_failed_call(&result, &site.name, true, position);
        result
    }

    /// What a `CallResolved` of `site` passes, with its arguments after
    /// register `base`: how it hands its keywords to `method`, the method
    /// a call on `self` reaches when one was found, its arguments, and its
    /// block.
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::type_complexity)]
    fn resolved_call_inputs(
        &mut self,
        unit: &Unit,
        site: &CallSite,
        base: usize,
        registers: &[Object],
        state: &mut RunState,
        position: Position,
        method: Option<&Rc<crate::object::Method>>,
    ) -> Result<
        (
            Option<crate::vm::param_binding::PassedKeywords>,
            Vec<Object>,
            Option<Object>,
        ),
        MetorexError,
    > {
        let passed = match (method, &site.keywords) {
            (Some(method), Some(keywords)) => keywords_passed_to(keywords, method),
            _ => None,
        };
        let (arguments, block) = match (&passed, &site.keywords) {
            (Some(_), Some(keywords)) => {
                keyword_value_inputs(unit, site, keywords, base, registers)
            }
            _ => self.call_inputs(unit, site, base, registers, state, position)?,
        };
        Ok((passed, arguments, block))
    }

    /// Make the call the route last decided stands for, with the arguments
    /// from register `base` on, and write its answer to `base`. A `known`
    /// call is made in place of the route, which decided a call on `self`.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn call_resolved(
        &mut self,
        unit: &Unit,
        registers: &mut [Object],
        state: &mut RunState,
        base: usize,
        site: usize,
        position: Position,
        known: Option<KnownCall>,
    ) -> Result<(), MetorexError> {
        let site = &unit.call_sites[site];
        let (route, bare) = state.routes.pop().expect("a call route was decided");
        let (passed, arguments, block) = self.resolved_call_inputs(
            unit,
            site,
            base,
            registers,
            state,
            position,
            known.as_ref().map(|call| &call.method),
        )?;
        crate::vm::program::enter_nesting(position)?;
        let attached = self.attached_block_flags.len();
        let pending =
            std::mem::replace(&mut self.program_call_pending, !self.tracepoints.is_empty());
        let result = match known {
            Some(KnownCall {
                receiver,
                class,
                method,
            }) => self.call_with_block_reaching(receiver, block, position, |vm, receiver| {
                vm.invoke_method_passing(class, method, receiver, arguments, passed, position)
            }),
            None => self.run_call_route(
                route,
                &site.name,
                arguments,
                block,
                position,
                Some(&site.cache),
            ),
        };
        self.program_call_pending = pending;
        self.release_attached_blocks(attached);
        crate::vm::program::leave_nesting();
        if bare {
            self.note_failed_call(&result, &site.name, true, position);
        }
        registers[base] = result?;
        Ok(())
    }

    /// Run the `Checkpoint` at `at`.
    #[inline(always)]
    pub(crate) fn step_checkpoint(
        &mut self,
        run: &mut UnitRun,
        at: usize,
    ) -> Result<Next, MetorexError> {
        let ran = self
            .pass_checkpoint(run.unit.positions.at(at))
            .map(|()| Next::Step);
        self.settle_instruction(run, at, ran)
    }

    fn execute_instruction(
        &mut self,
        unit: &Unit,
        registers: &mut [Object],
        state: &mut RunState,
        instruction: Instruction,
        extension: Extension,
        position: Position,
    ) -> Result<Next, MetorexError> {
        let register = |operand: u8| extension.register(operand);
        let index = |operand: u16| extension.index(operand);
        let read = |registers: &[Object], operand: u8| match Operand::read(operand, extension.high)
        {
            Operand::Register(at) => registers[at].clone(),
            Operand::Constant(at) => unit.constants[at].clone(),
        };
        match instruction {
            Instruction::Extend { .. } => {}
            Instruction::Move { to, from } => {
                registers[register(to)] = registers[register(from)].clone();
            }
            Instruction::LoadConstant { to, constant } => {
                registers[register(to)] = unit.constants[index(constant)].clone();
            }
            Instruction::LoadInteger { to, value } => {
                registers[register(to)] = Object::Int(i64::from(value));
            }
            Instruction::LoadNil { to } => registers[register(to)] = Object::Nil,
            Instruction::LoadTrue { to } => registers[register(to)] = Object::Bool(true),
            Instruction::LoadFalse { to } => registers[register(to)] = Object::Bool(false),
            Instruction::LoadSelf { to } => registers[register(to)] = self.current_self(),
            Instruction::LoadSymbol { to, name } => {
                let cache = &unit.symbol_caches[index(name)];
                let kept = cache
                    .borrow()
                    .as_ref()
                    .filter(|(encoding, _)| *encoding == self.current_source_encoding)
                    .map(|(_, symbol)| symbol.clone());
                registers[register(to)] = match kept {
                    Some(symbol) => symbol,
                    None => {
                        let made = self.evaluate_symbol_literal(&unit.names[index(name)].text);
                        *cache.borrow_mut() =
                            Some((self.current_source_encoding.clone(), made.clone()));
                        made
                    }
                };
            }
            Instruction::NewString { to, text } => {
                let text = &unit.names[index(text)].text;
                registers[register(to)] = self.evaluate_string_literal(text, position);
            }
            Instruction::LoadFrozenString { to, text } => {
                let cache = &unit.frozen_string_caches[index(text)];
                let kept = cache
                    .borrow()
                    .as_ref()
                    .filter(|(encoding, _)| *encoding == self.current_source_encoding)
                    .map(|(_, shared)| shared.clone());
                registers[register(to)] = match kept {
                    Some(shared) => shared,
                    None => {
                        let written =
                            self.evaluate_string_literal(&unit.names[index(text)].text, position);
                        let shared = match written.view() {
                            View::String(held) => self.deduped_string(held),
                            _ => written,
                        };
                        *cache.borrow_mut() =
                            Some((self.current_source_encoding.clone(), shared.clone()));
                        shared
                    }
                };
            }
            Instruction::LoadRegex { to, pattern } => {
                let regex = &unit.regexes[index(pattern)];
                registers[register(to)] =
                    Object::Regex(Rc::new(regex.pattern.clone()), Rc::new(regex.flags.clone()));
            }
            Instruction::LoadFile { to } => registers[register(to)] = self.magic_file(),
            Instruction::LoadDirectory { to } => registers[register(to)] = self.magic_dir(),
            Instruction::Add { to, left, right }
            | Instruction::Subtract { to, left, right }
            | Instruction::Multiply { to, left, right }
            | Instruction::Divide { to, left, right }
            | Instruction::Modulo { to, left, right }
            | Instruction::Equal { to, left, right }
            | Instruction::NotEqual { to, left, right }
            | Instruction::Less { to, left, right }
            | Instruction::LessEqual { to, left, right }
            | Instruction::Greater { to, left, right }
            | Instruction::GreaterEqual { to, left, right } => {
                let left = read(registers, left);
                let right = read(registers, right);
                let operator = binary_operator(instruction);
                registers[register(to)] = if self.tracepoints.is_empty() {
                    match self.specialized_operation(&instruction, &left, &right) {
                        Some(value) => value,
                        None => self.operate_on_values(&operator, left, right, &position)?,
                    }
                } else {
                    self.traced_operator(&operator, left, right, position)?
                };
            }
            Instruction::BinaryOperator { to, first, op } => {
                let first = register(first);
                let operator = &BINARY_OPERATORS[usize::from(op)];
                let (left, right) = (registers[first].clone(), registers[first + 1].clone());
                registers[register(to)] = if self.tracepoints.is_empty() {
                    self.operate_on_values(operator, left, right, &position)?
                } else {
                    self.traced_operator(operator, left, right, position)?
                };
            }
            Instruction::Negate { to, from } => {
                let value = registers[register(from)].clone();
                registers[register(to)] = if self.tracepoints.is_empty() || position.prelude {
                    self.apply_unary_operator(&UnaryOp::Minus, value, position)?
                } else {
                    self.traced_unary_operator(&value.clone(), "-@", position, |vm| {
                        vm.apply_unary_operator(&UnaryOp::Minus, value, position)
                    })?
                };
            }
            Instruction::Positive { to, from } => {
                let value = registers[register(from)].clone();
                registers[register(to)] = if self.tracepoints.is_empty() || position.prelude {
                    self.apply_unary_operator(&UnaryOp::Plus, value, position)?
                } else {
                    self.traced_unary_operator(&value.clone(), "+@", position, |vm| {
                        vm.apply_unary_operator(&UnaryOp::Plus, value, position)
                    })?
                };
            }
            Instruction::Not { to, from } => {
                let value = registers[register(from)].clone();
                registers[register(to)] = if self.tracepoints.is_empty() || position.prelude {
                    self.apply_unary_operator(&UnaryOp::Not, value, position)?
                } else {
                    self.traced_unary_operator(&value.clone(), "!", position, |vm| {
                        vm.apply_unary_operator(&UnaryOp::Not, value, position)
                    })?
                };
            }
            Instruction::Jump { target } => return Ok(Next::JumpTo(index(target))),
            Instruction::JumpIfTrue { test, target } => {
                if registers[register(test)].view().is_truthy() {
                    return Ok(Next::JumpTo(index(target)));
                }
            }
            Instruction::JumpIfFalse { test, target } => {
                if !registers[register(test)].view().is_truthy() {
                    return Ok(Next::JumpTo(index(target)));
                }
            }
            Instruction::JumpIfNil { test, target } => {
                if registers[register(test)].is_nil() {
                    return Ok(Next::JumpTo(index(target)));
                }
            }
            Instruction::Call { base, site } => {
                let site = &unit.call_sites[index(site)];
                let base = register(base);
                if self.literal_on_call.is_none()
                    && let Some(answer) = self.kept_respond_to_at(site, &registers[base..])
                {
                    registers[base] = answer;
                    return Ok(Next::Step);
                }
                let receiver = registers[base].clone();
                let (arguments, block) =
                    self.call_inputs(unit, site, base, registers, state, position)?;
                registers[base] = match site.receiver {
                    Receiver::Sent => {
                        self.send_to_object(receiver, &site.name, arguments, position)?
                    }
                    _ => self.call_from_unit(receiver, site, arguments, block, position)?,
                };
            }
            Instruction::StartArguments => state.arguments.push(ArgumentList::default()),
            Instruction::PushArgument { from } => {
                let value = registers[register(from)].clone();
                open_list(state).push(value);
            }
            Instruction::SplatArgument { from } => {
                let value = registers[register(from)].clone();
                open_list(state).splat(self, value, position)?;
            }
            Instruction::KeywordSplatArgument { from } => {
                let value = registers[register(from)].clone();
                open_list(state).keyword_splat(self, value, position)?;
            }
            Instruction::BlockArgument { from } => {
                let value = registers[register(from)].clone();
                open_list(state).block_argument(self, value, position)?;
            }
            Instruction::ArgumentsToArray { to } => {
                let list = state.arguments.pop().expect("an argument list was begun");
                registers[register(to)] = Object::array(list.finish());
            }
            Instruction::ResolveCall { site } => {
                let site = &unit.call_sites[index(site)];
                let route = self.resolve_bare_call(site, position)?;
                state.routes.push((route, true));
            }
            Instruction::ResolveScopedCall { namespace, site } => {
                let site = &unit.call_sites[index(site)];
                let owner = registers[register(namespace)].clone();
                let route = if matches!(
                    self.lookup_method(&owner, &site.name),
                    Some((_, found)) if !found.is_undefined
                ) {
                    CallRoute::OnReceiver {
                        receiver: owner,
                        written: written_receiver(site.receiver),
                    }
                } else {
                    match self.read_scope_resolution(owner, &site.name, position) {
                        Ok(value) => CallRoute::Callable(value),
                        Err(error) => CallRoute::Failed(error),
                    }
                };
                state.routes.push((route, false));
            }
            Instruction::CallResolved { base, site } => {
                self.call_resolved(
                    unit,
                    registers,
                    state,
                    register(base),
                    index(site),
                    position,
                    None,
                )?;
            }
            Instruction::IsNativeName { to, name } => {
                let name = &unit.names[index(name)].text;
                let native = self
                    .environment()
                    .get(name)
                    .is_some_and(|held| matches!(held.view(), View::NativeFunction(_)));
                registers[register(to)] = Object::Bool(native);
            }
            Instruction::CallNativeName { base, site } => {
                let site = &unit.call_sites[index(site)];
                let base = register(base);
                let (arguments, _) =
                    self.call_inputs(unit, site, base, registers, state, position)?;
                let native =
                    self.environment()
                        .get(&site.name)
                        .and_then(|held| match held.view() {
                            View::NativeFunction(native) => Some(native.to_string()),
                            _ => None,
                        });
                let Some(native) = native else {
                    return Err(MetorexError::runtime_error(
                        format!("{} is no longer a Kernel function", site.name),
                        crate::vm::utils::position_to_location(position),
                    ));
                };
                let receiver = (!self.tracepoints.is_empty())
                    .then(|| self.environment().get("self").unwrap_or(Object::Nil));
                let traced = match &receiver {
                    Some(receiver) => {
                        self.program_call_pending = true;
                        self.begin_native_trace(receiver, &site.name, position)?
                    }
                    None => false,
                };
                // What the function calls of the core library itself fires no
                // events, as a C function's calls do not.
                let before = self.native_calls_running;
                self.native_calls_running = before + 1;
                let answered =
                    self.call_native_function(&native, vec![Object::array(arguments)], position);
                self.native_calls_running = before;
                if let Some(receiver) = &receiver {
                    let reported = answered.as_ref().map(|value| Some(value.clone()));
                    let reported = reported.map_err(Clone::clone);
                    self.end_native_trace(traced, receiver, &site.name, &reported, position)?;
                }
                registers[base] = answered?;
            }
            Instruction::SafeNavigation { test, target } => {
                let missing = registers[register(test)].is_nil();
                self.coverage_branch(position, usize::from(missing));
                if missing {
                    return Ok(Next::JumpTo(index(target)));
                }
            }
            Instruction::MakeBlock { to, literal } => {
                registers[register(to)] = self.evaluate_block_literal(
                    &unit.blocks[index(literal)],
                    &unit.block_bodies[index(literal)],
                    None,
                )?;
            }
            Instruction::SplatInto { array, from } => {
                let spread = self.splat_elements(registers[register(from)].clone(), position)?;
                if let View::Array(elements) = registers[register(array)].view() {
                    elements.borrow_mut().extend(spread);
                }
            }
            Instruction::IndexSpread {
                to,
                collection,
                subscripts,
            } => {
                let collection = registers[register(collection)].clone();
                let subscripts = match registers[register(subscripts)].view() {
                    View::Array(elements) => elements.borrow().to_vec(),
                    _ => Vec::new(),
                };
                registers[register(to)] =
                    self.send_to_object(collection, "[]", subscripts, position)?;
            }
            Instruction::MatchPattern {
                register: held,
                pattern,
            } => {
                let (pattern, refuses) = &unit.patterns[index(pattern)];
                let value = registers[register(held)].clone();
                registers[register(held)] =
                    self.test_pattern(value, pattern, *refuses, position)?;
            }
            Instruction::DeclareLocal { slot } => {
                let name = &unit.locals[index(slot)].text;
                if self.environment().get(name).is_none() {
                    self.environment_mut().define(name.clone(), Object::Nil);
                } else {
                    // A `for` loop names what its body binds so the scope
                    // holding the loop still reads it afterwards, which
                    // means the block the loop runs closes over the name.
                    self.environment_mut().unhoist(name);
                }
            }
            Instruction::Unhoist { slot } => self.unhoist_local(unit, state, index(slot)),
            Instruction::GetLocal { to, slot } => {
                let slot = index(slot);
                registers[register(to)] = match &state.cells[slot] {
                    Some(cell) => cell.borrow().clone(),
                    None => match self.parameter_cell(unit, slot) {
                        Some(cell) => {
                            let value = cell.borrow().clone();
                            state.cells[slot] = Some(cell);
                            value
                        }
                        None => self.read_identifier(&unit.locals[slot].text, position)?,
                    },
                };
            }
            Instruction::SetLocal { from, slot } => {
                let slot = index(slot);
                let value = registers[register(from)].clone();
                match &state.cells[slot] {
                    Some(cell) => *cell.borrow_mut() = value,
                    None => {
                        let value = match self.assign_by_place(unit, slot, value) {
                            Ok(cell) => {
                                state.cells[slot] = Some(cell);
                                return Ok(Next::Step);
                            }
                            Err(value) => value,
                        };
                        let name = &unit.locals[slot].text;
                        if crate::class::names_a_constant(name) {
                            let target = Expression::Identifier {
                                name: name.clone(),
                                position,
                            };
                            self.assign_value(&target, value)?;
                        } else {
                            self.store_local(name, value);
                        }
                        state.cells[slot] = self.environment().get_ref(name);
                    }
                }
            }
            Instruction::GetIdentifier { to, name } => {
                let held = &unit.names[index(name)];
                self.reading_before_assignment = held.read_before_assignment;
                registers[register(to)] = self.read_identifier(&held.text, position)?;
            }
            Instruction::GetInstanceVariable { to, name } => {
                let at = index(name);
                let name = &unit.names[at].text;
                registers[register(to)] = match self.read_slot(name, &unit.slot_caches[at]) {
                    Some(value) => value,
                    None => self.read_instance_variable(name),
                };
            }
            Instruction::SetInstanceVariable { from, name } => {
                let at = index(name);
                let value = registers[register(from)].clone();
                if let Some(value) =
                    self.write_slot(&unit.names[at].text, &unit.slot_caches[at], value)
                {
                    let name = unit.names[at].text.clone();
                    let target = Expression::InstanceVariable { name, position };
                    self.assign_value(&target, value)?;
                }
            }
            Instruction::GetConstant { to, name } => {
                let at = index(name);
                registers[register(to)] = self.read_constant_through(
                    &unit.names[at].text,
                    &unit.constant_caches[at],
                    position,
                )?;
            }
            Instruction::SetConstant { from, name } => {
                let name = unit.names[index(name)].text.clone();
                let target = Expression::Identifier { name, position };
                self.assign_value(&target, registers[register(from)].clone())?;
            }
            Instruction::GetTopLevelConstant { to, name } => {
                let name = &unit.names[index(name)].text;
                registers[register(to)] = self.read_top_level_constant(name, position)?;
            }
            Instruction::GetScopedConstant { namespace, name } => {
                let at = index(name);
                let held = registers[register(namespace)].clone();
                registers[register(namespace)] = self.read_scope_resolution_through(
                    held,
                    &unit.names[at].text,
                    &unit.scoped_constant_caches[at],
                    position,
                )?;
            }
            Instruction::GetClassVariable { to, name } => {
                let name = &unit.names[index(name)].text;
                registers[register(to)] = self.eval_class_var_read(name, position)?;
            }
            Instruction::SetClassVariable { from, name } => {
                let name = unit.names[index(name)].text.clone();
                let target = Expression::ClassVariable { name, position };
                self.assign_value(&target, registers[register(from)].clone())?;
            }
            Instruction::GetGlobal { to, name } => {
                let name = &unit.names[index(name)].text;
                registers[register(to)] = self.read_global_variable(name, position)?;
            }
            Instruction::SetGlobal { from, name } => {
                let name = &unit.names[index(name)].text;
                self.write_global_variable(name, registers[register(from)].clone(), position)?;
            }
            Instruction::NewArray { to, first, count } => {
                let first = register(first);
                let elements = registers[first..first + usize::from(count)].to_vec();
                let made = Object::array(elements);
                self.record_allocation(&made, position);
                registers[register(to)] = made;
            }
            Instruction::DuplicateArray { to, constant } => {
                let elements = match unit.constants[index(constant)].view() {
                    View::Array(held) => held.borrow().to_vec(),
                    _ => Vec::new(),
                };
                let made = Object::array(elements);
                self.record_allocation(&made, position);
                registers[register(to)] = made;
            }
            Instruction::AppendArray {
                array,
                first,
                count,
            } => {
                let first = register(first);
                if let View::Array(elements) = registers[register(array)].view() {
                    elements
                        .borrow_mut()
                        .extend_from_slice(&registers[first..first + usize::from(count)]);
                }
            }
            Instruction::AddToHash { hash, shape } => {
                let literal = HashLiteral::resume(&registers[register(hash)]);
                registers[register(hash)] =
                    self.build_hash(literal, &unit.hashes[index(shape)], registers)?;
            }
            Instruction::NewHash { to, shape } => {
                let made = self.build_hash(
                    HashLiteral::default(),
                    &unit.hashes[index(shape)],
                    registers,
                )?;
                self.record_allocation(&made, position);
                registers[register(to)] = made;
            }
            Instruction::NewRange { to, first, flags } => {
                let first = register(first);
                registers[register(to)] = self.build_range(
                    registers[first].clone(),
                    registers[first + 1].clone(),
                    flags & RANGE_EXCLUSIVE != 0,
                    flags & RANGE_LITERAL_ENDS != 0,
                    position,
                )?;
            }
            Instruction::ToText { to, from } => {
                let text = self.interpolated_text(&registers[register(from)], position)?;
                registers[register(to)] = Object::string(text);
            }
            Instruction::Interpolate { to, shape } => {
                let mut interpolation = Interpolation::default();
                for piece in &unit.interpolations[index(shape)] {
                    match piece {
                        Piece::Text(text) => interpolation.push_text(text),
                        Piece::Value {
                            register: held,
                            position: at,
                        } => {
                            let written = match registers[held + 1].view() {
                                View::String(text) => text.as_str().to_string(),
                                other => other.to_string(),
                            };
                            interpolation.push_value(&registers[*held], &written, *at)?;
                        }
                    }
                }
                registers[register(to)] = interpolation.finish(self);
            }
            Instruction::Index {
                to,
                collection,
                key,
            } => {
                let collection = registers[register(collection)].clone();
                let key = registers[register(key)].clone();
                registers[register(to)] = if self.tracepoints.is_empty() || position.prelude {
                    self.index_value(collection, key, position)?
                } else {
                    self.traced_native_operation(&collection.clone(), "[]", position, |vm| {
                        vm.index_value(collection, key, position)
                    })?
                };
            }
            Instruction::StoreTarget { from, target } => {
                let target = prepared(&unit.targets[index(target)], registers);
                self.store_prepared(&target, registers[register(from)].clone())?;
            }
            Instruction::ReadTarget { to, target } => {
                let shape = &unit.targets[index(target)];
                let or_assigning = matches!(
                    shape,
                    Target::ScopedConstant {
                        or_assigning: true,
                        ..
                    }
                );
                let PreparedTarget::Receiver(on_receiver) = prepared(shape, registers) else {
                    unreachable!("an operator assignment reads only a target on a receiver");
                };
                registers[register(to)] = self.read_on_receiver(&on_receiver, or_assigning)?;
            }
            Instruction::AssignMultiple { from, shape } => {
                let shape = &unit.multiple_assignments[index(shape)];
                let value = registers[register(from)].clone();
                let source = if shape.lone_value {
                    self.block_argument_spread(&value, shape.position)?
                        .unwrap_or_else(|| vec![value.clone()])
                } else {
                    match value.view() {
                        View::Array(elements) => elements.borrow().to_vec(),
                        _ => vec![value.clone()],
                    }
                };
                let targets: Vec<PreparedTarget> = shape
                    .targets
                    .iter()
                    .map(|target| prepared(target, registers))
                    .collect();
                self.spread_into_prepared(&targets, &source)?;
            }
            Instruction::IsDefined { to, expression } => {
                registers[register(to)] = self.eval_defined(&unit.defined[index(expression)])?;
            }
            Instruction::Raise { from } => {
                let raised = registers[register(from)].clone();
                self.raise_exception(vec![raised], position)?;
            }
            Instruction::Return { from } => {
                return Ok(Next::Finish(ControlFlow::Value(
                    registers[register(from)].clone(),
                )));
            }
            Instruction::ExitBreak { from } => {
                return Ok(Next::Finish(ControlFlow::Break {
                    value: registers[register(from)].clone(),
                    position,
                }));
            }
            Instruction::ExitNext { from } => {
                return Ok(Next::Finish(ControlFlow::Continue {
                    value: registers[register(from)].clone(),
                    position,
                }));
            }
            Instruction::ExitRedo => return Ok(Next::Finish(ControlFlow::Redo { position })),
            Instruction::ExitRetry => return Ok(Next::Finish(ControlFlow::Retry { position })),
            Instruction::BreakCheck { from } => {
                let value = registers[register(from)].clone();
                let location = crate::vm::utils::position_to_location(position);
                if let error @ MetorexError::UncaughtException { .. } =
                    self.break_signal(value, location)
                {
                    return Err(error);
                }
            }
            Instruction::SaveCurrentException { to } => {
                registers[register(to)] = self.globals().get("!").unwrap_or(Object::Nil);
            }
            Instruction::RestoreCurrentException { from } => {
                self.restore_current_exception(registers[register(from)].clone());
            }
            Instruction::RescueMatches {
                register: held,
                clause,
            } => {
                let held = register(held);
                let clause = &unit.rescue_clauses[index(clause)].clause;
                let count = clause.splatted_types.len();
                let spreads = registers[held + 2..held + 2 + count].to_vec();
                let exception = registers[held].clone();
                let takes =
                    self.rescue_clause_takes(clause, spreads, &exception, clause.position)?;
                registers[held + 1] = Object::Bool(takes);
            }
            Instruction::EnterRescue { from, clause } => {
                let shape = &unit.rescue_clauses[index(clause)];
                let exception = registers[register(from)].clone();
                self.enter_rescue(&shape.clause, exception, shape.expression_form)?;
            }
            Instruction::Reraise { slot } => {
                return Err(state.errors[index(slot)]
                    .take()
                    .expect("a handler kept the error"));
            }
            Instruction::RaiseStatement { from, written } => {
                let value = (written != 0).then(|| registers[register(from)].clone());
                let exception = self.statement_raise(value, position)?;
                return Err(MetorexError::UncaughtException {
                    message: crate::vm::utils::format_exception(&exception),
                    exception,
                    location: crate::vm::utils::position_to_location(position),
                });
            }
            Instruction::ExitReturn { from, written } => {
                if written != 0 {
                    self.warn_top_level_return_value(position);
                }
                return Ok(Next::Finish(ControlFlow::Return {
                    value: registers[register(from)].clone(),
                    position,
                }));
            }
            // A missing block is reported once the arguments are evaluated,
            // by CallBlock.
            // A literal the body was handed unmade stays unmade here, and
            // CallBlock runs it from what the running method holds of it.
            Instruction::FindBlock { to } => {
                registers[register(to)] = if self.environment.bare_block_unmade() {
                    Object::Nil
                } else {
                    self.block_to_yield(position).unwrap_or(Object::Nil)
                };
            }
            Instruction::CallBlock { base, site } => {
                let site = &unit.call_sites[index(site)];
                let base = register(base);
                let (arguments, _) =
                    self.call_inputs(unit, site, base, registers, state, position)?;
                let View::Block(block) = registers[base].view() else {
                    if self.environment.bare_block_unmade() {
                        registers[base] = self.yield_to_handed_literal(arguments, position)?;
                        return Ok(Next::Step);
                    }
                    return Err(self
                        .block_to_yield(position)
                        .expect_err("FindBlock found no block"));
                };
                let block = Rc::clone(block);
                crate::vm::program::enter_nesting(position)?;
                let answer = block.call(self, arguments, position);
                crate::vm::program::leave_nesting();
                registers[base] = answer?;
            }
            Instruction::PushScope => self.environment_mut().push_scope(),
            Instruction::BeginBlockOnce { to } => {
                // A program read one line at a time runs the same unit once
                // per line, and the body belongs to the unit rather than to
                // each pass over it.
                let site = (
                    self.current_source_file
                        .as_deref()
                        .map(str::to_string)
                        .unwrap_or_default(),
                    position.line,
                    position.column,
                );
                registers[register(to)] = Object::Bool(self.opened_blocks.insert(site));
            }
            Instruction::BodyStatement { to, statement } => {
                let body = self.running_body();
                let statement = &unit.body_statements[index(statement)];
                let mut last_value = registers[register(to)].clone();
                if body.module {
                    self.module_body_statement(&body.class, statement, &mut last_value)?;
                } else {
                    self.class_body_statement(
                        &body.class,
                        statement,
                        body.position,
                        &mut last_value,
                    )?;
                }
                registers[register(to)] = last_value;
            }
            Instruction::BodyConstant { from, name } => {
                let body = self.running_body();
                let name = &unit.names[index(name)].text;
                let value = registers[register(from)].clone();
                if body.module {
                    self.module_body_constant(&body.class, name, value, position)?;
                } else if self
                    .constant_home()
                    .is_some_and(|home| Rc::ptr_eq(&home, &body.class))
                {
                    self.class_body_constant(&body.class, name, value, position)?;
                } else {
                    // A block run as the body keeps its constants where the
                    // block was written, which the plain assignment handles.
                    let target = Expression::Identifier {
                        name: name.clone(),
                        position,
                    };
                    self.assign_value(&target, value)?;
                }
            }
            Instruction::BodyAttributes { to, names, kind } => {
                let body = self.running_body();
                let method = ["attr_reader", "attr_writer", "attr_accessor"][usize::from(kind)];
                let values = match registers[register(names)].view() {
                    View::Array(held) => held.borrow().to_vec(),
                    _ => Vec::new(),
                };
                if let Some(answer) =
                    self.class_body_attributes(&body.class, method, values, position)?
                {
                    registers[register(to)] = answer;
                }
            }
            Instruction::BodyInstanceVariable { from, name } => {
                let body = self.running_body();
                let name = &unit.names[index(name)].text;
                crate::vm::class_execution::class_body_instance_variable(
                    &body.class,
                    name,
                    registers[register(from)].clone(),
                );
            }
            Instruction::BodyClassVariable { from, name } => {
                let name = unit.names[index(name)].text.clone();
                let target = Expression::ClassVariable { name, position };
                self.assign_value(&target, registers[register(from)].clone())?;
            }
            Instruction::BodyAliasMethod { first } => {
                let body = self.running_body();
                let first = register(first);
                let (new_value, old_value) =
                    (registers[first].clone(), registers[first + 1].clone());
                self.class_body_alias_method(&body.class, &new_value, &old_value, position)?;
            }
            Instruction::BodyDefineMethod { to, block, count } => {
                let body = self.running_body();
                let block = register(block);
                let arguments = registers[block + 1..block + 1 + usize::from(count)].to_vec();
                let made = registers[block].clone();
                if let View::Block(held) = made.view() {
                    held.flags.attached_call_running.set(true);
                    self.attached_block_flags.push(Rc::clone(&held.flags));
                }
                registers[register(to)] =
                    self.class_body_define_method(&body.class, &arguments, made, position)?;
            }
            Instruction::BodyBlockAccessors { names } => {
                let body = self.running_body();
                let values = match registers[register(names)].view() {
                    View::Array(held) => held.borrow().to_vec(),
                    _ => Vec::new(),
                };
                let mut names = Vec::with_capacity(values.len());
                for value in &values {
                    names.push(self.coerce_method_name(value, "attr_accessor", body.position)?);
                }
                crate::vm::class_execution::define_block_accessors(&body.class, &names);
            }
            Instruction::InvokeIfMethod { register: held } => {
                let value = registers[register(held)].clone();
                if matches!(value.view(), View::Method(_)) {
                    registers[register(held)] = self.invoke_callable(value, vec![], position)?;
                }
            }
            Instruction::ModuleBlockStatement { names, statement } => {
                let body = self.running_body();
                let statement = &unit.body_statements[index(statement)];
                let given = match statement {
                    Statement::AttrReader { .. }
                    | Statement::AttrWriter { .. }
                    | Statement::AttrAccessor { .. } => {
                        let values = match registers[register(names)].view() {
                            View::Array(held) => held.borrow().to_vec(),
                            _ => Vec::new(),
                        };
                        let mut names = Vec::with_capacity(values.len());
                        for value in &values {
                            names.push(self.coerce_method_name(
                                value,
                                "attr_accessor",
                                Position::default(),
                            )?);
                        }
                        Some(names)
                    }
                    _ => None,
                };
                self.module_block_statement(&body.class, statement, given)?;
            }
            Instruction::Define { to, definition } => {
                registers[register(to)] =
                    self.make_definition(&unit.definitions[index(definition)], registers)?;
            }
            Instruction::AttributeSplat { array, from } => {
                let spread = registers[register(from)].clone();
                let items = match self.splat_through_to_a(spread, position)? {
                    Ok(items) => items,
                    Err(held) => vec![held],
                };
                if let View::Array(names) = registers[register(array)].view() {
                    names.borrow_mut().extend(items);
                }
            }
            Instruction::AttachSuperBlock { from } => {
                if let View::Block(held) = registers[register(from)].view() {
                    held.flags.attached_call_running.set(true);
                    self.attached_block_flags.push(Rc::clone(&held.flags));
                }
            }
            Instruction::ClearSuperBlock { written } => {
                self.pending_block_from_ampersand = written != 0;
                self.pending_block = None;
            }
            Instruction::CallSuper { base, site } => {
                let site = &unit.call_sites[index(site)];
                let base = register(base);
                let (arguments, block) =
                    self.call_inputs(unit, site, base, registers, state, position)?;
                let attached_by_this_call = block
                    .as_ref()
                    .is_some_and(|held| matches!(held.view(), View::Block(_)));
                let attached = self.attached_block_flags.len() - usize::from(attached_by_this_call);
                let super_block = block.clone().or_else(|| self.block_super_passes());
                let arguments = if site.forwards_arguments {
                    SuperArguments::Forwarded
                } else {
                    SuperArguments::Written {
                        values: arguments,
                        block_argument: site.block_argument,
                    }
                };
                let calling_frame = self.calling_frame();
                crate::vm::program::enter_nesting(position)?;
                let result = self.super_with(&arguments, super_block, position);
                self.release_attached_blocks(attached);
                crate::vm::program::leave_nesting();
                // `break` in the block written on the `super` returns from
                // the `super` call.
                registers[base] = match result {
                    Err(MetorexError::BlockBreak {
                        value, home_frame, ..
                    }) if block.is_some() && home_frame == calling_frame => value,
                    other => other?,
                };
            }
            Instruction::EnterLoop => self.running_block_breaks.push(None),
            Instruction::LeaveLoop => {
                self.running_block_breaks.pop();
            }
            Instruction::Checkpoint => self.pass_checkpoint(position)?,
            Instruction::CoverBranch { arm } => self.coverage_branch(position, usize::from(arm)),
            Instruction::CoverLine => {
                if self.coverage.is_some() {
                    self.coverage_count(position.line as usize);
                }
            }
            Instruction::CaseArm { subject, arm } => {
                let subject = register(subject);
                let arm = &unit.case_arms[index(arm)];
                let matched = self.enter_case_arm(arm, &registers[subject])?;
                registers[subject + 1] = Object::Bool(matched);
            }
            Instruction::WarnDuplicatedWhen { list } => {
                let (cases, written_at) = &unit.when_lists[index(list)];
                self.warn_duplicated_when_clauses(cases, *written_at)?;
            }
            Instruction::WhenArm { subject, arm } => {
                let subject = register(subject);
                let arm = &unit.pattern_arms[index(arm)];
                let matched = self.enter_when_arm(arm, &registers[subject])?;
                registers[subject + 1] = Object::Bool(matched);
            }
            Instruction::WhenDispatch { subject, table } => {
                if self.coverage.is_none()
                    && self.case_equality_in_force(crate::vm::specialized::LiteralKind::Integer)
                    && self.case_equality_in_force(crate::vm::specialized::LiteralKind::Symbol)
                {
                    let table = &unit.when_tables[index(table)];
                    let target = match registers[register(subject)].view() {
                        View::Int(number) => Some(table.integers.get(&number)),
                        View::Symbol(name) => Some(table.symbols.get(&*name.as_str())),
                        _ => None,
                    };
                    if let Some(found) = target {
                        return Ok(Next::JumpTo(index(
                            found.copied().unwrap_or(table.otherwise),
                        )));
                    }
                }
            }
            Instruction::InArm { subject, arm } => {
                let subject = register(subject);
                let arm = &unit.pattern_arms[index(arm)];
                let matched = self.enter_in_arm(arm, &registers[subject])?;
                registers[subject + 1] = Object::Bool(matched);
            }
            Instruction::GuardFailed => {
                self.note_pattern_failure(crate::vm::pattern_matching::PatternFailure::Detail(
                    "guard clause does not return true".to_string(),
                ));
            }
            Instruction::PushDeconstructed { from } => {
                self.deconstructed_values
                    .push((registers[register(from)].clone(), None));
            }
            Instruction::PopDeconstructed => {
                self.deconstructed_values.pop();
            }
            Instruction::NoMatchingPattern { subject, single } => {
                let value = registers[register(subject)].clone();
                return Err(if single != 0 {
                    self.detailed_no_matching_pattern(&value, position)
                } else {
                    self.no_matching_pattern(&value, position)
                });
            }
            Instruction::PopScope => {
                self.environment_mut().pop_scope();
            }
            Instruction::Unwind {
                lists,
                routes,
                scopes,
            } => {
                let lists = state.arguments.len().saturating_sub(usize::from(lists));
                state.arguments.truncate(lists);
                let routes = state.routes.len().saturating_sub(usize::from(routes));
                state.routes.truncate(routes);
                for _ in 0..scopes {
                    self.environment_mut().pop_scope();
                }
            }
            Instruction::FlipFlopState { to, flip } => {
                registers[register(to)] =
                    Object::Bool(self.flip_flop_running(unit.flip_flops[index(flip)]));
            }
            Instruction::FlipFlopSet { on, flip } => {
                self.set_flip_flop(unit.flip_flops[index(flip)], on != 0);
            }
            Instruction::LineIs { to, constant } => {
                let line = unit.constants[index(constant)].clone();
                let held = self.globals().get(".").unwrap_or(Object::Int(0));
                registers[register(to)] = Object::Bool(held == line);
            }
            Instruction::LastLine { to } => {
                registers[register(to)] = self.globals().get("_").unwrap_or(Object::Nil);
            }
        }
        Ok(Next::Step)
    }
}

impl VirtualMachine {
    /// The class or module body running as a compiled unit innermost.
    fn running_body(&self) -> crate::vm::units::BodyContext {
        self.body_contexts
            .last()
            .cloned()
            .expect("a class or module body is running")
    }

    /// Make a definition, with what it needed evaluated in the registers,
    /// answering what the statement answers.
    fn make_definition(
        &mut self,
        definition: &Definition,
        registers: &[Object],
    ) -> Result<Object, MetorexError> {
        let flow = match definition {
            Definition::Statement(statement) => self.run_definition(statement)?,
            Definition::Class {
                statement:
                    Statement::ClassDef {
                        name,
                        superclass,
                        body,
                        position,
                        ..
                    },
                namespace,
                superclass: superclass_value,
            } => body.read_once(|statements| {
                self.define_class(
                    name,
                    namespace.map(|held| registers[held].clone()),
                    superclass.as_deref(),
                    superclass_value.map(|held| registers[held].clone()),
                    statements,
                    *position,
                )
            })?,
            Definition::Module {
                statement:
                    Statement::ModuleDef {
                        name,
                        body,
                        position,
                        ..
                    },
                namespace,
            } => body.read_once(|statements| {
                self.define_module(
                    name,
                    namespace.map(|held| registers[held].clone()),
                    statements,
                    *position,
                )
            })?,
            Definition::SingletonClass {
                target,
                body,
                position,
            } => {
                return body.read_once(|statements| {
                    self.open_singleton_class(
                        registers[*target].clone(),
                        None,
                        statements,
                        *position,
                    )
                });
            }
            Definition::Attributes {
                method,
                names,
                position,
            } => {
                let mut arguments = vec![Object::symbol(method.to_string())];
                if let View::Array(held) = registers[*names].view() {
                    arguments.extend(held.borrow().iter().cloned());
                }
                let receiver = self.environment().get("self").unwrap_or(Object::Nil);
                return self.send_to_object(receiver, "__send__", arguments, *position);
            }
            Definition::Class { .. } | Definition::Module { .. } => {
                unreachable!("a class or module definition holds its statement")
            }
        };
        Ok(match flow {
            ControlFlow::Value(value) => value,
            _ => Object::Nil,
        })
    }

    /// Take an error raised at `at` to the innermost handler covering it
    /// that takes it, answering where the run goes on, or answer the error
    /// when none does.
    fn handle_error(
        &mut self,
        unit: &Unit,
        at: usize,
        error: MetorexError,
        registers: &mut [Object],
        state: &mut RunState,
        base: OpenAtHandler,
    ) -> Result<Option<usize>, MetorexError> {
        for handler in unit.handlers_for(at) {
            match handler.kind {
                HandlerKind::Rescue { slot } => {
                    let Some((exception, raised_at)) =
                        crate::vm::exceptions::rescuable_exception(&error)
                    else {
                        continue;
                    };
                    self.close_back_to(handler.open, base, state);
                    self.note_exception_location(
                        &exception,
                        &crate::vm::utils::position_to_location(raised_at),
                    );
                    self.set_current_exception(exception.clone());
                    registers[handler.register] = exception;
                    if let Some(kept) = state.errors.get_mut(slot) {
                        *kept = Some(error);
                    }
                    return Ok(Some(handler.target));
                }
                HandlerKind::Ensure { slot } => {
                    self.close_back_to(handler.open, base, state);
                    // An exception on its way out is what `$!` names while
                    // the `ensure` clause runs, and what an exception raised
                    // there takes as its cause.
                    if let Some((exception, raised_at)) =
                        crate::vm::exceptions::rescuable_exception(&error)
                    {
                        self.note_exception_location(
                            &exception,
                            &crate::vm::utils::position_to_location(raised_at),
                        );
                        self.set_current_exception(exception);
                    }
                    state.errors[slot] = Some(error);
                    return Ok(Some(handler.target));
                }
                HandlerKind::Cleanup { slot } => {
                    self.close_back_to(handler.open, base, state);
                    state.errors[slot] = Some(error);
                    return Ok(Some(handler.target));
                }
                HandlerKind::RescueBody {
                    handled,
                    standing,
                    expression_form,
                } => {
                    // An exception raised by the rescue body takes the one
                    // being handled as its cause.
                    if let MetorexError::UncaughtException {
                        exception: raised, ..
                    } = &error
                    {
                        Self::record_cause(raised, &registers[handled]);
                        if expression_form {
                            // A clause that raised leaves `$!` naming what
                            // it raised.
                            self.set_current_exception(raised.clone());
                            continue;
                        }
                    }
                    self.restore_current_exception(registers[standing].clone());
                }
            }
        }
        Err(error)
    }

    /// Close what the run opened past what `open` names, counted from what
    /// it had open as it began.
    fn close_back_to(&mut self, open: OpenAtHandler, base: OpenAtHandler, state: &mut RunState) {
        state.arguments.truncate(base.lists + open.lists);
        state.routes.truncate(base.routes + open.routes);
        while self.environment().current_depth() > base.scopes + open.scopes {
            self.environment_mut().pop_scope();
        }
        self.running_block_breaks.truncate(base.loops + open.loops);
    }

    /// What happens as a statement starts.
    fn start_statement(&mut self, statement: StatementStart) -> Result<(), MetorexError> {
        let line = statement.position.line as usize;
        // A statement that starts no other work still has a sampling
        // profiler read the frame it runs in, as one that ends a method's
        // body is, and runs a job or allocation report waiting.
        if !matches!(
            statement.kind,
            StartKind::Statement { .. }
                | StartKind::BodyStatement { runs: true }
                | StartKind::SameLine { terminal: false }
        ) && (crate::vm::capi::sampling() || crate::vm::capi::job_waiting())
            && self.on_main_thread()
        {
            self.run_profiling_work(statement.position)?;
        }
        match statement.kind {
            StartKind::Statement { line_event } => {
                self.begin_statement(statement.position, line_event)
            }
            StartKind::Terminal { line_event } => {
                if line_event && !self.tracepoints.is_empty() {
                    self.fire_line_event(statement.position)?;
                }
                if self.coverage.is_some() {
                    self.coverage_count(line);
                }
                Ok(())
            }
            StartKind::BodyStatement { runs } => {
                if self.coverage.is_some() {
                    self.coverage_count(line);
                    self.coverage_skip_line = Some(line);
                }
                if runs {
                    self.begin_statement(statement.position, true)?;
                }
                Ok(())
            }
            StartKind::InBranch { enclosing_line } => {
                if self.coverage.is_some() && line != enclosing_line as usize {
                    self.coverage_count(line);
                }
                Ok(())
            }
            StartKind::SameLine { terminal: true } => Ok(()),
            StartKind::SameLine { terminal: false } => {
                self.coverage_skip_line = Some(line);
                self.begin_statement(statement.position, false)
            }
        }
    }

    /// The Hash `literal` makes once the entries of the registers `shape`
    /// lays out are added.
    fn build_hash(
        &mut self,
        mut literal: HashLiteral,
        shape: &HashShape,
        registers: &[Object],
    ) -> Result<Object, MetorexError> {
        let mut at = shape.first;
        for entry in &shape.entries {
            match entry {
                HashEntry::Spread { position } => {
                    literal.spread(self, registers[at].clone(), *position)?;
                }
                HashEntry::Pair {
                    key_position,
                    value_line,
                    literal_key,
                } => {
                    let key = literal.key(self, registers[at].clone(), *key_position)?;
                    let written = WrittenPair {
                        key_position: *key_position,
                        value_line: *value_line,
                        literal_key: *literal_key,
                    };
                    literal.store(self, key, registers[at + 1].clone(), &written)?;
                }
            }
            at += entry.register_count();
        }
        Ok(literal.finish())
    }

    /// The arguments and the block of the call `site` makes with its
    /// receiver in register `base`. Keywords written as `name: value` pairs
    /// are handed on as the Hash a keyword Hash literal makes.
    fn call_inputs(
        &mut self,
        unit: &Unit,
        site: &CallSite,
        base: usize,
        registers: &[Object],
        state: &mut RunState,
        position: Position,
    ) -> Result<(Vec<Object>, Option<Object>), MetorexError> {
        let mut arguments = if site.arguments_in_list {
            state
                .arguments
                .pop()
                .expect("an argument list was begun")
                .finish()
        } else {
            registers[base + 1..base + 1 + site.argument_count].to_vec()
        };
        if let Some(keywords) = &site.keywords {
            let made = self.keyword_hash(unit, keywords, registers, position)?;
            let hash_at = arguments.len() - 1;
            arguments[hash_at] = made;
        }
        let block = site
            .has_block
            .then(|| registers[base + site.block_offset()].clone());
        Ok((arguments, block))
    }

    /// The keyword Hash a call passing `keywords` as `name: value` pairs
    /// hands a callee, marked as keywords rather than a Hash passed as one.
    fn keyword_hash(
        &mut self,
        unit: &Unit,
        keywords: &KeywordArguments,
        registers: &[Object],
        position: Position,
    ) -> Result<Object, MetorexError> {
        let made = self.build_hash(
            HashLiteral::default(),
            &unit.hashes[keywords.shape],
            registers,
        )?;
        if let View::Dict(entries) = made.view() {
            entries.borrow_mut().insert(
                crate::vm::param_binding::KWARGS_MARKER.into(),
                Object::Bool(true),
            );
        }
        self.record_allocation(&made, position);
        Ok(made)
    }

    /// Call the method a call site names, with what is done around any
    /// method call.
    /// The instance variable `name` of `self` when `self` is an instance,
    /// read from its slot.
    /// The value in `slot` of `self`'s instance variables, when `self` is an
    /// instance whose variables have `shape`.
    pub(crate) fn read_slot_of_shape(
        &self,
        shape: *const crate::object::shape::Shape,
        slot: usize,
    ) -> Option<Object> {
        let held = self.environment().get("self")?;
        let instance = held.as_instance()?;
        let instance = instance.borrow();
        let variables = &instance.instance_vars;
        std::ptr::eq(Rc::as_ptr(variables.shape()), shape).then(|| variables.slot(slot).clone())
    }

    fn read_slot(&self, name: &str, cache: &SlotCache) -> Option<Object> {
        let held = self.environment().get("self")?;
        let instance = held.as_instance()?;
        let instance = instance.borrow();
        let variables = &instance.instance_vars;
        Some(match cache.slot_in(variables, name) {
            Some(slot) => variables.slot(slot).clone(),
            None => Object::Nil,
        })
    }

    /// Write `value` into the slot of the instance variable `name` of
    /// `self`, when `self` is an instance that holds it already and may be
    /// changed. Hands the value back otherwise.
    fn write_slot(&self, name: &str, cache: &SlotCache, value: Object) -> Option<Object> {
        let Some(held) = self.environment().get("self") else {
            return Some(value);
        };
        let Some(instance) = held.as_instance() else {
            return Some(value);
        };
        let mut instance = instance.borrow_mut();
        // A program's own variable named like the interpreter's slots is
        // recorded as the program's when it is written.
        if instance.frozen || name.starts_with("__") {
            return Some(value);
        }
        match cache.slot_in(&instance.instance_vars, name) {
            Some(slot) => {
                instance.instance_vars.set_slot(slot, value);
                None
            }
            None => Some(value),
        }
    }

    /// Run the `Call` at `at` with the answer its site or the receiver's
    /// class kept for a call of the native `respond_to?`. Whether it was
    /// run so.
    pub(crate) fn step_kept_respond_to(&mut self, run: &mut UnitRun, at: usize) -> bool {
        let unit = run.unit;
        let Instruction::Call { base, site } = unit.instructions[at] else {
            return false;
        };
        let base = usize::from(base);
        let site = &unit.call_sites[usize::from(site)];
        match self.kept_respond_to_at(site, &run.registers[base..]) {
            Some(answer) => {
                run.registers[base] = answer;
                true
            }
            None => false,
        }
    }

    /// Run the `Call` at `at`, a call written on a receiver whose class
    /// alone decides it, as a call of the native method `class` answers
    /// for its name, which is where the interpreter's lookup would end. A
    /// native method with no answer leaves the call to that lookup.
    pub(crate) fn step_native_call(
        &mut self,
        run: &mut UnitRun,
        at: usize,
        class: &Rc<crate::class::Class>,
    ) -> Result<Next, MetorexError> {
        let unit = run.unit;
        let (base, site) = unit.instructions[at]
            .call()
            .expect("a native call is made for a Call instruction");
        let site = &unit.call_sites[usize::from(site)];
        let base = usize::from(base);
        if !site.arguments_in_list
            && site.keywords.is_none()
            && !site.has_block
            && self.tracepoints.is_empty()
            && !self.was_moved(&run.registers[base])
            && let Some(value) = answer_without_a_frame(
                &site.name,
                &run.registers[base],
                &run.registers[base + 1..base + 1 + site.argument_count],
            )
        {
            run.registers[base] = value;
            return Ok(Next::Step);
        }
        let position = unit.positions.at(at);
        let receiver = run.registers[base].clone();
        // Keywords written as pairs have Symbol keys, which hash without
        // calling the program, so building their Hash raises nothing.
        let listed = if site.arguments_in_list || site.keywords.is_some() {
            Some(
                self.call_inputs(unit, site, base, run.registers, run.state, position)?
                    .0,
            )
        } else {
            None
        };
        let arguments = match &listed {
            Some(listed) => listed.as_slice(),
            None => &run.registers[base + 1..base + 1 + site.argument_count],
        };
        let block = site
            .has_block
            .then(|| run.registers[base + site.block_offset()].clone());
        let ran = crate::vm::program::enter_nesting(position).and_then(|()| {
            let attached = self.attached_block_flags.len();
            let written = written_receiver(site.receiver);
            let result =
                self.call_natively(receiver, site, arguments, block, written, position, class);
            self.release_attached_blocks(attached);
            crate::vm::program::leave_nesting();
            self.note_failed_call(&result, &site.name, written.names_self(), position);
            result
        });
        let ran = ran.map(|value| {
            run.registers[base] = value;
            Next::Step
        });
        self.settle_instruction(run, at, ran)
    }

    /// `call_with_block_through`, starting from the native method `class`
    /// answers for the site's name.
    #[allow(clippy::too_many_arguments)]
    fn call_natively(
        &mut self,
        receiver: Object,
        site: &CallSite,
        arguments: &[Object],
        block: Option<Object>,
        written: WrittenReceiver,
        position: Position,
        class: &Rc<crate::class::Class>,
    ) -> Result<Object, MetorexError> {
        let has_block = block.is_some();
        let calling_frame = self.calling_frame();
        self.refuse_moved_receiver(&receiver, position)?;
        self.attach_block(block);
        let answered = self.answer_natively(class, &receiver, &site.name, arguments, position);
        let reached = match answered {
            Ok(Some(value)) => Ok(value),
            Ok(None) => self.call_evaluated_method(
                receiver,
                &site.name,
                arguments.to_vec(),
                written,
                position,
            ),
            Err(error) => Err(error),
        };
        match reached {
            Err(MetorexError::BlockBreak {
                value, home_frame, ..
            }) if has_block && home_frame == calling_frame => Ok(value),
            other => other,
        }
    }

    fn call_from_unit(
        &mut self,
        receiver: Object,
        site: &CallSite,
        arguments: Vec<Object>,
        block: Option<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        if let Some(literal) = self.literal_on_call.take() {
            return self.call_handing_literal(receiver, site, arguments, literal, position);
        }
        self.around_unit_call(site, position, |vm, written| {
            if site.sends_literal_name && vm.send_in_force_at(site, &receiver) {
                vm.send_literal_name(receiver, &site.name, arguments, block, position)
            } else {
                vm.call_with_block_through(
                    receiver,
                    &site.name,
                    arguments,
                    block,
                    written,
                    position,
                    Some(&site.cache),
                )
            }
        })
    }

    /// Run the `Call` at `at`, entering the method the block literal before
    /// it was set aside for, with the literal unmade.
    pub(crate) fn step_call_handing_literal(
        &mut self,
        run: &mut UnitRun,
        at: usize,
    ) -> Result<Next, MetorexError> {
        let unit = run.unit;
        let (base, site) = unit.instructions[at]
            .call()
            .expect("a literal is set aside only for a Call");
        let literal = self
            .literal_on_call
            .take()
            .expect("a literal is set aside for this call");
        let site = &unit.call_sites[usize::from(site)];
        let base = usize::from(base);
        let receiver = run.registers[base].clone();
        let arguments = run.registers[base + 1..base + 1 + site.argument_count].to_vec();
        let ran = self
            .call_handing_literal(receiver, site, arguments, literal, unit.positions.at(at))
            .map(|value| {
                run.registers[base] = value;
                Next::Step
            });
        self.settle_instruction(run, at, ran)
    }

    /// Call the method `literal` was set aside for at `site`, handing it the
    /// literal unmade.
    fn call_handing_literal(
        &mut self,
        receiver: Object,
        site: &CallSite,
        arguments: Vec<Object>,
        literal: crate::vm::unmade_block::LiteralOnCall,
        position: Position,
    ) -> Result<Object, MetorexError> {
        self.around_unit_call(site, position, |vm, _| {
            site.cache.count_hit();
            vm.call_with_unmade_block(receiver, arguments, literal, position)
        })
    }

    /// Run `call` for `site` as a call written in a unit: nested one deeper,
    /// releasing the blocks attached while it runs, and reporting a failed
    /// lookup with the name the site was written with.
    fn around_unit_call(
        &mut self,
        site: &CallSite,
        position: Position,
        call: impl FnOnce(&mut Self, WrittenReceiver) -> Result<Object, MetorexError>,
    ) -> Result<Object, MetorexError> {
        crate::vm::program::enter_nesting(position)?;
        let attached = self.attached_block_flags.len();
        let written = written_receiver(site.receiver);
        let pending =
            std::mem::replace(&mut self.program_call_pending, !self.tracepoints.is_empty());
        let result = call(self, written);
        self.program_call_pending = pending;
        self.release_attached_blocks(attached);
        crate::vm::program::leave_nesting();
        self.note_failed_call(&result, &site.name, written.names_self(), position);
        result
    }
}

/// What a native method answers for a call that can neither raise, run a
/// block, nor change anything, worked out here rather than through the
/// native tables and a frame of its own. None when the call is not one of
/// those, which leaves it to the tables.
fn answer_without_a_frame(name: &str, receiver: &Object, arguments: &[Object]) -> Option<Object> {
    match (name, arguments) {
        ("nil?", []) => Some(Object::Bool(matches!(receiver.view(), View::Nil))),
        ("size" | "length" | "empty?" | "first" | "last", []) => {
            let View::Array(elements) = receiver.view() else {
                return None;
            };
            let elements = elements.borrow();
            Some(match name {
                "empty?" => Object::Bool(elements.is_empty()),
                "first" => elements.first().cloned().unwrap_or(Object::Nil),
                "last" => elements.last().cloned().unwrap_or(Object::Nil),
                _ => Object::Int(i64::try_from(elements.len()).ok()?),
            })
        }
        ("<<" | ">>", [amount]) => {
            let (View::Int(value), View::Int(amount)) = (receiver.view(), amount.view()) else {
                return None;
            };
            let amount = u32::try_from(amount).ok().filter(|amount| *amount < 63)?;
            if name == ">>" {
                return Some(Object::Int(value >> amount));
            }
            let shifted = value << amount;
            (shifted >> amount == value).then_some(Object::Int(shifted))
        }
        _ => None,
    }
}

/// How method lookup names the way a call's receiver was written.
fn written_receiver(receiver: Receiver) -> WrittenReceiver {
    match receiver {
        Receiver::SelfKeyword => WrittenReceiver::SelfKeyword,
        Receiver::SelfName => WrittenReceiver::SelfName,
        Receiver::Other | Receiver::Sent => WrittenReceiver::Other,
    }
}

/// The argument list being gathered for the innermost call.
fn open_list(state: &mut RunState) -> &mut ArgumentList {
    state
        .arguments
        .last_mut()
        .expect("an argument list was begun")
}

/// The prepared form of an assignment target, reading what was evaluated
/// ahead of the value from the registers.
fn prepared<'a>(target: &'a Target, registers: &[Object]) -> PreparedTarget<'a> {
    match target {
        Target::Named(named) => PreparedTarget::Named(named),
        Target::Setter {
            receiver,
            reader,
            safe,
            names_self,
            position,
        } => PreparedTarget::Receiver(ReceiverTarget::Setter {
            names_self: *names_self,
            receiver: registers[*receiver].clone(),
            reader,
            safe: *safe,
            position: *position,
        }),
        Target::Subscript {
            receiver,
            first,
            count,
            spread,
            sends,
            position,
        } => PreparedTarget::Receiver(ReceiverTarget::Subscript {
            receiver: registers[*receiver].clone(),
            subscripts: match registers[*first].view() {
                View::Array(elements) if *spread => elements.borrow().to_vec(),
                _ => registers[*first..*first + *count].to_vec(),
            },
            sends: *sends,
            position: *position,
        }),
        Target::ScopedConstant {
            namespace,
            name,
            position,
            ..
        } => PreparedTarget::Receiver(ReceiverTarget::ScopedConstant {
            namespace: registers[*namespace].clone(),
            name,
            position: *position,
        }),
        Target::Group(parts, position) => PreparedTarget::Group(
            parts.iter().map(|part| prepared(part, registers)).collect(),
            *position,
        ),
        Target::Splat(inner) => PreparedTarget::Splat(Box::new(prepared(inner, registers))),
    }
}

/// The operator an arithmetic or comparison instruction applies.
fn binary_operator(instruction: Instruction) -> BinaryOp {
    match instruction {
        Instruction::Add { .. } => BinaryOp::Add,
        Instruction::Subtract { .. } => BinaryOp::Subtract,
        Instruction::Multiply { .. } => BinaryOp::Multiply,
        Instruction::Divide { .. } => BinaryOp::Divide,
        Instruction::Modulo { .. } => BinaryOp::Modulo,
        Instruction::Equal { .. } => BinaryOp::Equal,
        Instruction::NotEqual { .. } => BinaryOp::NotEqual,
        Instruction::Less { .. } => BinaryOp::Less,
        Instruction::LessEqual { .. } => BinaryOp::LessEqual,
        Instruction::Greater { .. } => BinaryOp::Greater,
        Instruction::GreaterEqual { .. } => BinaryOp::GreaterEqual,
        other => unreachable!("{} applies no binary operator", other.name()),
    }
}

/// How the call passing `keywords` hands them to `method`: as values after
/// its positional arguments when they can be bound into its keyword
/// parameters directly. The match is kept for the next call of the same
/// method.
fn keywords_passed_to(
    keywords: &KeywordArguments,
    method: &std::rc::Rc<crate::object::Method>,
) -> Option<crate::vm::param_binding::PassedKeywords> {
    let mut matched = keywords.matched.borrow_mut();
    let kept = matched
        .as_ref()
        .filter(|held| std::ptr::eq(held.method.as_ptr(), std::rc::Rc::as_ptr(method)));
    let sources = match kept {
        Some(held) => held.sources.clone(),
        None => {
            let sources = crate::vm::param_binding::keyword_sources(&keywords.names, method);
            *matched = Some(crate::bytecode::unit::KeywordMatch {
                method: std::rc::Rc::downgrade(method),
                sources: sources.clone(),
            });
            sources
        }
    };
    sources.map(|sources| crate::vm::param_binding::PassedKeywords {
        sources,
        count: keywords.names.len(),
    })
}

/// The arguments and the block of the call `site` makes with its receiver
/// in register `base`, with the values of its `keywords` after its positional
/// arguments in the order it wrote them.
fn keyword_value_inputs(
    unit: &Unit,
    site: &CallSite,
    keywords: &KeywordArguments,
    base: usize,
    registers: &[Object],
) -> (Vec<Object>, Option<Object>) {
    let shape = &unit.hashes[keywords.shape];
    let positional = &registers[base + 1..base + site.argument_count];
    let mut arguments = Vec::with_capacity(positional.len() + keywords.names.len());
    arguments.extend_from_slice(positional);
    arguments
        .extend((0..keywords.names.len()).map(|at| registers[shape.first + 2 * at + 1].clone()));
    let block = site
        .has_block
        .then(|| registers[base + site.block_offset()].clone());
    (arguments, block)
}
