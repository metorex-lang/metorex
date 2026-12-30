//! What a body compiles to: its instructions and the side tables they name.

use crate::bytecode::instruction::Instruction;
use crate::lexer::Position;
use crate::object::Object;
use crate::parser::tighten;

/// A compiled body.
#[derive(Debug, Default)]
pub struct Unit {
    pub instructions: Vec<Instruction>,
    /// Where the locals that stand for a method's parameters start among
    /// `locals`, for a method's body. They are bound before the unit runs,
    /// so they are not reserved the way the locals before them are.
    pub parameter_slots_from: Option<usize>,
    /// The locals a method's body assigns, which the method's scope holds
    /// by their place here.
    pub frame_layout: Option<std::rc::Rc<crate::scope::FrameLayout>>,
    /// How often the unit has run and the machine code it was compiled to.
    pub jit: crate::vm::jit::JitSlot,
    /// The source position of each instruction, which backtraces,
    /// `error_highlight`, and line events read.
    pub positions: Positions,
    /// The statement each instruction starts, if it starts one. A line event
    /// fires there and the interpreter checks for signals, thread switches,
    /// and collections, as it does before each statement it walks.
    pub statement_starts: StatementStarts,
    /// Where an error each instruction raises is pointed at, which
    /// `error_highlight` reads.
    pub error_spots: ErrorSpots,
    pub constants: Vec<Object>,
    pub names: Vec<Name>,
    /// A cache for each name, which a `GetConstant` naming it reads through.
    pub constant_caches: Vec<crate::bytecode::constant_cache::ConstantCache>,
    /// A cache for each name, which a `GetScopedConstant` naming it reads
    /// through.
    pub scoped_constant_caches: Vec<crate::bytecode::constant_cache::ScopedConstantCache>,
    /// A cache for each name, which an instance variable read or write
    /// naming it reads through.
    pub slot_caches: Vec<crate::object::shape::SlotCache>,
    /// For each name, the Symbol a `LoadSymbol` naming it made last, with
    /// the source encoding it was made under.
    pub symbol_caches: Vec<SymbolCache>,
    /// For each name, the frozen String a `LoadFrozenString` naming it
    /// loaded last, with the source encoding it was made under.
    pub frozen_string_caches: Vec<SymbolCache>,
    /// The unit's locals, numbered by their place here. `GetLocal` and
    /// `SetLocal` name one by that number.
    pub locals: Vec<Name>,
    pub call_sites: Vec<CallSite>,
    pub regexes: Vec<RegexLiteral>,
    pub hashes: Vec<HashShape>,
    pub interpolations: Vec<Vec<Piece>>,
    pub targets: Vec<Target>,
    pub multiple_assignments: Vec<MultipleAssignment>,
    /// The expressions `IsDefined` asks `defined?` about.
    pub defined: Vec<crate::ast::Expression>,
    /// The block and lambda literals `MakeBlock` makes Procs of.
    pub blocks: Vec<crate::ast::Expression>,
    /// The body of each block literal and what it compiles to, which every
    /// block the literal makes shares.
    pub block_bodies: Vec<SharedBody>,
    /// The statements of class and module bodies `BodyStatement` and
    /// `ModuleBlockStatement` hand to the body's rules.
    pub body_statements: Vec<crate::ast::Statement>,
    /// The definitions `Define` makes.
    pub definitions: Vec<Definition>,
    /// The `when` and `in` arms of `case` expressions, which `CaseArm` tests.
    pub case_arms: Vec<CaseArm>,
    /// The patterns of `case`/`when` and `case`/`in` arms, which `WhenArm`
    /// and `InArm` test, each with the arm's guard and where the `case` was
    /// written.
    pub pattern_arms: Vec<PatternArm>,
    /// The `when` clauses of each `case`/`when`, which are warned about when
    /// two are written the same, with where the `case` was written.
    pub when_lists: Vec<(Vec<crate::ast::MatchCase>, Position)>,
    /// The `when` arms written with literals that `WhenDispatch` goes to
    /// by value.
    pub when_tables: Vec<WhenTable>,
    /// Where each flip-flop written as a condition was written.
    pub flip_flops: Vec<Position>,
    /// The patterns `MatchPattern` matches, each with whether a value it does
    /// not match is refused, as `=>` refuses one.
    pub patterns: Vec<(crate::ast::MatchPattern, bool)>,
    pub handlers: Vec<Handler>,
    pub rescue_clauses: Vec<RescueClause>,
    /// How many errors the unit's handlers keep at once.
    pub error_slots: usize,
    /// How many registers the unit's instructions name.
    pub register_count: usize,
    /// Where a method body that nothing reads a local of by name holds its
    /// locals, in registers after its temporaries.
    pub local_registers: Option<LocalRegisters>,
    /// The same body compiled to hold its locals in registers, which a
    /// call entering the method plainly runs.
    pub registers_form: Option<Box<Unit>>,
}

