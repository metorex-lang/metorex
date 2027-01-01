//! A method body, block body, class or module body, or file top level,
//! compiled the first time it runs. A body nested deeper than an
//! instruction has registers for raises SystemStackError, and the node that
//! ran out is recorded for the engine report.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::ast::{Expression, Statement};
pub use crate::bytecode::compiler::UnitKind;
use crate::bytecode::compiler::{compile_expression, compile_statement};
use crate::error::MetorexError;
use crate::object::Object;
use crate::vm::ControlFlow;
use crate::vm::errors::loop_control_error;
use crate::vm::utils::position_to_location;

/// A class or module body running as a compiled unit.
#[derive(Debug, Clone)]
pub struct BodyContext {
    pub class: Rc<crate::class::Class>,
    /// Whether the body is a `module` body, whose statements follow the
    /// module body's rules rather than the class body's.
    pub module: bool,
    /// Where the body was opened.
    pub position: crate::lexer::Position,
    /// The method frame the body runs in, which code written in the body,
    /// blocks included, runs in too.
    pub frame: Option<u64>,
}

/// What compiling a body gave.
#[derive(Debug)]
pub enum Compiled {
    Unit(Box<Unit>),
    /// The body needs more registers than an instruction names, which the
    /// node named ran out of.
    Refused(&'static str),
}

pub use crate::bytecode::unit::Unit;

/// Where a `Method` or `BlockStatement` keeps what its body compiled to.
/// Copies share it, since they share the body.
#[derive(Debug, Clone, Default)]
pub struct UnitSlot(Rc<OnceCell<Rc<Compiled>>>);

impl UnitSlot {
    /// The slot every method whose body is `body` shares.
    pub fn for_methods_of(body: &crate::ast::Body) -> Self {
        UnitSlot(body.shared_by_methods(|| Rc::new(OnceCell::new())))
    }
}

impl UnitSlot {
    /// What the body compiles to, compiling it with `compile` the first
    /// time.
    pub fn compiled(&self, compile: impl FnOnce() -> Compiled) -> Rc<Compiled> {
        Rc::clone(self.compiled_here(compile))
    }

    /// `compiled`, borrowed from the slot.
    pub fn compiled_here(&self, compile: impl FnOnce() -> Compiled) -> &Rc<Compiled> {
        self.0.get_or_init(|| Rc::new(compile()))
    }
}

/// Whether `METOREX_DISASM=1` asked for each unit to be written to standard
/// error as it is compiled.
fn disassembly_wanted() -> bool {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| std::env::var("METOREX_DISASM").is_ok_and(|value| value == "1"))
}

/// How many units have been compiled, and how many instructions they hold,
/// which `RubyVM.stat` answers.
static UNITS_COMPILED: AtomicU64 = AtomicU64::new(0);
static INSTRUCTIONS_COMPILED: AtomicU64 = AtomicU64::new(0);

/// The units compiled so far and the instructions they hold.
pub fn compiled_so_far() -> (u64, u64) {
    (
        UNITS_COMPILED.load(Ordering::Relaxed),
        INSTRUCTIONS_COMPILED.load(Ordering::Relaxed),
    )
}

/// Count `unit` among those compiled.
fn count_compiled(unit: &Unit) {
    UNITS_COMPILED.fetch_add(1, Ordering::Relaxed);
    INSTRUCTIONS_COMPILED.fetch_add(unit.instructions.len() as u64, Ordering::Relaxed);
}

/// Compile `body`, recording the result for the engine report.
pub fn compile(body: &[Statement], kind: UnitKind) -> Compiled {
    compile_with_parameters(body, kind, &[], LocalsInRegisters::None)
}

/// Where among the names a block closed over each local its body assigns
/// sits, by slot, with the identity of those names.
pub(crate) type ClosedOverPlaces = RefCell<Option<(u64, Rc<[Option<u32>]>)>>;

/// Which of a method body's locals may be held in registers when nothing
/// reads one by name.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LocalsInRegisters {
    None,
    All,
    /// A body with no locals but its parameters, as a block handed to
    /// `define_method`, where any other local may be one the block closed
    /// over.
    OnlyParameters,
}