/// The registers a method body holds its locals in: the local in slot `n`
/// is in register `first + n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalRegisters {
    pub first: usize,
    /// Each local that stands for a parameter, as its slot and the
    /// parameter's place among the names the body was compiled with.
    pub parameters: Vec<(usize, usize)>,
    /// Whether the body makes no call by name, which lets a plain call run
    /// it with its method frame unpushed.
    pub frame_unpushed: bool,
    /// Whether the body only moves values, loads literals, does arithmetic
    /// and comparisons, branches and returns, which lets a plain call enter
    /// it without a running-method, constant-nesting or class-variable
    /// entry.
    pub records_unpushed: bool,
    /// Whether the body reads no more than `records_unpushed` allows, the
    /// constants its nesting holds and its block through `yield`, which lets
    /// a plain call enter it without a running-method or class-variable
    /// entry.
    pub running_unpushed: bool,
}

impl Unit {
    /// The form of the body a call entering the method plainly runs.
    pub fn plain_form(&self) -> &Unit {
        self.registers_form.as_deref().unwrap_or(self)
    }

    /// How many registers hold values for one statement at a time, the
    /// locals held in registers coming after them.
    pub fn temporary_count(&self) -> usize {
        self.local_registers
            .as_ref()
            .map_or(self.register_count, |locals| locals.first)
    }
}

/// The statement an instruction starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatementStart {
    /// The statement's place in the body, counting from 0, for a statement
    /// of the body itself rather than one inside a branch or a loop.
    pub index: Option<u32>,
    /// The statement's own position, which its line event reports.
    pub position: Position,
    /// The registers below this one hold values the statement is part of
    /// computing, and the ones from here on hold nothing yet.
    pub live: u32,
    pub kind: StartKind,
}

/// What happens as a statement starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartKind {
    /// A line event, signals, a due collection, the thread's turn, and the
    /// line's coverage. A `begin` is no line event, since the statements in
    /// it are.
    Statement { line_event: bool },
    /// The last statement of a method body or a `begin` clause, which
    /// answers the value: a line event, unless the statement is a `begin`,
    /// and the line's coverage.
    Terminal { line_event: bool },
    /// An expression statement in a branch of an `if` written as an
    /// expression: the line's coverage when it is not the line the branch
    /// belongs to.
    InBranch { enclosing_line: u32 },
    /// A statement of a class or module body: the line's coverage, and when
    /// `runs`, what an ordinary statement does as it starts.
    BodyStatement { runs: bool },
    /// A statement written on the line the one before it in the same list
    /// starts on, as `a = 1; b = 2` writes the second: what an ordinary
    /// statement does as it starts, with no line event and no count for the
    /// line, which the statement before it counted. The last statement of a
    /// method body or a `begin` clause, `terminal`, does none of it.
    SameLine { terminal: bool },
}

/// The source position of each instruction, as its line, its column, and
/// its offset with whether it is the prelude's in the offset's top bit.
#[derive(Debug, Default)]
pub struct Positions(Vec<[u32; 3]>);

/// The bit of a held offset that says the position is the prelude's.
const PRELUDE_BIT: u32 = 1 << 31;

/// A position as its line, its column, and its offset with the prelude bit.
fn packed(position: Position) -> [u32; 3] {
    assert!(
        position.offset < PRELUDE_BIT,
        "a source under two gigabytes"
    );
    let prelude = if position.prelude { PRELUDE_BIT } else { 0 };
    [position.line, position.column, position.offset | prelude]
}

fn unpacked([line, column, offset]: [u32; 3]) -> Position {
    Position {
        line,
        column,
        offset: offset & !PRELUDE_BIT,
        prelude: offset & PRELUDE_BIT != 0,
    }
}

impl Positions {
    /// The position of the instruction at `at`.
    pub fn at(&self, at: usize) -> Position {
        unpacked(self.0[at])
    }

    pub fn push(&mut self, position: Position) {
        self.0.push(packed(position));
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The place in the source an error is pointed at, and the method or
/// variable name there, which `ErrorSpots::name_of` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErrorSpot {
    pub start: Position,
    name: u32,
}

/// What an `ErrorSpot` with no name holds for one.
const NO_NAME: u32 = u32::MAX;

/// The statement each instruction starts, kept for the instructions that
/// start one, which are a few of them.
#[derive(Debug, Default)]
pub struct StatementStarts {
    /// For each instruction, where in `starts` the statement it starts is,
    /// or `STARTS_NONE`.
    places: Vec<u32>,
    starts: Vec<(u32, Option<StatementStart>)>,
    /// How many of `starts` are statements of the body itself.
    of_the_body: usize,
}

const STARTS_NONE: u32 = u32::MAX;

impl StatementStarts {
    /// The statement the instruction at `at` starts, if it is an instruction.
    pub fn get(&self, at: usize) -> Option<&Option<StatementStart>> {
        self.places.get(at).map(|&place| self.start_at(place))
    }

    /// The statement each instruction starts, in order.
    pub fn iter(&self) -> impl Iterator<Item = &Option<StatementStart>> {
        self.places.iter().map(|&place| self.start_at(place))
    }

    fn start_at(&self, place: u32) -> &Option<StatementStart> {
        match place {
            STARTS_NONE => &None,
            place => &self.starts[place as usize].1,
        }
    }

    fn set(&mut self, at: usize, start: StatementStart) {
        if start.index.is_some() {
            self.of_the_body += 1;
        }
        match self.places[at] {
            STARTS_NONE => {
                self.places[at] = self.starts.len() as u32;
                self.starts.push((at as u32, Some(start)));
            }
            place => {
                let held = &mut self.starts[place as usize].1;
                if held.is_some_and(|held| held.index.is_some()) {
                    self.of_the_body -= 1;
                }
                *held = Some(start);
            }
        }
    }
}

impl std::ops::Index<usize> for StatementStarts {
    type Output = Option<StatementStart>;

    fn index(&self, at: usize) -> &Option<StatementStart> {
        self.start_at(self.places[at])
    }
}

/// Where an error each instruction raises is pointed at, kept for the
/// instructions that have a spot, in the order of the instructions.
#[derive(Debug, Default)]
pub struct ErrorSpots {
    /// The runs of instructions that share a spot, in order. An instruction
    /// in no run has no spot.
    runs: Vec<SpotRun>,
    /// How many instructions have had their spot set.
    covered: u32,
    /// The names the spots hold, each once.
    names: Vec<Box<str>>,
    /// Where each name is in `names`, while the unit is compiled.
    named: std::collections::HashMap<Box<str>, u32>,
}

/// The instructions from `from` up to `to`, and the spot they share, with
/// its position held as `Positions` holds one.
#[derive(Debug, Clone, Copy)]
struct SpotRun {
    from: u32,
    to: u32,
    start: [u32; 3],
    name: u32,
}

impl ErrorSpots {
    /// A spot at `start` naming `name`, held among these spots' names.
    pub fn spot(&mut self, start: Position, name: Option<&str>) -> ErrorSpot {
        let name = match name {
            None => NO_NAME,
            Some(name) => match self.named.get(name) {
                Some(&held) => held,
                None => {
                    let held = self.names.len() as u32;
                    self.names.push(name.into());
                    self.named.insert(name.into(), held);
                    held
                }
            },
        };
        ErrorSpot { start, name }
    }

    /// The method or variable name `spot` points at.
    pub fn name_of(&self, spot: &ErrorSpot) -> Option<&str> {
        self.names.get(spot.name as usize).map(|name| &**name)
    }

    /// Give the instruction at `at`, the one after the last given one, its
    /// spot.
    pub fn set(&mut self, at: usize, spot: Option<ErrorSpot>) {
        let at = at as u32;
        assert_eq!(at, self.covered, "spots are given in instruction order");
        self.covered = at + 1;
        let Some(spot) = spot else {
            return;
        };
        let start = packed(spot.start);
        match self.runs.last_mut() {
            Some(run) if run.to == at && run.start == start && run.name == spot.name => {
                run.to = at + 1;
            }
            _ => self.runs.push(SpotRun {
                from: at,
                to: at + 1,
                start,
                name: spot.name,
            }),
        }
    }