/// Compile a method's `body`, where `parameters` are the names of its
/// parameters, recording the result for the engine report. A body that
/// nothing reads a local of by name holds its locals in registers as
/// `locals_in_registers` allows.
fn compile_with_parameters(
    body: &[Statement],
    kind: UnitKind,
    parameters: &[String],
    locals_in_registers: LocalsInRegisters,
) -> Compiled {
    let _counted =
        crate::vm::memory_report::attribute(crate::vm::memory_report::Category::CompiledUnits);
    let compiled = match crate::bytecode::compiler::compile_with_parameters(body, kind, parameters)
    {
        Ok(mut unit) => {
            let in_registers =
                match locals_in_registers {
                    LocalsInRegisters::None => false,
                    LocalsInRegisters::All => true,
                    LocalsInRegisters::OnlyParameters => unit
                        .locals
                        .iter()
                        .all(|local| parameters.contains(&local.text)),
                } && crate::bytecode::register_locals::can_hold_locals_in_registers(&unit);
            // A body without locals is its own form holding them in
            // registers.
            if in_registers && unit.locals.is_empty() {
                crate::bytecode::register_locals::hold_locals_in_registers(&mut unit, parameters);
            } else if in_registers
                && let Ok(mut held) =
                    crate::bytecode::compiler::compile_with_parameters(body, kind, parameters)
            {
                crate::bytecode::register_locals::hold_locals_in_registers(&mut held, parameters);
                // The frame a plain call enters is laid out by the first
                // form, and a method either form looks up serves both.
                held.frame_layout = unit.frame_layout.clone();
                for (site, first) in held.call_sites.iter_mut().zip(&unit.call_sites) {
                    site.cache = Rc::clone(&first.cache);
                }
                unit.registers_form = Some(Box::new(held));
            }
            count_compiled(&unit);
            Compiled::Unit(Box::new(unit))
        }
        Err(node) => Compiled::Refused(node),
    };
    crate::vm::engine_report::record(&compiled);
    compiled
}

impl crate::vm::VirtualMachine {
    /// Run a class body, or a module body when `module`, through what it
    /// compiled to, answering the value it answers, and taking a `return`
    /// that ends it as the body's own rules take one.
    pub(crate) fn run_compiled_body(
        &mut self,
        class: &Rc<crate::class::Class>,
        body: &[Statement],
        position: crate::lexer::Position,
        module: bool,
    ) -> Result<Object, MetorexError> {
        let kind = if module {
            UnitKind::ModuleBody
        } else {
            UnitKind::ClassBody
        };
        self.body_contexts.push(BodyContext {
            class: Rc::clone(class),
            module,
            position,
            frame: self.current_method_frame,
        });
        let ran = self.run_compiled_unit(None, body, kind);
        self.body_contexts.pop();
        ran.and_then(|flow| match flow {
            ControlFlow::Value(value) => Ok(value),
            ControlFlow::Return { value, position } if !module => {
                self.class_body_return(class, value, position)
            }
            ControlFlow::Return { position, .. } => Err(self.module_body_return(position)),
            // A `break`, `next`, or `redo` written in a body ends nothing.
            _ => Ok(Object::Nil),
        })
    }

    /// Run `body` through what it compiled to, answering how it ended. A
    /// body with no slot of its own to keep the result in is compiled each
    /// time it runs.
    pub(crate) fn run_compiled_unit(
        &mut self,
        slot: Option<&UnitSlot>,
        body: &[Statement],
        kind: UnitKind,
    ) -> Result<ControlFlow, MetorexError> {
        let compiled = match slot {
            Some(slot) => slot.compiled(|| self.compile_body(body, kind)),
            None => Rc::new(self.compile_body(body, kind)),
        };
        // A body with more calls, names, or instructions than one unit's
        // operands reach runs a statement at a time, each in a unit of its own.
        if matches!(&*compiled, Compiled::Refused(_)) && body.len() > 1 {
            return self.run_statements_alone(body);
        }
        self.run_compiled(&compiled, || first_position(body))
    }