    /// The spot of the instruction at `at`.
    pub fn get(&self, at: usize) -> Option<ErrorSpot> {
        let at = at as u32;
        let place = self.runs.partition_point(|run| run.from <= at);
        let run = self.runs.get(place.checked_sub(1)?)?;
        (at < run.to).then(|| ErrorSpot {
            start: unpacked(run.start),
            name: run.name,
        })
    }
}

/// The Symbol a `LoadSymbol` made last, with the source encoding it was made
/// under.
pub type SymbolCache = std::cell::RefCell<Option<(Option<String>, Object)>>;

/// A local, instance variable, constant, global, or literal text an
/// instruction names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    /// Whether this is a bare name read ahead of the first assignment to the
    /// local of that name, which makes it a call of the method of that name
    /// however often the assignment has run.
    pub read_before_assignment: bool,
}

impl Name {
    pub fn new(text: &str) -> Name {
        Name {
            text: text.to_string(),
            read_before_assignment: false,
        }
    }
}

/// How a call's receiver was written, which decides whether a private
/// method can be called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Receiver {
    /// The keyword `self`.
    SelfKeyword,
    /// The identifier `self`.
    SelfName,
    /// A value an operator assignment read, sent the method as `send` would
    /// send it.
    Sent,
    /// Any other expression.
    Other,
}

/// A block literal's body and what it compiles to.
#[derive(Debug, Clone)]
pub struct SharedBody {
    pub body: crate::ast::Body,
    pub unit: crate::vm::units::UnitSlot,
    pub kept: std::rc::Rc<crate::vm::block_reuse::KeptBlock>,
    /// The locals of the scope the literal was written in that its body
    /// names, which every block it makes shares.
    pub outer_locals: std::rc::Rc<Vec<(String, bool)>>,
    /// The places the last block the literal made was written within, with
    /// the places of the code it was made in and its file, which the next
    /// block made in the same code shares.
    pub places: std::cell::RefCell<Option<KeptPlaces>>,
    /// The local names the last block the literal made could see, which the
    /// next block shares when it sees the same ones.
    pub reserved_names: std::cell::RefCell<Option<std::rc::Rc<Vec<String>>>>,
    /// The file the last block the literal made was written in, which the
    /// next block written there shares.
    pub file: std::cell::RefCell<Option<std::rc::Rc<str>>>,
    /// The origin of the last block the literal made, which the next block
    /// made in the same place shares.
    pub origin: std::cell::RefCell<Option<std::rc::Rc<crate::object::BlockOrigin>>>,
}

/// The places a block was written within, kept with what they were made
/// from.
#[derive(Debug, Clone)]
pub struct KeptPlaces {
    pub enclosing: Option<crate::object::CodePlaces>,
    pub file: String,
    pub made: crate::object::CodePlaces,
}

/// What a `Call` instruction calls.
#[derive(Debug, Clone)]
pub struct CallSite {
    pub name: String,
    /// How many registers after the receiver hold the arguments, when they
    /// are not gathered in an argument list.
    pub argument_count: usize,
    pub receiver: Receiver,
    /// Whether the arguments are gathered in the argument list
    /// `StartArguments` began, for a call with `*`, `**`, or `&` among them.
    pub arguments_in_list: bool,
    /// Whether a block written on the call is in the register after the
    /// arguments, or after the receiver when the arguments are in a list.
    pub has_block: bool,
    /// Whether the call was written with arguments, which a call without a
    /// receiver decides its route by.
    pub written_with_arguments: bool,
    /// Whether one of the arguments is `**value`.
    pub keyword_splat: bool,
    /// For `super`: whether it is bare, passing the running method's own
    /// arguments.
    pub forwards_arguments: bool,
    /// Whether one of the arguments is `&block`.
    pub block_argument: bool,
    /// Whether the call is `send`, `__send__`, or `public_send` with a
    /// Symbol written as its first argument.
    pub sends_literal_name: bool,
    pub cache: std::rc::Rc<crate::bytecode::call_cache::CallCache>,
    /// The root scope, by its address and version, last found to bind no
    /// name the call's, which a call written without a receiver reads.
    pub root_lacks_name: std::cell::Cell<(usize, u64)>,
    /// When no scope was last found to hold the call's name.
    pub name_unbound: crate::scope::UnboundNameNote,
    /// The keywords written as `name: value` pairs, when every keyword the
    /// call passes is written that way. The last argument's register is
    /// then left empty, and the pairs are in the registers of the shape.
    pub keywords: Option<KeywordArguments>,
    /// Whether `name` is a Kernel function auto-invoked when named bare.
    pub names_auto_invoked_native: bool,
}

/// The `name: value` keywords a call passes, written with a Symbol for each
/// name and no `**`.
#[derive(Debug, Clone)]
pub struct KeywordArguments {
    /// Where in `Unit::hashes` the pairs' registers are, a Symbol and its
    /// value for each keyword.
    pub shape: usize,
    /// Each keyword's name, in the order the call wrote them.
    pub names: Vec<String>,
    /// The method these keywords were last matched to the parameters of,
    /// and the match, which is `None` for a method they are handed to in a
    /// Hash.
    pub matched: std::cell::RefCell<Option<KeywordMatch>>,
}

/// Which of a call's keywords gives each keyword parameter of a method its
/// value.
#[derive(Debug, Clone)]
pub struct KeywordMatch {
    pub method: std::rc::Weak<crate::object::Method>,
    pub sources: Option<KeywordSources>,
}

/// For each keyword parameter of a method, in the order it declares them,
/// which of the call's keywords gives its value, or `None` for one left to
/// its default.
pub type KeywordSources = std::rc::Rc<[Option<usize>]>;

impl CallSite {
    pub fn new(name: &str, argument_count: usize, receiver: Receiver) -> CallSite {
        CallSite {
            name: name.to_string(),
            argument_count,
            receiver,
            arguments_in_list: false,
            has_block: false,
            written_with_arguments: argument_count > 0,
            keyword_splat: false,
            forwards_arguments: false,
            block_argument: false,
            sends_literal_name: false,
            cache: Default::default(),
            root_lacks_name: Default::default(),
            name_unbound: Default::default(),
            keywords: None,
            names_auto_invoked_native: crate::vm::eval::AUTO_INVOKED_NATIVES.contains(&name),
        }
    }

    /// The register holding the call's block, counted from the receiver's.
    pub fn block_offset(&self) -> usize {
        if self.arguments_in_list {
            1
        } else {
            1 + self.argument_count
        }
    }
}

/// The pattern and flags of a Regexp literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexLiteral {
    pub pattern: String,
    pub flags: String,
}

/// The registers a `NewHash` reads, from `first` on, one entry after the
/// other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashShape {
    pub first: usize,
    pub entries: Vec<HashEntry>,
}

/// One entry of a Hash literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HashEntry {
    /// A key and its value, in two registers.
    Pair {
        key_position: Position,
        value_line: usize,
        /// Whether the key was written as a literal, the only keys a
        /// duplicate is warned about for.
        literal_key: bool,
    },
    /// `**value`, in one register.
    Spread { position: Position },
}

impl HashEntry {
    /// How many registers the entry reads.
    pub fn register_count(&self) -> usize {
        match self {
            HashEntry::Pair { .. } => 2,
            HashEntry::Spread { .. } => 1,
        }
    }
}

/// One piece of an interpolated String.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    /// A hole, whose value is in `register` and whose text, from `ToText`,
    /// is in the register after it.
    Value {
        register: usize,
        position: Position,
    },
}

/// An assignment target, with the registers holding what was evaluated
/// ahead of the value.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A variable or a bare constant, which needs nothing evaluated first.
    Named(crate::ast::Expression),
    /// `receiver.reader = value`, or `receiver&.reader = value` when `safe`.
    Setter {
        receiver: usize,
        reader: String,
        safe: bool,
        names_self: bool,
        position: Position,
    },
    /// `receiver[subscripts] = value`, the subscripts in the `count`
    /// registers from `first`, or the elements of the Array in `first` when
    /// `spread`. `sends` is set for the forms that always write through a
    /// `[]=` call.
    Subscript {
        receiver: usize,
        first: usize,
        count: usize,
        spread: bool,
        sends: bool,
        position: Position,
    },
    /// `Namespace::Name = value`. `or_assigning` is set for `||=`, which
    /// reads a constant not defined yet as nil.
    ScopedConstant {
        namespace: usize,
        name: String,
        or_assigning: bool,
        position: Position,
    },
    /// `(a, b)` among the targets of a multiple assignment.
    Group(Vec<Target>, Position),
    /// `*rest` among the targets of a multiple assignment.
    Splat(Box<Target>),
}