    /// Run `block`'s body through what it compiled to, as
    /// `run_compiled_unit` does, with its parameters bound by name read as
    /// locals, and those and the locals the block closed over that the body
    /// assigns read and written through their cells from the start.
    pub(crate) fn run_block_unit(
        &mut self,
        block: &crate::object::BlockStatement,
    ) -> Result<ControlFlow, MetorexError> {
        use crate::callable::Callable;
        let compiled = block.unit.compiled(|| {
            let parameters: Vec<String> = block
                .binding_parameters()
                .iter()
                .filter(|name| crate::vm::block_execution::parameters::is_plain_name(name))
                .cloned()
                .collect();
            self.compile_body_with_parameters(
                block.body(),
                UnitKind::Plain,
                &parameters,
                LocalsInRegisters::None,
            )
        });
        match &*compiled {
            Compiled::Unit(unit) => self.run_block_unit_flow(unit, &block.closed_over_places),
            Compiled::Refused(_) => {
                self.run_compiled_unit(Some(&block.unit), block.body(), UnitKind::Plain)
            }
        }
    }

    /// Run each of `body`'s statements alone, in turn, answering how the
    /// last ended, or how the first that jumped did.
    fn run_statements_alone(&mut self, body: &[Statement]) -> Result<ControlFlow, MetorexError> {
        let mut ended = ControlFlow::Value(crate::object::Object::Nil);
        for statement in body {
            ended = self.run_statement(statement)?;
            if !matches!(ended, ControlFlow::Value(_)) {
                break;
            }
        }
        Ok(ended)
    }

    /// Run a method's `body` through what it compiled to, answering how it
    /// ended. The body's tree is read only to compile it.
    fn run_compiled_method_unit(
        &mut self,
        slot: &UnitSlot,
        body: &crate::ast::Body,
        method: &crate::object::Method,
    ) -> Result<ControlFlow, MetorexError> {
        let compiled: &Compiled = self.method_unit(slot, body, method);
        if let Compiled::Unit(unit) = compiled
            && let Some(layout) = &unit.frame_layout
            && self.hold_frame(layout)
        {
            return self.run_unit_flow(unit);
        }
        if matches!(compiled, Compiled::Refused(_)) {
            return body.read_once(|statements| {
                if statements.len() > 1 {
                    self.run_statements_alone(statements)
                } else {
                    Err(too_deep(first_position(statements)))
                }
            });
        }
        self.run_compiled(compiled, || body.read_once(first_position))
    }