/// The targets of a multiple assignment, and whether the right-hand side
/// was one value, which is spread across them, rather than several.
#[derive(Debug, Clone, PartialEq)]
pub struct MultipleAssignment {
    pub targets: Vec<Target>,
    pub lone_value: bool,
    pub position: Position,
}

/// What a `Define` instruction defines.
#[derive(Debug, Clone, PartialEq)]
pub enum Definition {
    /// A `def`, `alias`, `include`, or `extend` statement, which evaluates
    /// nothing the program wrote.
    Statement(crate::ast::Statement),
    /// A `class` statement, with the registers holding its namespace and
    /// its superclass written as an expression, evaluated already.
    Class {
        statement: crate::ast::Statement,
        namespace: Option<usize>,
        superclass: Option<usize>,
    },
    /// A `module` statement, with the register holding its namespace.
    Module {
        statement: crate::ast::Statement,
        namespace: Option<usize>,
    },
    /// `class << target; body; end`, with the target in a register.
    SingletonClass {
        target: usize,
        body: crate::ast::Body,
        position: Position,
    },
    /// An `attr_reader`, `attr_writer`, or `attr_accessor` statement run
    /// outside a class body, as a call on `self`, with the attribute names
    /// in the Array in `names`.
    Attributes {
        method: &'static str,
        names: usize,
        position: Position,
    },
}

/// The leading `when` arms of a `case` statement written with Integer and
/// Symbol literals: the instruction each value's first arm starts its body
/// at, and the instruction testing goes on at when the value is none of
/// them.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct WhenTable {
    pub integers: crate::fast_hash::NameMap<i64, u16>,
    pub symbols: crate::fast_hash::NameMap<String, u16>,
    pub otherwise: u16,
}

/// One arm of a `case`/`when` or `case`/`in` statement.
#[derive(Debug, Clone, PartialEq)]
pub struct PatternArm {
    pub pattern: crate::ast::MatchPattern,
    pub guard: Option<crate::ast::Expression>,
    pub case_position: Position,
    pub index: usize,
}

/// One arm of a `case` expression: its pattern and guard, where the arm
/// and the `case` were written, and its number among the arms.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseArm {
    pub pattern: crate::ast::MatchPattern,
    pub guard: Option<crate::ast::Expression>,
    pub position: Position,
    pub case_position: Position,
    pub index: usize,
    /// The line coverage counts when the arm's body runs, when the body
    /// does not count its own lines.
    pub counted_line: Option<usize>,
}

/// Instructions from `start` up to `end` that raise an error go to
/// `target`, as `kind` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handler {
    pub start: usize,
    pub end: usize,
    pub target: usize,
    /// The register the exception a `rescue` catches is put in.
    pub register: usize,
    pub kind: HandlerKind,
    /// What the run had open where the covered instructions begin, which
    /// it goes back to before going to `target`.
    pub open: OpenAtHandler,
}

/// What a handler does with an error raised in its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerKind {
    /// Catch an error a `rescue` can catch, putting its exception in the
    /// register and the error in the error slot, and pass any other on.
    Rescue { slot: usize },
    /// Catch every error, keeping it in the error slot for `Reraise` once
    /// the `ensure` clause has run.
    Ensure { slot: usize },
    /// Catch every error, keeping it in the error slot for `Reraise` once
    /// the code at `target` has closed what the covered instructions opened,
    /// with `$!` left as it is.
    Cleanup { slot: usize },
    /// Pass every error on, after giving an exception raised in a rescue
    /// body the exception being handled, in `handled`, as its cause, and
    /// putting `$!` back to what `standing` holds. In the expression form
    /// of `begin`, `$!` names what was raised instead.
    RescueBody {
        handled: usize,
        standing: usize,
        expression_form: bool,
    },
}

/// The argument lists, call routes, scopes, and loops a run has open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpenAtHandler {
    pub lists: usize,
    pub routes: usize,
    pub scopes: usize,
    pub loops: usize,
}

impl Handler {
    /// A handler that catches what a `rescue` can, with nothing open.
    pub fn rescue(start: usize, end: usize, target: usize, register: usize) -> Handler {
        Handler {
            start,
            end,
            target,
            register,
            kind: HandlerKind::Rescue { slot: 0 },
            open: OpenAtHandler::default(),
        }
    }
}

/// A `rescue` clause of a compiled `begin`: the clause itself, and whether
/// the `begin` is the expression form.
#[derive(Debug, Clone, PartialEq)]
pub struct RescueClause {
    pub clause: crate::ast::RescueClause,
    pub expression_form: bool,
}

/// Each table answers the index of the entry it adds. An index past 65,535
/// is named by an `Extend` before the instruction.
impl Unit {
    pub fn new() -> Unit {
        Unit::default()
    }

    /// Give back the room the tables grew into while the unit was compiled.
    pub fn shrink_to_fit(&mut self) {
        tighten(&mut self.instructions);
        tighten(&mut self.positions.0);
        tighten(&mut self.statement_starts.places);
        tighten(&mut self.statement_starts.starts);
        tighten(&mut self.error_spots.runs);
        tighten(&mut self.error_spots.names);
        self.error_spots.named = std::collections::HashMap::new();
        tighten(&mut self.constants);
        tighten(&mut self.names);
        tighten(&mut self.constant_caches);
        tighten(&mut self.scoped_constant_caches);
        tighten(&mut self.slot_caches);
        tighten(&mut self.symbol_caches);
        tighten(&mut self.frozen_string_caches);
        tighten(&mut self.locals);
        tighten(&mut self.call_sites);
        tighten(&mut self.regexes);
        tighten(&mut self.hashes);
        tighten(&mut self.interpolations);
        tighten(&mut self.targets);
        tighten(&mut self.multiple_assignments);
        tighten(&mut self.defined);
        tighten(&mut self.blocks);
        tighten(&mut self.block_bodies);
        tighten(&mut self.body_statements);
        tighten(&mut self.definitions);
        tighten(&mut self.case_arms);
        tighten(&mut self.pattern_arms);
        tighten(&mut self.when_lists);
        tighten(&mut self.when_tables);
        tighten(&mut self.flip_flops);
        tighten(&mut self.patterns);
        tighten(&mut self.handlers);
        tighten(&mut self.rescue_clauses);
    }

    /// Add an instruction, answering where it is.
    pub fn emit(&mut self, instruction: Instruction, position: Position) -> usize {
        self.instructions.push(instruction);
        self.positions.push(position);
        self.statement_starts.places.push(STARTS_NONE);
        self.instructions.len() - 1
    }

    /// Add an instruction that starts a statement, answering where it is.
    pub fn emit_statement(&mut self, instruction: Instruction, position: Position) -> usize {
        let at = self.emit(instruction, position);
        self.start_statement(at, position);
        at
    }

    /// Mark the instruction at `at` as the start of the next statement of
    /// the body, written at `position`.
    pub fn start_statement(&mut self, at: usize, position: Position) {
        let index = self.statement_starts.of_the_body;
        self.statement_starts.set(
            at,
            StatementStart {
                index: Some(index as u32),
                position,
                live: 1,
                kind: StartKind::Statement { line_event: true },
            },
        );
    }

    /// Mark what happens as the statement starting at `at` starts.
    pub fn set_start_kind(&mut self, at: usize, kind: StartKind) {
        if let Some(start) = self.statement_starts[at] {
            self.statement_starts
                .set(at, StatementStart { kind, ..start });
        }
    }

    /// Mark the instruction at `at` as the start of a statement inside a
    /// branch or a loop, with registers from `live` on holding nothing yet.
    pub fn start_inner_statement(&mut self, at: usize, position: Position, live: usize) {
        self.statement_starts.set(
            at,
            StatementStart {
                index: None,
                position,
                live: live as u32,
                kind: StartKind::Statement { line_event: true },
            },
        );
    }

    /// Where the statement of the body numbered `index` starts.
    pub fn statement_at(&self, index: usize) -> Option<usize> {
        self.statement_starts
            .starts
            .iter()
            .find(|(_, start)| start.is_some_and(|start| start.index == Some(index as u32)))
            .map(|(at, _)| *at as usize)
    }

    /// Give a register count of at least `count`.
    pub fn use_registers(&mut self, count: usize) {
        self.register_count = self.register_count.max(count);
    }

    pub fn constant(&mut self, value: Object) -> usize {
        self.constants.push(value);
        self.constants.len() - 1
    }

    pub fn name(&mut self, name: Name) -> usize {
        self.names.push(name);
        self.constant_caches.push(Default::default());
        self.scoped_constant_caches.push(Default::default());
        self.slot_caches.push(Default::default());
        self.symbol_caches.push(Default::default());
        self.frozen_string_caches.push(Default::default());
        self.names.len() - 1
    }