    /// What a method's `body` compiles to, compiled the first time.
    fn method_unit<'slot>(
        &self,
        slot: &'slot UnitSlot,
        body: &crate::ast::Body,
        method: &crate::object::Method,
    ) -> &'slot Rc<Compiled> {
        slot.compiled_here(|| {
            let parameters = parameter_names(method);
            body.read_once(|statements| {
                // A body `define_method` was handed reads the locals it
                // closed over by name.
                self.compile_body_with_parameters(
                    statements,
                    UnitKind::Method,
                    &parameters,
                    if method.provenance.captured_vars.is_none() {
                        LocalsInRegisters::All
                    } else {
                        LocalsInRegisters::OnlyParameters
                    },
                )
            })
        })
    }

    /// What `method`'s body compiles to, compiled the first time.
    pub(crate) fn compiled_method(&self, method: &crate::object::Method) -> Rc<Compiled> {
        Rc::clone(self.method_unit(&method.unit, &method.body, method))
    }

    /// `compiled_method`, borrowed from `method`.
    pub(crate) fn method_compiled<'method>(
        &self,
        method: &'method crate::object::Method,
    ) -> &'method Compiled {
        self.method_unit(&method.unit, &method.body, method)
    }

    /// Have the method scope execution stands in hold the parameters and
    /// locals of `method`'s body by place, before its arguments are bound.
    pub(crate) fn hold_method_frame(&self, method: &crate::object::Method) {
        if let Some(layout) = self.method_frame_layout(method) {
            let mut scope = self.environment().current_scope_ref().borrow_mut();
            if scope.is_method_boundary() {
                scope.attach_frame(&layout);
            }
        }
    }

    /// The places `method`'s body holds its parameters and locals in, when
    /// it compiles to a unit holding them by place.
    pub(crate) fn method_frame_layout(
        &self,
        method: &crate::object::Method,
    ) -> Option<Rc<crate::scope::FrameLayout>> {
        match &**self.method_unit(&method.unit, &method.body, method) {
            Compiled::Unit(unit) => unit.frame_layout.clone(),
            Compiled::Refused(_) => None,
        }
    }

    /// Have the method scope execution stands in hold `layout`'s locals by
    /// place, answering whether it holds them.
    fn hold_frame(&self, layout: &Rc<crate::scope::FrameLayout>) -> bool {
        self.environment().hold_frame(layout)
    }

    fn run_compiled(
        &mut self,
        compiled: &Compiled,
        refused_at: impl FnOnce() -> crate::lexer::Position,
    ) -> Result<ControlFlow, MetorexError> {
        match compiled {
            Compiled::Unit(unit) => {
                self.hoist_unit_locals(unit);
                self.run_unit_flow(unit)
            }
            Compiled::Refused(_) => Err(too_deep(refused_at())),
        }
    }

    /// Reserve in the scope each local `unit` assigns, before any of it
    /// runs.
    fn hoist_unit_locals(&mut self, unit: &Unit) {
        let assigned = unit.parameter_slots_from.unwrap_or(unit.locals.len());
        for local in &unit.locals[..assigned] {
            if self
                .environment()
                .assignment_introduces_a_local(&local.text)
            {
                self.environment_mut().hoist(&local.text);
            }
        }
    }

    /// Run `expression` alone, compiled the first time it runs here,
    /// answering its value. A jump it ends with unwinds as one written
    /// where a value goes does.
    pub(crate) fn run_expression(
        &mut self,
        expression: &Expression,
    ) -> Result<Object, MetorexError> {
        let unit = EXPRESSION_UNITS
            .with(|units| node_unit(units, expression, compile_expression))
            .map_err(|_| too_deep(expression.position()))?;
        self.hoist_unit_locals(&unit);
        let flow = self.run_unit_flow(&unit)?;
        self.flow_as_value(flow)
    }

    /// Run `statement` alone, compiled the first time it runs here,
    /// answering how it ended.
    pub(crate) fn run_statement(
        &mut self,
        statement: &Statement,
    ) -> Result<ControlFlow, MetorexError> {
        let unit = STATEMENT_UNITS
            .with(|units| node_unit(units, statement, compile_statement))
            .map_err(|_| too_deep(statement.position()))?;
        self.hoist_unit_locals(&unit);
        self.run_unit_flow(&unit)
    }

    /// The value code written where a value goes answers when it ends with
    /// `flow`: a jump unwinds to what it leaves.
    fn flow_as_value(&self, flow: ControlFlow) -> Result<Object, MetorexError> {
        match flow {
            ControlFlow::Value(value) => Ok(value),
            ControlFlow::Next => Ok(Object::Nil),
            ControlFlow::Return { value, position } => Err(MetorexError::NonLocalReturn {
                value,
                location: position_to_location(position),
                home_frame: self.current_method_frame,
            }),
            ControlFlow::Break { value, position } => {
                Err(self.break_signal(value, position_to_location(position)))
            }
            ControlFlow::Retry { position } => Err(MetorexError::BlockRetry {
                location: position_to_location(position),
            }),
            ControlFlow::Redo { position } => Err(MetorexError::BlockRedo {
                location: position_to_location(position),
            }),
            ControlFlow::Continue { value, position } => Err(MetorexError::BlockNext {
                value,
                location: position_to_location(position),
            }),
        }
    }

    /// Run a method body through what it compiled to, taking a `break`,
    /// `next`, or `redo` that ends it: a body with lambda semantics, from `define_method` with a
    /// block, answers the value `break` or `next` carries and runs again on
    /// `redo`.
    pub(crate) fn run_compiled_method_body(
        &mut self,
        slot: &UnitSlot,
        body: &crate::ast::Body,
        method: &crate::object::Method,
        lambda_semantics: bool,
    ) -> Result<Object, MetorexError> {
        loop {
            let ran = self.run_compiled_method_unit(slot, body, method);
            self.note_explicit_return(&ran);
            let answer = ran.and_then(|flow| method_body_answer(flow, lambda_semantics));
            if !lambda_semantics {
                return answer;
            }
            match answer {
                Err(MetorexError::BlockRedo { .. }) => continue,
                Err(MetorexError::BlockNext { value, .. })
                | Err(MetorexError::BlockBreak { value, .. }) => return Ok(value),
                other => return other,
            }
        }
    }

    /// Run the body of `method`, which compiled to `compiled`, entered
    /// plainly in the frame its unit lays out, in one run of that unit, or as
    /// `run_compiled_method_body` does when the body was refused.
    /// `arguments` are the positional ones.
    pub(crate) fn run_plain_method_body(
        &mut self,
        method: &crate::object::Method,
        compiled: &Compiled,
        arguments: &[Object],
    ) -> Result<Object, MetorexError> {
        let Compiled::Unit(unit) = compiled else {
            return self.run_compiled_method_body(
                &method.unit,
                &method.body,
                method,
                method.lambda_body,
            );
        };
        debug_assert!(
            unit.frame_layout
                .as_ref()
                .is_some_and(|layout| self.hold_frame(layout)),
            "a method entered plainly stands in the frame its unit lays out"
        );
        let ran = self.run_method_unit(unit.plain_form(), arguments);
        self.note_explicit_return(&ran);
        ran.and_then(|flow| method_body_answer(flow, method.lambda_body))
    }

    /// Record that the running method ended by `return`, when `ran` did.
    fn note_explicit_return(&mut self, ran: &Result<ControlFlow, MetorexError>) {
        if let Ok(ControlFlow::Return { .. }) = ran
            && !self
                .call_stack
                .last()
                .is_some_and(|frame| frame.runs_unrecorded())
            && let Some(running) = self.running_code.last_mut()
        {
            running.returned_explicitly = true;
        }
    }

    /// Run a file's top level through what it compiled to. A `break`,
    /// `next`, or `redo` that ends it has no loop to leave.
    pub(crate) fn run_compiled_program(
        &mut self,
        body: &[Statement],
        a_return_unwinds: bool,
    ) -> Result<Option<Object>, MetorexError> {
        let ran = self.run_compiled_unit(None, body, UnitKind::Plain);
        ran.and_then(|flow| match flow {
            ControlFlow::Value(value) => Ok(Some(value)),
            ControlFlow::Next => Ok(None),
            ControlFlow::Break { position, .. } => Err(loop_control_error("break", position)),
            ControlFlow::Continue { position, .. } => Err(loop_control_error("next", position)),
            ControlFlow::Redo { position } => Err(loop_control_error("redo", position)),
            ControlFlow::Retry { position } => Err(MetorexError::BlockRetry {
                location: position_to_location(position),
            }),
            ControlFlow::Return { value, position } if a_return_unwinds => {
                Err(self.unwinding_return(value, position))
            }
            ControlFlow::Return { value, .. } => Ok(Some(value)),
        })
    }

    /// Compile `body`, writing the unit to standard error when
    /// `METOREX_DISASM=1` asked for it. A unit of the libraries Metorex
    /// carries, whose file is named `<metorex>` or `<internal:...>`, is left
    /// out, and so is one Metorex made with no file, such as the body of a
    /// reader `attr_reader` defines.
    fn compile_body(&self, body: &[Statement], kind: UnitKind) -> Compiled {
        self.compile_body_with_parameters(body, kind, &[], LocalsInRegisters::None)
    }

    /// `compile_body` for a method's body, where `parameters` are the names
    /// of the method's parameters, holding its locals in registers as
    /// `locals_in_registers` allows when nothing reads them by name.
    fn compile_body_with_parameters(
        &self,
        body: &[Statement],
        kind: UnitKind,
        parameters: &[String],
        locals_in_registers: LocalsInRegisters,
    ) -> Compiled {
        let compiled = compile_with_parameters(body, kind, parameters, locals_in_registers);
        let file = self
            .current_source_file
            .as_deref()
            .map(str::to_string)
            .or_else(|| {
                self.reported_current_file()
                    .map(|path| path.display().to_string())
            })
            .unwrap_or_default();
        if disassembly_wanted()
            && let Compiled::Unit(unit) = &compiled
            && !file.is_empty()
            && !file.starts_with('<')
        {
            let source = source_text(&file);
            for form in std::iter::once(&**unit).chain(unit.registers_form.as_deref()) {
                eprint!(
                    "{}",
                    crate::bytecode::disassembly::disassemble(form, &file, source.as_deref())
                );
            }
        }
        compiled
    }
}

/// The units compiled from nodes run alone, by the node's address. Each is
/// kept with a copy of its node, since a node freed and another made at the
/// same address needs a unit of its own.
type NodeUnits<Node> = RefCell<HashMap<usize, (Node, Rc<Unit>)>>;

/// How many units of nodes run alone are kept before they are compiled
/// afresh.
const MOST_NODE_UNITS: usize = 65_536;

thread_local! {
    static EXPRESSION_UNITS: NodeUnits<Expression> = RefCell::default();
    static STATEMENT_UNITS: NodeUnits<Statement> = RefCell::default();
}

/// The unit `node` compiles to, compiled with `compile` unless `units`
/// holds it.
fn node_unit<Node: Clone + PartialEq>(
    units: &NodeUnits<Node>,
    node: &Node,
    compile: fn(&Node) -> Result<Unit, &'static str>,
) -> Result<Rc<Unit>, &'static str> {
    let address = node as *const Node as usize;
    if let Some((held, unit)) = units.borrow().get(&address)
        && held == node
    {
        return Ok(Rc::clone(unit));
    }
    let unit = Rc::new(compile(node)?);
    count_compiled(&unit);
    let mut held = units.borrow_mut();
    if held.len() >= MOST_NODE_UNITS {
        held.clear();
    }
    held.insert(address, (node.clone(), Rc::clone(&unit)));
    Ok(unit)
}