    /// The number of the local named `text`, adding it the first time.
    pub fn local(&mut self, text: &str) -> usize {
        match self.locals.iter().position(|held| held.text == text) {
            Some(at) => at,
            None => {
                self.locals.push(Name::new(text));
                self.locals.len() - 1
            }
        }
    }

    pub fn call_site(&mut self, site: CallSite) -> usize {
        self.call_sites.push(site);
        self.call_sites.len() - 1
    }

    pub fn regex(&mut self, regex: RegexLiteral) -> usize {
        self.regexes.push(regex);
        self.regexes.len() - 1
    }

    pub fn hash(&mut self, shape: HashShape) -> usize {
        self.hashes.push(shape);
        self.hashes.len() - 1
    }

    pub fn interpolation(&mut self, pieces: Vec<Piece>) -> usize {
        self.interpolations.push(pieces);
        self.interpolations.len() - 1
    }

    pub fn target(&mut self, target: Target) -> usize {
        self.targets.push(target);
        self.targets.len() - 1
    }

    pub fn multiple_assignment(&mut self, shape: MultipleAssignment) -> usize {
        self.multiple_assignments.push(shape);
        self.multiple_assignments.len() - 1
    }

    pub fn defined_expression(&mut self, expression: crate::ast::Expression) -> usize {
        self.defined.push(expression);
        self.defined.len() - 1
    }

    pub fn block(&mut self, literal: crate::ast::Expression) -> usize {
        let (body, outer_locals) = match &literal {
            crate::ast::Expression::Lambda {
                body, outer_locals, ..
            } => (body.clone(), (**outer_locals).clone()),
            _ => (crate::ast::Body::from([]), Vec::new()),
        };
        self.block_bodies.push(SharedBody {
            body,
            unit: Default::default(),
            kept: Default::default(),
            outer_locals: std::rc::Rc::new(outer_locals),
            places: Default::default(),
            reserved_names: Default::default(),
            file: Default::default(),
            origin: Default::default(),
        });
        self.blocks.push(literal);
        self.blocks.len() - 1
    }

    pub fn pattern(&mut self, pattern: crate::ast::MatchPattern, refuses: bool) -> usize {
        self.patterns.push((pattern, refuses));
        self.patterns.len() - 1
    }

    pub fn body_statement(&mut self, statement: crate::ast::Statement) -> usize {
        self.body_statements.push(statement);
        self.body_statements.len() - 1
    }

    pub fn definition(&mut self, definition: Definition) -> usize {
        self.definitions.push(definition);
        self.definitions.len() - 1
    }

    pub fn case_arm(&mut self, arm: CaseArm) -> usize {
        self.case_arms.push(arm);
        self.case_arms.len() - 1
    }

    pub fn pattern_arm(&mut self, arm: PatternArm) -> usize {
        self.pattern_arms.push(arm);
        self.pattern_arms.len() - 1
    }

    pub fn when_list(&mut self, cases: Vec<crate::ast::MatchCase>, position: Position) -> usize {
        self.when_lists.push((cases, position));
        self.when_lists.len() - 1
    }

    pub fn when_table(&mut self, table: WhenTable) -> usize {
        self.when_tables.push(table);
        self.when_tables.len() - 1
    }

    pub fn flip_flop(&mut self, position: Position) -> usize {
        self.flip_flops.push(position);
        self.flip_flops.len() - 1
    }

    pub fn handler(&mut self, handler: Handler) {
        self.handlers.push(handler);
    }

    /// The handlers covering the instruction at `at`, the innermost first.
    pub fn handlers_for(&self, at: usize) -> Vec<&Handler> {
        let mut covering: Vec<&Handler> = self
            .handlers
            .iter()
            .filter(|handler| handler.start <= at && at < handler.end)
            .collect();
        covering.sort_by_key(|handler| handler.end - handler.start);
        covering
    }

    pub fn rescue_clause(&mut self, clause: RescueClause) -> usize {
        self.rescue_clauses.push(clause);
        self.rescue_clauses.len() - 1
    }

    /// A slot an error is kept in while a handler deals with it.
    pub fn error_slot(&mut self) -> usize {
        self.error_slots += 1;
        self.error_slots - 1
    }
}