/// What code nested deeper than an instruction has registers for raises.
fn too_deep(position: crate::lexer::Position) -> MetorexError {
    crate::vm::errors::simple_exception("SystemStackError", "stack level too deep", position)
}

/// The text of the file at `path`, read once, for the lines a disassembly
/// shows.
fn source_text(path: &str) -> Option<Rc<str>> {
    thread_local! {
        static READ: std::cell::RefCell<std::collections::HashMap<String, Option<Rc<str>>>> =
            Default::default();
    }
    READ.with(|read| {
        read.borrow_mut()
            .entry(path.to_string())
            .or_insert_with(|| std::fs::read_to_string(path).ok().map(Rc::from))
            .clone()
    })
}

/// What a method body answers when it ends with `flow`.
fn method_body_answer(flow: ControlFlow, lambda_semantics: bool) -> Result<Object, MetorexError> {
    match flow {
        ControlFlow::Value(value) | ControlFlow::Return { value, .. } => Ok(value),
        ControlFlow::Next => Ok(Object::Nil),
        ControlFlow::Break { value, .. } | ControlFlow::Continue { value, .. }
            if lambda_semantics =>
        {
            Ok(value)
        }
        ControlFlow::Break { position, .. } => Err(loop_control_error("break", position)),
        ControlFlow::Continue { position, .. } => Err(loop_control_error("next", position)),
        ControlFlow::Redo { position } if lambda_semantics => Err(MetorexError::BlockRedo {
            location: position_to_location(position),
        }),
        ControlFlow::Redo { position } => Err(loop_control_error("redo", position)),
        ControlFlow::Retry { position } => Err(MetorexError::BlockRetry {
            location: position_to_location(position),
        }),
    }
}

/// Where the first of `body`'s statements is written.
fn first_position(body: &[Statement]) -> crate::lexer::Position {
    body.first().map(Statement::position).unwrap_or_default()
}

/// The names `method`'s parameters bind, leaving out what is not written
/// as a name, such as a destructured parameter.
fn parameter_names(method: &crate::object::Method) -> Vec<String> {
    let signature = &method.signature;
    method
        .parameters
        .iter()
        .chain(signature.keyword_parameters.iter().map(|(name, _)| name))
        .chain(signature.keyword_rest_parameter.iter())
        .chain(signature.block_parameter.iter())
        .chain(signature.variadic_param.iter().map(|(_, name)| name))
        .filter(|name| {
            name.starts_with(|first: char| first.is_lowercase() || first == '_')
                && name
                    .chars()
                    .all(|character| character.is_alphanumeric() || character == '_')
        })
        .cloned()
        .collect()
}
