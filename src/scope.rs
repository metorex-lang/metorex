// Scope and variable management for Metorex
// This module implements lexical scoping with scope chain traversal

use crate::object::Object;
use crate::object::View;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

thread_local! {
    static LAST_VERSION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static CAPITALIZED_LOCALS_BOUND: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Every name a scope, frame, or block's captures on this thread has
    /// held, apart from `self`.
    static NAMES_EVER_BOUND: RefCell<indexmap::IndexSet<Box<str>, crate::fast_hash::NameHashing>> =
        RefCell::new(indexmap::IndexSet::default());
}

/// A name looked for among names held, compared with `same_name`.
#[derive(Hash)]
struct Spelled<'a>(&'a str);

impl indexmap::Equivalent<Box<str>> for Spelled<'_> {
    fn equivalent(&self, held: &Box<str>) -> bool {
        same_name(held, self.0)
    }
}

/// Whether `name` is one every method call binds, which is taken as held
/// without being noted.
fn bound_by_every_call(name: &str) -> bool {
    matches!(name, SELF | BLOCK_GIVEN | BLOCK)
}

/// Note `name` among the names a scope on this thread has held.
fn note_name_held(name: &str) {
    if bound_by_every_call(name) {
        return;
    }
    NAMES_EVER_BOUND.with(|names| {
        let mut names = names.borrow_mut();
        if !names.contains(&Spelled(name)) {
            names.insert(Box::from(name));
        }
    });
}

/// Whether no scope on this thread has held `name`, so none binds it.
fn never_bound(name: &str) -> bool {
    !bound_by_every_call(name)
        && NAMES_EVER_BOUND.with(|names| !names.borrow().contains(&Spelled(name)))
}

/// How many names scopes on this thread had held when a call site last
/// found its name held by none. Names are only ever added to those held, so
/// while their count stays the same the name is still held by none.
#[derive(Debug, Default, Clone)]
pub struct UnboundNameNote(std::cell::Cell<usize>);

/// `never_bound`, answered from `note` while no scope has come to hold a
/// name it had not held before, and noted there when `name` is held by
/// none.
pub fn never_bound_noting(name: &str, note: &UnboundNameNote) -> bool {
    let held = NAMES_EVER_BOUND.with(|names| names.borrow().len()) + 1;
    if note.0.get() == held {
        return true;
    }
    let unbound = never_bound(name);
    if unbound {
        note.0.set(held);
    }
    unbound
}

/// How many times a scope on this thread has come to hold a local whose
/// name could also name a constant. While it stays the same, a constant
/// read that found no such local finds none again.
pub fn capitalized_locals_bound() -> u64 {
    CAPITALIZED_LOCALS_BOUND.with(std::cell::Cell::get)
}

/// Count `name` among `capitalized_locals_bound` when it could name a
/// constant.
fn note_bound(name: &str) {
    note_name_held(name);
    if crate::class::names_a_constant(name) {
        count_capitalized_local();
    }
}

fn count_capitalized_local() {
    CAPITALIZED_LOCALS_BOUND.with(|bound| bound.set(bound.get() + 1));
}

/// A version no scope on this thread has had, which is what lets a scope
/// be told by its address and version from one that took its place. A list
/// of closed-over names takes one as the number it is told by.
fn next_version() -> u64 {
    LAST_VERSION.with(|last| {
        last.set(last.get() + 1);
        last.get()
    })
}

/// The name a scope binds the receiver under.
pub(crate) const SELF: &str = "self";

/// The names a method's scope binds the block its call was given under, and
/// whether it was given one.
pub const BLOCK: &str = "__block__";
pub const BLOCK_GIVEN: &str = "block_given?";

thread_local! {
    /// The cell `block_given?` reads in every scope holding a block, which
    /// nothing writes.
    static BLOCK_GIVEN_CELL: Rc<RefCell<Object>> = Rc::new(RefCell::new(Object::Bool(true)));
}

/// How many bindings an emptied scope keeps for `define_named`.
const SPARE_BINDINGS: usize = 64;

/// Represents a single scope in the scope chain
/// Each scope can have a parent scope, forming a chain for variable lookup
#[derive(Debug)]
pub struct Scope {
    /// Variable storage: maps variable names to shared mutable references
    /// This allows closures to mutate captured variables
    /// The names this scope binds, in the order they were first bound.
    variables: crate::fast_hash::NameIndexMap<String, Rc<RefCell<Object>>>,

    /// Reference to the parent scope (None for global scope)
    parent: Option<Rc<RefCell<Scope>>>,

    /// Whether this scope is a method boundary. A method body cannot see the
    /// caller's locals, so `local_variables` stops here.
    is_method_boundary: bool,

    /// Names carried in from a Binding, in the order that Binding reported
    /// them. Code run through a Binding names its own locals first and these
    /// after, which is the order Ruby reports them in.
    inherited_names: Vec<String>,

    /// Names bound without the program declaring them, which are not locals
    /// of this scope and so are left out of `local_variables`.
    hidden_names: HashSet<String>,

    /// Names bound ahead of the assignment that introduces them, the way
    /// Ruby's parser reserves a local for the rest of the body. A block
    /// written before that assignment does not close over one of these:
    /// Ruby's local does not exist yet where the block was written.
    hoisted_names: std::collections::HashSet<String, crate::fast_hash::NameHashing>,

    /// The names a block closed over where it was written, shared with every
    /// call of the block. They are read and written through, after this
    /// scope's own names and before its parent's, and are not locals of this
    /// scope.
    captured: Option<CapturedNames>,
    /// The locals listed where a block was written, in the order listed
    /// there, which `local_variables` lists in the block though the ones
    /// assigned after it cannot be read in it.
    reserved: Rc<Vec<String>>,
    /// The names and cells of bindings an earlier use of this scope let go
    /// of, which nothing else held, kept for `define_named` to bind again
    /// rather than allocate.
    spare_bindings: Vec<(String, Rc<RefCell<Object>>)>,
    /// Hoisted names an earlier use of this scope let go of, kept for
    /// `hoist` to use again rather than allocate.
    spare_names: Vec<String>,
    /// A number that changes, to one no scope has had, each time the names
    /// this scope binds, reserves, or captures change, which a kept block
    /// compares.
    version: u64,
    /// The locals of the method body running in this scope, held by their
    /// place in the body's list rather than by name.
    frame: Option<Rc<FrameLayout>>,
    /// What this scope holds for each of the frame's locals.
    frame_locals: RefCell<Vec<FrameLocal>>,
    /// How many of `variables` were bound before the frame's locals, which
    /// `local_variables` lists ahead of them.
    bound_before_frame: usize,
    /// Cells of frame locals an earlier use of this scope let go of, which
    /// nothing else held, kept to bind frame locals again rather than
    /// allocate.
    spare_cells: Vec<Rc<RefCell<Object>>>,
    /// What this scope binds `self` to, which it holds apart from the
    /// names in `variables` and lists ahead of them.
    self_cell: Option<Rc<RefCell<Object>>>,
    /// Whether `variables` has held `self` since the scope was last emptied.
    self_in_variables: bool,
    /// The block a method's call was given, which the scope binds under
    /// `BLOCK` apart from `variables`, with `BLOCK_GIVEN` reading
    /// `given_cell`, and lists after `self`.
    block_cell: Option<Rc<RefCell<Object>>>,
    given_cell: Option<Rc<RefCell<Object>>>,
}

/// A method's parameters, in the order they were written, and then the
/// locals its body assigns, with where its unit's slots stand among them.
#[derive(Debug)]
pub struct FrameLayout {
    names: Box<[Rc<str>]>,
    /// The place of the local in each of the unit's slots, or `NO_PLACE`
    /// for one the scope binds by name.
    place_of_slot: Box<[u32]>,
    places: std::cell::OnceCell<crate::fast_hash::NameMap<Rc<str>, u32>>,
    /// Whether the method's positional parameters stand first, in order,
    /// once a binding of them has looked.
    parameters_lead: std::cell::OnceCell<bool>,
}

/// The place of a slot whose local the scope binds by name.
const NO_PLACE: u32 = u32::MAX;

impl FrameLayout {
    /// The layout of `names`, where `slots` names the local in each of the
    /// unit's slots that is one of them.
    pub fn new(names: Vec<String>, slots: &[Option<&str>]) -> Self {
        let place_of_slot = slots
            .iter()
            .map(|slot| {
                slot.and_then(|name| names.iter().position(|held| held == name))
                    .map_or(NO_PLACE, |place| place as u32)
            })
            .collect();
        for name in &names {
            note_name_held(name);
        }
        FrameLayout {
            names: names.iter().map(|name| Rc::from(name.as_str())).collect(),
            place_of_slot,
            places: std::cell::OnceCell::new(),
            parameters_lead: std::cell::OnceCell::new(),
        }
    }

    /// The place of the local in the unit's `slot`.
    pub fn place_for_slot(&self, slot: usize) -> Option<usize> {
        match self.place_of_slot.get(slot) {
            Some(&place) if place != NO_PLACE => Some(place as usize),
            _ => None,
        }
    }

    /// Where `name` sits among the locals.
    fn place_of(&self, name: &str) -> Option<usize> {
        if self.names.len() <= NAMES_FOUND_IN_ORDER {
            return self.names.iter().position(|held| &**held == name);
        }
        let places = self.places.get_or_init(|| {
            self.names
                .iter()
                .enumerate()
                .map(|(at, held)| (Rc::clone(held), at as u32))
                .collect()
        });
        places.get(name).map(|&at| at as usize)
    }

    /// Whether these locals start with `parameters`, each named once, in
    /// the order given.
    fn leads_with(&self, parameters: &[String]) -> bool {
        *self.parameters_lead.get_or_init(|| {
            parameters.len() <= self.names.len()
                && parameters.iter().zip(self.names.iter()).enumerate().all(
                    |(at, (parameter, held))| {
                        **held == **parameter && !parameters[..at].contains(parameter)
                    },
                )
        })
    }
}

/// What a scope holds for one of its frame's locals.
#[derive(Debug, Clone)]
enum FrameLocal {
    /// Nothing: the name is bound by name, or not at all.
    Unheld,
    /// Reserved for the assignment further down, reading nil, with the cell
    /// it reads from once something asked for one.
    Reserved(Option<Rc<RefCell<Object>>>),
    Bound(Rc<RefCell<Object>>),
}

/// A cell holding `value`, one of `spare` when it has one.
fn cell_holding(spare: &mut Vec<Rc<RefCell<Object>>>, value: Object) -> Rc<RefCell<Object>> {
    match spare.pop() {
        Some(cell) => {
            *cell.borrow_mut() = value;
            cell
        }
        None => Rc::new(RefCell::new(value)),
    }
}

/// Keep `cell` among `spare` for a later binding when nothing else holds
/// it and `spare` has room.
fn keep_spare_cell(spare: &mut Vec<Rc<RefCell<Object>>>, cell: Rc<RefCell<Object>>) {
    if spare.len() < SPARE_BINDINGS && Rc::strong_count(&cell) == 1 && Rc::weak_count(&cell) == 0 {
        *cell.borrow_mut() = Object::Nil;
        spare.push(cell);
    }
}

/// Empty `locals`, keeping the cells nothing else holds among `spare`.
fn keep_cells_of(locals: &mut Vec<FrameLocal>, spare: &mut Vec<Rc<RefCell<Object>>>) {
    for local in locals.drain(..) {
        if let FrameLocal::Bound(cell) | FrameLocal::Reserved(Some(cell)) = local {
            keep_spare_cell(spare, cell);
        }
    }
}

/// The cell of `local`, bound to one holding nil while it is reserved, or
/// None when it is unheld.
fn cell_of_local(local: &mut FrameLocal) -> Option<Rc<RefCell<Object>>> {
    match local {
        FrameLocal::Unheld => None,
        FrameLocal::Bound(cell) | FrameLocal::Reserved(Some(cell)) => Some(Rc::clone(cell)),
        FrameLocal::Reserved(None) => {
            let cell = Rc::new(RefCell::new(Object::Nil));
            *local = FrameLocal::Reserved(Some(Rc::clone(&cell)));
            Some(cell)
        }
    }
}

/// Write `value` to `local`, which ends its reservation, answering its cell
/// and whether the write ended one, or the value back when it is unheld.
fn write_local(
    local: &mut FrameLocal,
    value: Object,
    spare: &mut Vec<Rc<RefCell<Object>>>,
) -> Result<(Rc<RefCell<Object>>, bool), Object> {
    let cell = match local {
        FrameLocal::Unheld => return Err(value),
        FrameLocal::Bound(cell) => {
            note_callable_change(&cell.borrow(), &value);
            *cell.borrow_mut() = value;
            return Ok((Rc::clone(cell), false));
        }
        FrameLocal::Reserved(Some(cell)) => Rc::clone(cell),
        FrameLocal::Reserved(None) => cell_holding(spare, Object::Nil),
    };
    note_callable_change(&Object::Nil, &value);
    *cell.borrow_mut() = value;
    *local = FrameLocal::Bound(Rc::clone(&cell));
    Ok((cell, true))
}

/// End the reservation of `local`, answering whether that bound it, or None
/// when it is unheld.
fn unhoist_local(local: &mut FrameLocal, spare: &mut Vec<Rc<RefCell<Object>>>) -> Option<bool> {
    match local {
        FrameLocal::Unheld => None,
        FrameLocal::Bound(_) => Some(false),
        FrameLocal::Reserved(cell) => {
            let cell = cell
                .take()
                .unwrap_or_else(|| cell_holding(spare, Object::Nil));
            *local = FrameLocal::Bound(cell);
            Some(true)
        }
    }
}

/// What body frames let go of, which nothing else held, kept for the
/// next frames rather than allocated again.
#[derive(Debug, Default)]
pub struct FrameSpares {
    cells: Vec<Rc<RefCell<Object>>>,
    locals: Vec<Vec<FrameLocal>>,
    named: Vec<Vec<(String, Rc<RefCell<Object>>)>>,
    names: Vec<String>,
}

/// What a method's or a block's body binds while it runs with no `Scope`
/// of its own: the receiver, the block its call was given, its locals by
/// place, the names it closed over, and the parameters a block binds by
/// name. A `Scope` made for the body takes them over.
#[derive(Debug)]
pub struct BodyFrame {
    /// A method body's receiver. A block's is the `self` it closed over.
    receiver: Option<Object>,
    block: Option<Object>,
    layout: Option<Rc<FrameLayout>>,
    locals: RefCell<Vec<FrameLocal>>,
    captured: Option<CapturedNames>,
    /// The locals listed where a block was written, held for a block's
    /// body alone.
    reserved: Option<Rc<Vec<String>>>,
    /// The names a block's body binds by name, in the order bound.
    named: RefCell<Vec<(String, Rc<RefCell<Object>>)>>,
    /// Whether the method was handed a block literal the machine has not
    /// made into a `Block` yet, which `block_given?` counts as a block.
    block_unmade: bool,
    /// The registers the running body holds its locals in, by slot.
    registers: Option<HeldRegisters>,
}

/// The registers a running method body holds its locals in: the local in
/// slot `n` is at `first.add(n)`, for `count` locals.
#[derive(Debug, Clone, Copy)]
pub struct HeldRegisters {
    pub first: *const Object,
    pub count: usize,
}

impl HeldRegisters {
    /// The value of the local in `slot`.
    fn value(&self, slot: usize) -> Object {
        assert!(slot < self.count, "a slot among the held locals");
        // SAFETY: the run that set these registers on its frame takes them
        // off again before it frees or resizes them, so while the frame
        // holds them, they point at `count` live values.
        unsafe { (*self.first.add(slot)).clone() }
    }
}

/// Write each local `registers` holds to its place among `locals`, where
/// `layout` places them.
fn write_held(
    layout: &FrameLayout,
    registers: HeldRegisters,
    locals: &mut [FrameLocal],
    spare: &mut Vec<Rc<RefCell<Object>>>,
) {
    for slot in 0..registers.count {
        if let Some(local) = layout
            .place_for_slot(slot)
            .and_then(|place| locals.get_mut(place))
        {
            let _ = write_local(local, registers.value(slot), spare);
        }
    }
}

impl BodyFrame {
    /// The frame of a method body run on `receiver` with `block`, holding
    /// `layout`'s locals, each reserved for its assignment.
    pub fn new(
        receiver: Object,
        block: Option<Object>,
        layout: Option<&Rc<FrameLayout>>,
        spares: &mut FrameSpares,
    ) -> Self {
        Self::closing_over(receiver, block, layout, None, spares)
    }

    /// `new`, for a body that reads and writes `captured` through their
    /// cells, which its locals by place leave to them.
    pub fn closing_over(
        receiver: Object,
        block: Option<Object>,
        layout: Option<&Rc<FrameLayout>>,
        captured: Option<CapturedNames>,
        spares: &mut FrameSpares,
    ) -> Self {
        let mut locals = spares.locals.pop().unwrap_or_default();
        if let Some(layout) = layout {
            match &captured {
                Some(captured) => {
                    let held = captured.held_in(layout);
                    locals.extend(held.iter().map(|&closed_over| {
                        if closed_over {
                            FrameLocal::Unheld
                        } else {
                            FrameLocal::Reserved(None)
                        }
                    }));
                }
                None => locals.resize_with(layout.names.len(), || FrameLocal::Reserved(None)),
            }
        }
        if captured.as_ref().is_some_and(|held| held.names_a_constant) {
            count_capitalized_local();
        }
        BodyFrame {
            receiver: Some(receiver),
            block,
            layout: layout.cloned(),
            locals: RefCell::new(locals),
            captured,
            reserved: None,
            named: RefCell::new(Vec::new()),
            block_unmade: false,
            registers: None,
        }
    }

    /// The frame of a block's body, which closed over `captured` where the
    /// locals `reserved` lists were in scope.
    pub fn of_block(
        captured: CapturedNames,
        reserved: Rc<Vec<String>>,
        spares: &mut FrameSpares,
    ) -> Self {
        if captured.names_a_constant {
            count_capitalized_local();
        }
        BodyFrame {
            receiver: None,
            block: None,
            layout: None,
            locals: RefCell::new(Vec::new()),
            captured: Some(captured),
            reserved: Some(reserved),
            named: RefCell::new(spares.named.pop().unwrap_or_default()),
            block_unmade: false,
            registers: None,
        }
    }

    /// Say whether the method holds a block literal not made yet.
    pub fn mark_block_unmade(&mut self, unmade: bool) {
        self.block_unmade = unmade;
    }

    /// Give a method body's frame made without locals `layout`'s, each
    /// reserved for its assignment, in a list taken from `spares`.
    pub fn lay_out(&mut self, layout: Rc<FrameLayout>, spares: &mut FrameSpares) {
        let locals = self.locals.get_mut();
        if let Some(spare) = spares.locals.pop() {
            *locals = spare;
        }
        locals.resize_with(layout.names.len(), || FrameLocal::Reserved(None));
        self.layout = Some(layout);
    }

    /// A frame standing for no body, for `enter_as_method` to enter.
    pub fn idle() -> Self {
        BodyFrame {
            receiver: None,
            block: None,
            layout: None,
            locals: RefCell::new(Vec::new()),
            captured: None,
            reserved: None,
            named: RefCell::new(Vec::new()),
            block_unmade: false,
            registers: None,
        }
    }

    /// Make an idle frame the frame of a method body run on `receiver`
    /// with `block`, holding no locals.
    pub fn enter_as_method(&mut self, receiver: Object, block: Option<Object>) {
        self.receiver = Some(receiver);
        self.block = block;
    }

    /// Make the frame `enter_as_method` entered idle again, answering
    /// whether it held a block literal not made yet.
    pub fn leave_as_method(&mut self) -> bool {
        self.receiver = None;
        self.block = None;
        self.registers = None;
        std::mem::take(&mut self.block_unmade)
    }

    /// Say where the running body holds its locals, or with None, that it
    /// no longer does.
    pub fn hold_registers(&mut self, registers: Option<HeldRegisters>) {
        self.registers = registers;
    }

    /// The registers the running body holds its locals in.
    pub fn registers(&self) -> Option<HeldRegisters> {
        self.registers
    }

    /// Write the locals the running body holds in registers to the frame's
    /// own, ahead of a scope taking them.
    pub fn write_registers_to_locals(&self) {
        if let (Some(registers), Some(layout)) = (self.registers, &self.layout) {
            write_held(
                layout,
                registers,
                &mut self.locals.borrow_mut(),
                &mut Vec::new(),
            );
        }
    }

    /// Whether the method holds a block literal not made yet.
    pub fn block_unmade(&self) -> bool {
        self.block_unmade
    }

    /// Hold `block`, made from the literal the method held unmade.
    pub fn hold_made_block(&mut self, block: Object) {
        self.block = Some(block);
        self.block_unmade = false;
    }

    /// Whether the method was called with a block, made or not.
    fn given_a_block(&self) -> bool {
        self.block.is_some() || self.block_unmade
    }

    /// Let go of the frame, keeping what nothing else holds among `spares`.
    pub fn release(self, spares: &mut FrameSpares) {
        let mut locals = self.locals.into_inner();
        keep_cells_of(&mut locals, &mut spares.cells);
        if spares.locals.len() < SPARE_BINDINGS && locals.capacity() > 0 {
            spares.locals.push(locals);
        }
        let mut named = self.named.into_inner();
        for (name, cell) in named.drain(..) {
            keep_spare_cell(&mut spares.cells, cell);
            if spares.names.len() < SPARE_BINDINGS {
                spares.names.push(name);
            }
        }
        if named.capacity() > 0 && spares.named.len() < SPARE_BINDINGS {
            spares.named.push(named);
        }
    }

    /// The scope the body's names are bound in from now on, under `root`,
    /// one of `spare` when it has one.
    pub fn make_scope(
        &self,
        root: &Rc<RefCell<Scope>>,
        spare: Option<Rc<RefCell<Scope>>>,
    ) -> Rc<RefCell<Scope>> {
        let scope =
            spare.unwrap_or_else(|| Rc::new(RefCell::new(Scope::with_parent(Rc::clone(root)))));
        scope.borrow_mut().enter_body(Rc::clone(root), self);
        scope
    }

    /// What the body runs on: a method's receiver, or the `self` a block
    /// closed over.
    pub fn receiver(&self) -> Option<Object> {
        match &self.receiver {
            Some(receiver) => Some(receiver.clone()),
            None => self
                .captured
                .as_ref()?
                .receiver()
                .map(|cell| cell.borrow().clone()),
        }
    }

    /// Whether the frame holds `layout`'s locals.
    pub fn holds_frame(&self, layout: &Rc<FrameLayout>) -> bool {
        self.layout
            .as_ref()
            .is_some_and(|held| Rc::ptr_eq(held, layout))
    }

    /// `Scope::frame_cell` for this frame.
    pub fn frame_cell(&self, place: usize) -> Option<Rc<RefCell<Object>>> {
        cell_of_local(self.locals.borrow_mut().get_mut(place)?)
    }

    /// `Scope::assign_frame_local` for this frame.
    pub fn assign_frame_local(
        &mut self,
        place: usize,
        value: Object,
        spares: &mut FrameSpares,
    ) -> Result<Rc<RefCell<Object>>, Object> {
        let local = &mut self.locals.get_mut()[place];
        write_local(local, value, &mut spares.cells).map(|(cell, _)| cell)
    }

    /// `Scope::unhoist_frame_local` for this frame.
    pub fn unhoist_frame_local(&mut self, place: usize, spares: &mut FrameSpares) -> bool {
        self.locals
            .get_mut()
            .get_mut(place)
            .and_then(|local| unhoist_local(local, &mut spares.cells))
            .is_some()
    }

    /// `Scope::frame_leads_with` for this frame.
    pub fn frame_leads_with(&self, parameters: &[String]) -> bool {
        self.layout
            .as_ref()
            .is_some_and(|layout| layout.leads_with(parameters))
    }

    /// `Scope::bind_frame_parameter` for this frame.
    pub fn bind_frame_parameter(
        &mut self,
        place: usize,
        value: Object,
        spares: &mut FrameSpares,
    ) -> Result<(), Object> {
        self.assign_frame_local(place, value, spares).map(drop)
    }

    /// `Scope::bind_frame_place` for this frame.
    pub fn bind_frame_place(
        &mut self,
        place: usize,
        name: &str,
        value: Object,
        spares: &mut FrameSpares,
    ) -> Result<(), Object> {
        let named = self
            .layout
            .as_ref()
            .and_then(|layout| layout.names.get(place))
            .is_some_and(|held| &**held == name);
        if !named {
            return Err(value);
        }
        self.bind_frame_parameter(place, value, spares)
    }

    /// `Scope::bind_frame_named` for this frame.
    pub fn bind_frame_named(
        &mut self,
        name: &str,
        value: Object,
        spares: &mut FrameSpares,
    ) -> Result<(), Object> {
        match self.place_of(name) {
            Some(place) => self.bind_frame_parameter(place, value, spares),
            None => Err(value),
        }
    }

    /// Bind each of a block's `names` to the value in its place among
    /// `values`, as `Scope::define_named` binds them.
    pub fn bind_block_parameters(
        &mut self,
        names: &[String],
        values: &mut Vec<Object>,
        spares: &mut FrameSpares,
    ) {
        let named = self.named.get_mut();
        for (name, value) in names.iter().zip(values.drain(..)) {
            note_bound(name);
            let cell = cell_holding(&mut spares.cells, value);
            let mut key = spares.names.pop().unwrap_or_default();
            key.clear();
            key.push_str(name);
            named.push((key, cell));
        }
    }

    /// Whether `name` is the receiver or the block a method frame binds
    /// apart from its locals, which only a scope holds a cell for.
    pub fn binds_apart(&self, name: &str) -> bool {
        (name == SELF && self.receiver.is_some())
            || (self.block.is_some() && name == BLOCK)
            || (self.given_a_block() && name == BLOCK_GIVEN)
    }

    /// Write `value` to the local `name` names, as `Scope::set` writes one
    /// in a method or block scope, answering whether the frame binds it.
    /// `binds_apart` names what it does not write.
    pub fn set(&mut self, name: &str, value: Object, spares: &mut FrameSpares) -> bool {
        if let Some(place) = self.place_of(name)
            && !matches!(self.locals.get_mut()[place], FrameLocal::Unheld)
        {
            return self.assign_frame_local(place, value, spares).is_ok();
        }
        let named = self.named.get_mut();
        let cell = match named.iter().find(|(held, _)| same_name(held, name)) {
            Some((_, cell)) => cell,
            None => match self.captured.as_ref().and_then(|held| held.get(name)) {
                Some(cell) => cell,
                None => return false,
            },
        };
        note_callable_change(&cell.borrow(), &value);
        *cell.borrow_mut() = value;
        true
    }

    /// `Scope::unhoist` for this frame, which reserves no name of its own
    /// but its locals by place.
    pub fn unhoist(&mut self, name: &str, spares: &mut FrameSpares) {
        if let Some(place) = self.place_of(name) {
            self.unhoist_frame_local(place, spares);
        }
    }

    /// Where `name` is among the frame's locals.
    fn place_of(&self, name: &str) -> Option<usize> {
        self.layout.as_ref()?.place_of(name)
    }

    /// `Scope::get_ref` for the names this frame binds: the cell of
    /// `name`, or None when the frame binds no `name`. `binds_apart` names
    /// what it holds no cell for.
    pub fn get_ref(&self, name: &str) -> Option<Rc<RefCell<Object>>> {
        if let Some(place) = self.place_of(name)
            && let Some(cell) = cell_of_local(&mut self.locals.borrow_mut()[place])
        {
            return Some(cell);
        }
        if let Some((_, cell)) = self
            .named
            .borrow()
            .iter()
            .find(|(held, _)| same_name(held, name))
        {
            return Some(Rc::clone(cell));
        }
        self.captured
            .as_ref()
            .and_then(|held| held.get(name))
            .map(Rc::clone)
    }

    /// The names the body closed over, when it closed over any.
    pub fn captured_names(&self) -> Option<&CapturedNames> {
        self.captured.as_ref()
    }

    /// `Scope::binds` for this frame: whether it binds `name` itself,
    /// leaving out what it closed over.
    pub fn binds(&self, name: &str) -> bool {
        let by_place = self
            .place_of(name)
            .is_some_and(|place| !matches!(self.locals.borrow()[place], FrameLocal::Unheld));
        self.binds_apart(name)
            || by_place
            || self
                .named
                .borrow()
                .iter()
                .any(|(held, _)| same_name(held, name))
    }

    /// `Scope::is_only_hoisted` for the names this frame binds, or None
    /// when it binds no `name`, which leaves the answer to the root scope.
    pub fn is_only_hoisted(&self, name: &str) -> Option<bool> {
        if name == SELF
            || (self.block.is_some() && name == BLOCK)
            || (self.given_a_block() && name == BLOCK_GIVEN)
        {
            return Some(false);
        }
        if let Some(place) = self.place_of(name) {
            match &self.locals.borrow()[place] {
                FrameLocal::Reserved(_) => return Some(true),
                FrameLocal::Bound(_) => return Some(false),
                FrameLocal::Unheld => {}
            }
        }
        let named = self
            .named
            .borrow()
            .iter()
            .any(|(held, _)| same_name(held, name));
        let captured = self
            .captured
            .as_ref()
            .is_some_and(|held| held.contains_key(name));
        (named || captured).then_some(false)
    }

    /// What the frame binds `name` to, as `Scope::get` reads a method or
    /// block scope's own names and what it closed over.
    pub fn get_here(&self, name: &str) -> Option<Object> {
        if name == SELF {
            return self.receiver();
        }
        match name {
            BLOCK if self.block.is_some() => return self.block.clone(),
            BLOCK_GIVEN if self.given_a_block() => return Some(Object::Bool(true)),
            _ => {}
        }
        if let Some(place) = self.place_of(name) {
            match &self.locals.borrow()[place] {
                FrameLocal::Bound(cell) | FrameLocal::Reserved(Some(cell)) => {
                    return Some(cell.borrow().clone());
                }
                FrameLocal::Reserved(None) => return Some(Object::Nil),
                FrameLocal::Unheld => {}
            }
        }
        if let Some((_, cell)) = self
            .named
            .borrow()
            .iter()
            .find(|(held, _)| same_name(held, name))
        {
            return Some(cell.borrow().clone());
        }
        let cell = self.captured.as_ref()?.get(name)?;
        Some(cell.borrow().clone())
    }
}

/// The names a block closes over, each with the cell it shares with the
/// scope it was written in.
pub type CapturedNames = Rc<Captures>;

/// A frame layout, and whether each of its names is among a block's
/// closed-over names.
type LayoutNamesHeld = (std::rc::Weak<FrameLayout>, Rc<[bool]>);

/// One closed-over name and the cell it shares with its scope.
pub type Capture = (Rc<str>, Rc<RefCell<Object>>);

/// How many closed-over names a lookup reads through in order before it
/// reads them through an index instead.
const NAMES_FOUND_IN_ORDER: usize = 16;

/// Closed-over names in the order `local_variables` lists them, each with
/// the cell it shares with the scope it was written in.
#[derive(Debug, Default)]
pub struct Captures {
    entries: Box<[Capture]>,
    /// Where each name sits, made the first time a name is looked up among
    /// more than `NAMES_FOUND_IN_ORDER`.
    places: std::cell::OnceCell<Box<crate::fast_hash::NameMap<Rc<str>, u32>>>,
    names_a_constant: bool,
    /// Where `self` sits among the names.
    self_at: Option<u32>,
    holds_block_given: bool,
    /// A number no other list of closed-over names has, which a list keeps
    /// while its cells change but its names do not.
    identity: u64,
    /// Which names of the frame layout a method body last held its frame
    /// in are among these.
    held_in_layout: RefCell<Option<LayoutNamesHeld>>,
}

impl Captures {
    /// Names and cells with no name given twice.
    pub fn new(mut entries: Vec<Capture>) -> Self {
        for (name, _) in &entries {
            note_name_held(name);
        }
        crate::parser::tighten(&mut entries);
        Captures {
            names_a_constant: entries
                .iter()
                .any(|(name, _)| crate::class::names_a_constant(name)),
            self_at: entries
                .iter()
                .position(|(name, _)| &**name == SELF)
                .map(|at| at as u32),
            holds_block_given: entries.iter().any(|(name, _)| &**name == "block_given?"),
            identity: next_version(),
            entries: entries.into_boxed_slice(),
            places: std::cell::OnceCell::new(),
            held_in_layout: RefCell::new(None),
        }
    }

    /// The same names, with the same cells to start, held apart from these,
    /// so taking other cells in the copy leaves these as they are.
    pub fn copied(&self) -> Self {
        Captures {
            entries: self.entries.clone(),
            places: self.places.clone(),
            names_a_constant: self.names_a_constant,
            self_at: self.self_at,
            holds_block_given: self.holds_block_given,
            identity: self.identity,
            held_in_layout: RefCell::new(self.held_in_layout.borrow().clone()),
        }
    }

    /// Take the cells `walk` hands `visit` in place of these, when it hands
    /// the names held here in their order, a name handed again standing for
    /// the first. Answers false when it does not, with some cells taken.
    /// Only a short list is refilled, which is searched in order.
    pub fn refill(
        &mut self,
        walk: impl FnOnce(&mut dyn FnMut(&str, &Rc<RefCell<Object>>)),
    ) -> bool {
        if self.entries.len() > NAMES_FOUND_IN_ORDER {
            return false;
        }
        let entries = &mut self.entries;
        let (mut handed, mut matched) = (0, 0);
        walk(&mut |name, cell| {
            let earlier = &entries[..handed.min(entries.len())];
            if earlier.iter().any(|(held, _)| **held == *name) {
                return;
            }
            if let Some((held, kept)) = entries.get_mut(handed)
                && **held == *name
            {
                *kept = Rc::clone(cell);
                matched += 1;
            }
            handed += 1;
        });
        matched == handed && handed == entries.len()
    }

    /// The number the list is told by, which stays while its names do.
    pub fn identity(&self) -> u64 {
        self.identity
    }

    /// Whether `block_given?` is among the names.
    pub fn holds_block_given(&self) -> bool {
        self.holds_block_given
    }

    /// Whether each of `layout`'s names is among these, in the layout's order.
    fn held_in(&self, layout: &Rc<FrameLayout>) -> Rc<[bool]> {
        if let Some((kept, held)) = self.held_in_layout.borrow().as_ref()
            && std::ptr::eq(kept.as_ptr(), Rc::as_ptr(layout))
        {
            return Rc::clone(held);
        }
        let held: Rc<[bool]> = layout
            .names
            .iter()
            .map(|name| self.contains_key(name))
            .collect();
        *self.held_in_layout.borrow_mut() = Some((Rc::downgrade(layout), Rc::clone(&held)));
        held
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Where `name` sits among the names.
    pub fn get_index_of(&self, name: &str) -> Option<usize> {
        if self.entries.len() <= NAMES_FOUND_IN_ORDER {
            return self.entries.iter().position(|(held, _)| &**held == name);
        }
        let places = self.places.get_or_init(|| {
            Box::new(
                self.entries
                    .iter()
                    .enumerate()
                    .map(|(at, (held, _))| (Rc::clone(held), at as u32))
                    .collect(),
            )
        });
        places.get(name).map(|&at| at as usize)
    }

    /// The name at `at` and its cell.
    pub fn get_index(&self, at: usize) -> Option<(&str, &Rc<RefCell<Object>>)> {
        self.entries.get(at).map(|(name, cell)| (&**name, cell))
    }

    pub fn get(&self, name: &str) -> Option<&Rc<RefCell<Object>>> {
        self.get_index_of(name).map(|at| &self.entries[at].1)
    }

    /// The cell of `self` among the names.
    fn receiver(&self) -> Option<&Rc<RefCell<Object>>> {
        self.self_at.map(|at| &self.entries[at as usize].1)
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.get_index_of(name).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Rc<RefCell<Object>>)> {
        self.entries.iter().map(|(name, cell)| (&**name, cell))
    }

    /// Bind `name` to `cell`, in its place when it is one of the names and
    /// after them when not.
    pub fn insert(&mut self, name: &str, cell: Rc<RefCell<Object>>) {
        if let Some(at) = self.get_index_of(name) {
            self.entries[at].1 = cell;
            return;
        }
        let mut entries = std::mem::take(&mut self.entries).into_vec();
        entries.push((crate::fast_hash::shared_name(name), cell));
        *self = Captures::new(entries);
    }
}

impl Clone for Captures {
    fn clone(&self) -> Self {
        Captures::new(self.entries.to_vec())
    }
}

impl PartialEq for Captures {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl Scope {
    /// The number the names this scope binds were last changed to.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The scope this one reads a name from when it holds none of its own.
    pub fn parent(&self) -> Option<&Rc<RefCell<Scope>>> {
        self.parent.as_ref()
    }

    /// Hold `layout`'s locals by place, each reserved for its assignment,
    /// in a scope holding no frame yet.
    pub fn attach_frame(&mut self, layout: &Rc<FrameLayout>) {
        debug_assert!(self.frame.is_none(), "a scope holds one frame");
        let locals = self.frame_locals.get_mut();
        locals.clear();
        locals.resize_with(layout.names.len(), || FrameLocal::Reserved(None));
        self.bound_before_frame = self.variables.len();
        self.frame = Some(Rc::clone(layout));
        self.version = next_version();
    }

    /// The cell this scope binds `name` in apart from `variables`, when
    /// `name` is `self` or the block a method's call was given and the
    /// scope binds it.
    fn self_ref(&self, name: &str) -> Option<&Rc<RefCell<Object>>> {
        if name == SELF {
            return self.self_cell.as_ref();
        }
        let block = self.block_cell.as_ref()?;
        match name {
            BLOCK => Some(block),
            BLOCK_GIVEN => self.given_cell.as_ref(),
            _ => None,
        }
    }

    /// A cell holding `value`, one this scope let go of earlier when it
    /// has one.
    fn spare_cell_holding(&mut self, value: Object) -> Rc<RefCell<Object>> {
        cell_holding(&mut self.spare_cells, value)
    }

    /// Make this emptied scope the one the body `frame` stands for runs
    /// in under `parent`, binding a method's receiver as `self`, the block
    /// its call was given, its locals by place, what the body closed over,
    /// and the parameters a block bound by name.
    fn enter_body(&mut self, parent: Rc<RefCell<Scope>>, frame: &BodyFrame) {
        debug_assert!(
            !frame.block_unmade,
            "a body's block literal is made before its scope is"
        );
        self.parent = Some(parent);
        self.is_method_boundary = true;
        if let Some(receiver) = &frame.receiver {
            self.self_cell = Some(self.spare_cell_holding(receiver.clone()));
        }
        if let Some(block) = &frame.block {
            self.block_cell = Some(self.spare_cell_holding(block.clone()));
            self.given_cell = Some(BLOCK_GIVEN_CELL.with(Rc::clone));
        }
        self.captured = frame.captured.clone();
        if let Some(reserved) = &frame.reserved {
            self.reserved = Rc::clone(reserved);
        }
        for (name, cell) in frame.named.borrow_mut().drain(..) {
            self.insert_variable(name, cell);
        }
        if let Some(layout) = &frame.layout {
            std::mem::swap(self.frame_locals.get_mut(), &mut frame.locals.borrow_mut());
            self.frame = Some(Rc::clone(layout));
        }
        self.version = next_version();
    }

    /// Write the locals a running body holds in `registers` to the frame
    /// locals this scope took from its frame.
    pub fn write_held_registers(&mut self, registers: HeldRegisters) {
        if let Some(layout) = &self.frame {
            write_held(
                layout,
                registers,
                self.frame_locals.get_mut(),
                &mut self.spare_cells,
            );
            self.version = next_version();
        }
    }

    /// Whether this scope holds `layout`'s locals by place.
    pub fn holds_frame(&self, layout: &Rc<FrameLayout>) -> bool {
        self.frame
            .as_ref()
            .is_some_and(|held| Rc::ptr_eq(held, layout))
    }

    /// The cell of the frame local at `place`, binding one holding nil when
    /// it is reserved, or None when the scope does not hold it by place.
    pub fn frame_cell(&self, place: usize) -> Option<Rc<RefCell<Object>>> {
        cell_of_local(self.frame_locals.borrow_mut().get_mut(place)?)
    }

    /// Write `value` to the frame local at `place`, which ends its
    /// reservation, answering its cell, or the value back when the scope
    /// does not hold it by place.
    pub fn assign_frame_local(
        &mut self,
        place: usize,
        value: Object,
    ) -> Result<Rc<RefCell<Object>>, Object> {
        let local = &mut self.frame_locals.get_mut()[place];
        let (cell, bound) = write_local(local, value, &mut self.spare_cells)?;
        if bound {
            self.version = next_version();
        }
        Ok(cell)
    }

    /// Whether the frame this scope holds starts with `parameters`, each
    /// named once, in the order given.
    pub fn frame_leads_with(&self, parameters: &[String]) -> bool {
        self.frame
            .as_ref()
            .is_some_and(|layout| layout.leads_with(parameters))
    }

    /// Write `value` to the frame local at `place`, which `frame_leads_with`
    /// said holds the parameter, answering the value back when the scope
    /// does not hold it by place.
    pub fn bind_frame_parameter(&mut self, place: usize, value: Object) -> Result<(), Object> {
        self.assign_frame_local(place, value).map(drop)
    }

    /// Write `value` to the frame local at `place` when `name` is the local
    /// there, keeping the cell it is bound to, answering the value back when
    /// it is not.
    pub fn bind_frame_place(
        &mut self,
        place: usize,
        name: &str,
        value: Object,
    ) -> Result<(), Object> {
        let named = self
            .frame
            .as_ref()
            .and_then(|layout| layout.names.get(place))
            .is_some_and(|held| &**held == name);
        if !named {
            return Err(value);
        }
        self.assign_frame_local(place, value).map(drop)
    }

    /// Write `value` to the frame local `name` names, keeping the cell it
    /// is bound to, answering the value back when the scope does not hold
    /// that local by place.
    pub fn bind_frame_named(&mut self, name: &str, value: Object) -> Result<(), Object> {
        match self.frame_place(name) {
            Some(place) => self.assign_frame_local(place, value).map(drop),
            None => Err(value),
        }
    }

    /// Where `name` is among the frame locals this scope holds.
    fn frame_place(&self, name: &str) -> Option<usize> {
        let place = self.frame.as_ref()?.place_of(name)?;
        let held = !matches!(self.frame_locals.borrow()[place], FrameLocal::Unheld);
        held.then_some(place)
    }

    /// The value of the frame local `name`, nil while it is reserved.
    fn frame_value(&self, name: &str) -> Option<Object> {
        let place = self.frame_place(name)?;
        match &self.frame_locals.borrow()[place] {
            FrameLocal::Bound(cell) | FrameLocal::Reserved(Some(cell)) => {
                Some(cell.borrow().clone())
            }
            _ => Some(Object::Nil),
        }
    }

    /// The cell of the frame local `name`, bound when it is reserved.
    fn frame_ref(&self, name: &str) -> Option<Rc<RefCell<Object>>> {
        self.frame_cell(self.frame_place(name)?)
    }

    /// Bind the frame local `name` to `cell`, answering the cell back when
    /// the scope does not hold `name` by place.
    fn bind_in_frame(
        &mut self,
        name: &str,
        cell: Rc<RefCell<Object>>,
    ) -> Option<Rc<RefCell<Object>>> {
        if name == SELF {
            self.version = next_version();
            self.self_cell = Some(cell);
            return None;
        }
        match self.frame_place(name) {
            Some(place) => {
                self.version = next_version();
                self.frame_locals.get_mut()[place] = FrameLocal::Bound(cell);
                None
            }
            None => Some(cell),
        }
    }

    /// Visit the names this scope binds in the order they were first bound,
    /// each with its cell, or None for a frame local still reserved, and
    /// whether it is reserved for an assignment further down.
    fn visit_in_order(&self, mut visit: impl FnMut(&str, Option<&Rc<RefCell<Object>>>, bool)) {
        if let Some(cell) = &self.self_cell {
            visit(SELF, Some(cell), false);
        }
        if let (Some(given), Some(block)) = (&self.given_cell, &self.block_cell) {
            visit(BLOCK_GIVEN, Some(given), false);
            visit(BLOCK, Some(block), false);
        }
        let before = self.bound_before_frame.min(self.variables.len());
        let (ahead, after) = self.variables.as_slice().split_at(before);
        for (name, cell) in ahead {
            visit(name, Some(cell), self.hoisted_names.contains(name.as_str()));
        }
        if let Some(layout) = &self.frame {
            for (name, local) in layout.names.iter().zip(self.frame_locals.borrow().iter()) {
                match local {
                    FrameLocal::Unheld => {}
                    FrameLocal::Reserved(cell) => visit(name, cell.as_ref(), true),
                    FrameLocal::Bound(cell) => visit(name, Some(cell), false),
                }
            }
        }
        for (name, cell) in after {
            visit(name, Some(cell), self.hoisted_names.contains(name.as_str()));
        }
    }

    /// Creates a new scope with no parent (global scope)
    pub fn new() -> Self {
        Scope {
            variables: crate::fast_hash::NameIndexMap::default(),
            parent: None,
            is_method_boundary: false,
            inherited_names: Vec::new(),
            hidden_names: HashSet::new(),
            hoisted_names: Default::default(),
            captured: None,
            reserved: no_reserved_names(),
            spare_bindings: Vec::new(),
            spare_names: Vec::new(),
            version: next_version(),
            frame: None,
            frame_locals: RefCell::new(Vec::new()),
            bound_before_frame: 0,
            spare_cells: Vec::new(),
            self_cell: None,
            self_in_variables: false,
            block_cell: None,
            given_cell: None,
        }
    }

    /// Creates a new scope with the given parent scope
    pub fn with_parent(parent: Rc<RefCell<Scope>>) -> Self {
        Scope {
            variables: crate::fast_hash::NameIndexMap::default(),
            parent: Some(parent),
            is_method_boundary: false,
            inherited_names: Vec::new(),
            hidden_names: HashSet::new(),
            hoisted_names: Default::default(),
            captured: None,
            reserved: no_reserved_names(),
            spare_bindings: Vec::new(),
            spare_names: Vec::new(),
            version: next_version(),
            frame: None,
            frame_locals: RefCell::new(Vec::new()),
            bound_before_frame: 0,
            spare_cells: Vec::new(),
            self_cell: None,
            self_in_variables: false,
            block_cell: None,
            given_cell: None,
        }
    }

    /// Let go of everything this scope, which nothing holds any more,
    /// binds or reads through, so what its locals held can be freed while
    /// it waits to be used again. The push that takes it again gives it a
    /// new version, so nothing compared against an earlier version takes it
    /// for the scope it was.
    pub fn empty(&mut self) {
        let bound_by_name = if self.variables.is_empty() {
            None
        } else {
            Some(self.variables.drain(..))
        };
        for (name, cell) in bound_by_name.into_iter().flatten() {
            if self.spare_bindings.len() < SPARE_BINDINGS
                && Rc::strong_count(&cell) == 1
                && Rc::weak_count(&cell) == 0
            {
                *cell.borrow_mut() = Object::Nil;
                self.spare_bindings.push((name, cell));
            }
        }
        self.parent = None;
        self.is_method_boundary = false;
        self.self_in_variables = false;
        if !self.inherited_names.is_empty() {
            self.inherited_names.clear();
        }
        if !self.hidden_names.is_empty() {
            self.hidden_names.clear();
        }
        if !self.hoisted_names.is_empty() {
            for name in self.hoisted_names.drain() {
                if self.spare_names.len() < SPARE_BINDINGS {
                    self.spare_names.push(name);
                }
            }
        }
        self.captured = None;
        if !self.reserved.is_empty() {
            self.reserved = no_reserved_names();
        }
        for cell in [self.self_cell.take(), self.block_cell.take()]
            .into_iter()
            .flatten()
        {
            keep_spare_cell(&mut self.spare_cells, cell);
        }
        self.given_cell = None;
        if self.frame.take().is_some() {
            keep_cells_of(self.frame_locals.get_mut(), &mut self.spare_cells);
            self.bound_before_frame = 0;
        }
    }

    /// Put this emptied scope under `parent`.
    pub fn renew(&mut self, parent: Rc<RefCell<Scope>>) {
        self.parent = Some(parent);
        self.version = next_version();
    }

    /// Defines a new variable in the current scope
    /// If the variable already exists in this scope, it will be overwritten
    /// Drop `name` from the names hidden or hoisted here, without hashing it
    /// when there are none.
    fn forget_hidden_and_hoisted(&mut self, name: &str) {
        if !self.hidden_names.is_empty() {
            self.hidden_names.remove(name);
        }
        if !self.hoisted_names.is_empty() {
            let taken = self.hoisted_names.take(name);
            self.keep_spare_name(taken);
        }
    }

    /// `define`, taking a binding this scope let go of earlier, when it
    /// has one, rather than allocating the name and the cell.
    pub fn define_named(&mut self, name: &str, value: Object) {
        self.version = next_version();
        if name == SELF {
            self.self_cell = Some(self.spare_cell_holding(value));
            return;
        }
        note_bound(name);
        if self.frame.is_some() && self.frame_place(name).is_some() {
            self.bind_in_frame(name, Rc::new(RefCell::new(value)));
            return;
        }
        self.forget_hidden_and_hoisted(name);
        let (key, cell) = match self.spare_bindings.pop() {
            Some((mut key, cell)) => {
                key.clear();
                key.push_str(name);
                *cell.borrow_mut() = value;
                (key, cell)
            }
            None => (name.to_string(), Rc::new(RefCell::new(value))),
        };
        self.insert_variable(key, cell);
    }

    /// Bind `name` to `cell` among this scope's names.
    fn insert_variable(&mut self, name: String, cell: Rc<RefCell<Object>>) {
        if name == SELF {
            self.self_in_variables = true;
        }
        self.variables.insert(name, cell);
    }

    pub fn define(&mut self, name: String, value: Object) {
        self.define_shared(name, Rc::new(RefCell::new(value)));
    }

    /// Defines a new variable in the current scope with a shared reference
    /// Used when a closure defines a captured variable
    pub fn define_shared(&mut self, name: String, value: Rc<RefCell<Object>>) {
        self.version = next_version();
        note_bound(&name);
        let Some(value) = self.bind_in_frame(&name, value) else {
            return;
        };
        self.forget_hidden_and_hoisted(&name);
        self.insert_variable(name, value);
    }

    /// Binds a name carried in from a Binding. It behaves like any other
    /// local, and `local_variables` reports it after the scope's own.
    pub fn define_inherited(&mut self, name: String, value: Rc<RefCell<Object>>) {
        self.version = next_version();
        note_bound(&name);
        self.forget_hidden_and_hoisted(&name);
        if !self.inherited_names.contains(&name) {
            self.inherited_names.push(name.clone());
        }
        let Some(value) = self.bind_in_frame(&name, value) else {
            return;
        };
        self.insert_variable(name, value);
    }

    /// Read and write through the names a block closed over, without
    /// copying them into this scope.
    pub fn attach_reserved(&mut self, reserved: Rc<Vec<String>>) {
        self.version = next_version();
        self.reserved = reserved;
    }

    pub fn attach_captured(&mut self, captured: CapturedNames) {
        self.version = next_version();
        if captured.names_a_constant {
            count_capitalized_local();
        }
        self.captured = Some(captured);
    }

    /// The names the block this scope runs closed over, when it runs one.
    pub fn captured_names(&self) -> Option<&CapturedNames> {
        self.captured.as_ref()
    }

    /// Whether this scope binds `name` itself, leaving out what it closed
    /// over.
    /// Whether `name` is among the variables held by name. A map of one is
    /// read here, as `IndexMap` compares its one key with a call of `memcmp`
    /// where a block's lone parameter is a byte or two long.
    pub(crate) fn holds_variable(&self, name: &str) -> bool {
        match self.variables.first() {
            Some((held, _)) if self.variables.len() == 1 => same_name(held, name),
            _ => self.variables.contains_key(name),
        }
    }

    pub fn binds(&self, name: &str) -> bool {
        self.self_ref(name).is_some()
            || self.holds_variable(name)
            || self.frame_place(name).is_some()
    }

    /// The cell a block closed over for `name`, when this scope runs one.
    /// The `self` this scope closed over, when it closed over one.
    pub fn captured_receiver(&self) -> Option<Object> {
        let captured = self.captured.as_ref()?;
        captured.receiver().map(|cell| cell.borrow().clone())
    }

    fn captured_ref(&self, name: &str) -> Option<&Rc<RefCell<Object>>> {
        self.captured.as_ref().and_then(|held| held.get(name))
    }

    /// Binds a name the program did not declare, so `local_variables` and a
    /// Binding leave it out. The implicit `it` parameter is bound this way.
    pub fn define_hidden(&mut self, name: String, value: Object) {
        self.version = next_version();
        note_bound(&name);
        self.hoisted_names.remove(&name);
        self.hidden_names.insert(name.clone());
        let cell = Rc::new(RefCell::new(value));
        let Some(cell) = self.bind_in_frame(&name, cell) else {
            return;
        };
        self.insert_variable(name, cell);
    }

    /// The implicit parameters this scope's block took, `it` or `_1` to
    /// `_9`, in the order they were bound, with their cells.
    pub fn implicit_parameters(&self) -> Vec<(String, Rc<RefCell<Object>>)> {
        self.ordered_names()
            .filter(|name| self.hidden_names.contains(*name))
            .filter(|name| name.as_str() == "it" || crate::parser::names_a_numbered_parameter(name))
            .filter_map(|name| {
                self.variables
                    .get(name)
                    .map(|cell| (name.clone(), Rc::clone(cell)))
            })
            .collect()
    }

    /// Reserves `name` for the rest of this scope, the way Ruby's parser
    /// does at the assignment that introduces a local. Reading it answers
    /// nil, and a block written before the assignment does not close over it.
    pub fn hoist(&mut self, name: &str) {
        self.version = next_version();
        note_bound(name);
        if let Some(place) = self.frame_place(name) {
            self.frame_locals.get_mut()[place] = FrameLocal::Reserved(None);
            return;
        }
        if !self.hoisted_names.contains(name) {
            let mut held = self.spare_names.pop().unwrap_or_default();
            held.clear();
            held.push_str(name);
            self.hoisted_names.insert(held);
        }
        let (key, cell) = match self.spare_bindings.pop() {
            Some((mut key, cell)) => {
                key.clear();
                key.push_str(name);
                *cell.borrow_mut() = Object::Nil;
                (key, cell)
            }
            None => (name.to_string(), Rc::new(RefCell::new(Object::Nil))),
        };
        self.insert_variable(key, cell);
    }

    /// Keep a name this scope stopped hoisting for `hoist` to use again.
    fn keep_spare_name(&mut self, name: Option<String>) {
        if let Some(name) = name
            && self.spare_names.len() < SPARE_BINDINGS
        {
            self.spare_names.push(name);
        }
    }

    /// Say that the assignment `name` was reserved for has begun, so code
    /// written in its value closes over the name.
    pub fn unhoist(&mut self, name: &str) {
        if let Some(place) = self.frame_place(name) {
            self.unhoist_frame_local(place);
            return;
        }
        if let Some(taken) = self.hoisted_names.take(name) {
            self.keep_spare_name(Some(taken));
            self.version = next_version();
            return;
        }
        if let Some(parent) = &self.parent
            && !self.is_method_boundary
        {
            parent.borrow_mut().unhoist(name);
        }
    }

    /// `unhoist` for the frame local at `place`, answering whether the
    /// scope holds it by place.
    pub fn unhoist_frame_local(&mut self, place: usize) -> bool {
        let Some(local) = self.frame_locals.get_mut().get_mut(place) else {
            return false;
        };
        match unhoist_local(local, &mut self.spare_cells) {
            None => false,
            Some(bound) => {
                if bound {
                    self.version = next_version();
                }
                true
            }
        }
    }

    /// Whether `name` is only reserved for a later assignment and has not
    /// been assigned yet. Ruby's parser introduces a local at the assignment
    /// that writes it, so a block written above that line does not see one.
    pub fn is_only_hoisted(&self, name: &str) -> bool {
        !never_bound(name) && self.is_only_hoisted_bound(name)
    }

    /// `is_only_hoisted`, for a name some scope has held.
    fn is_only_hoisted_bound(&self, name: &str) -> bool {
        if self.self_ref(name).is_some() {
            return false;
        }
        if let Some(place) = self.frame_place(name) {
            return matches!(self.frame_locals.borrow()[place], FrameLocal::Reserved(_));
        }
        if self.variables.contains_key(name) {
            return self.hoisted_names.contains(name);
        }
        if self.captured_ref(name).is_some() {
            return false;
        }
        match &self.parent {
            Some(parent) => parent.borrow().is_only_hoisted_bound(name),
            None => false,
        }
    }

    /// Remove a variable from the current scope only (does not walk parents).
    pub fn undefine(&mut self, name: &str) {
        self.version = next_version();
        if name == SELF {
            self.self_cell = None;
            return;
        }
        if self.block_cell.is_some() && matches!(name, BLOCK | BLOCK_GIVEN) {
            self.block_cell = None;
            self.given_cell = None;
            return;
        }
        if let Some(place) = self.frame_place(name) {
            self.frame_locals.get_mut()[place] = FrameLocal::Unheld;
            return;
        }
        if let Some(at) = self.variables.get_index_of(name) {
            self.variables.shift_remove_index(at);
            if at < self.bound_before_frame {
                self.bound_before_frame -= 1;
            }
        }
    }

    /// This scope's names in the order they were first bound.
    fn ordered_names(&self) -> impl Iterator<Item = &String> {
        self.variables.keys()
    }

    /// Gets a variable value by traversing the scope chain
    /// Returns None if the variable is not found in any scope
    pub fn get(&self, name: &str) -> Option<Object> {
        if name == SELF {
            return self.receiver();
        }
        if never_bound(name) {
            return None;
        }
        self.get_bound(name)
    }

    /// What `self` is here: `get("self")`, without comparing names in the
    /// scopes that hold it only in their receiver cell or their captures.
    fn receiver(&self) -> Option<Object> {
        if let Some(cell) = &self.self_cell {
            return Some(cell.borrow().clone());
        }
        if self.self_in_variables
            && let Some(cell) = self.variables.get(SELF)
        {
            return Some(cell.borrow().clone());
        }
        if let Some(cell) = self.captured.as_ref().and_then(|held| held.receiver()) {
            return Some(cell.borrow().clone());
        }
        self.parent.as_ref()?.borrow().receiver()
    }

    /// `get`, for a name some scope has held.
    fn get_bound(&self, name: &str) -> Option<Object> {
        if let Some(value) = self.get_here(name) {
            return Some(value);
        }
        self.parent.as_ref()?.borrow().get_bound(name)
    }

    /// `get`, taking the root scope to bind no `name` while its address and
    /// version are what `root_lacks` holds, and noting them there when it
    /// finds that it binds none.
    pub fn get_through(
        &self,
        name: &str,
        root_lacks: &std::cell::Cell<(usize, u64)>,
    ) -> Option<Object> {
        if never_bound(name) {
            return None;
        }
        self.get_through_bound(name, root_lacks)
    }

    /// `get_through`, for a name some scope has held.
    fn get_through_bound(
        &self,
        name: &str,
        root_lacks: &std::cell::Cell<(usize, u64)>,
    ) -> Option<Object> {
        let Some(parent) = &self.parent else {
            let root = (std::ptr::from_ref(self) as usize, self.version);
            if root_lacks.get() == root {
                return None;
            }
            let found = self.get_here(name);
            if found.is_none() {
                root_lacks.set(root);
            }
            return found;
        };
        if let Some(value) = self.get_here(name) {
            return Some(value);
        }
        parent.borrow().get_through_bound(name, root_lacks)
    }

    /// What this scope itself binds `name` to, or what it closed over.
    fn get_here(&self, name: &str) -> Option<Object> {
        if let Some(cell) = self.self_ref(name) {
            return Some(cell.borrow().clone());
        }
        // First, check if the variable exists in this scope
        if let Some(value_ref) = self.variables.get(name) {
            return Some(value_ref.borrow().clone());
        }
        if self.frame.is_some()
            && let Some(value) = self.frame_value(name)
        {
            return Some(value);
        }
        if let Some(value_ref) = self.captured_ref(name) {
            return Some(value_ref.borrow().clone());
        }
        None
    }

    /// Gets a shared reference to a variable by traversing the scope chain
    /// Used for closure capture to enable mutable closures
    pub fn get_ref(&self, name: &str) -> Option<Rc<RefCell<Object>>> {
        if let Some(cell) = self.self_ref(name) {
            return Some(Rc::clone(cell));
        }
        // First, check if the variable exists in this scope
        if let Some(value_ref) = self.variables.get(name) {
            return Some(value_ref.clone());
        }
        if self.frame.is_some()
            && let Some(cell) = self.frame_ref(name)
        {
            return Some(cell);
        }
        if let Some(value_ref) = self.captured_ref(name) {
            return Some(value_ref.clone());
        }

        // If not found, check the parent scope recursively
        if let Some(parent) = &self.parent {
            return parent.borrow().get_ref(name);
        }

        // Variable not found in any scope
        None
    }

    /// Sets a variable value by traversing the scope chain
    /// Returns true if the variable was found and updated, false otherwise
    /// This method will NOT create a new variable if it doesn't exist
    pub fn set(&mut self, name: &str, value: Object) -> bool {
        if let Some(cell) = self.self_ref(name) {
            *cell.borrow_mut() = value;
            return true;
        }
        // First, check if the variable exists in this scope
        if let Some(value_ref) = self.variables.get(name) {
            note_callable_change(&value_ref.borrow(), &value);
            *value_ref.borrow_mut() = value;
            // The assignment the parser reserved the name for has now run,
            // so a block written from here on closes over it.
            if !self.hoisted_names.is_empty()
                && let Some(taken) = self.hoisted_names.take(name)
            {
                self.keep_spare_name(Some(taken));
                self.version = next_version();
            }
            return true;
        }
        if let Some(place) = self.frame_place(name) {
            return self.assign_frame_local(place, value).is_ok();
        }
        if let Some(value_ref) = self.captured_ref(name) {
            note_callable_change(&value_ref.borrow(), &value);
            *value_ref.borrow_mut() = value;
            return true;
        }

        // A method or block scope does not assign to a name it never bound:
        // Ruby makes that a new local of its own. Only the names it captured
        // reach outward, and those are already bound here as shared cells.
        if self.is_method_boundary {
            return false;
        }

        // If not found, try to set it in the parent scope
        if let Some(parent) = &self.parent {
            return parent.borrow_mut().set(name, value);
        }

        // Variable not found in any scope
        false
    }

    /// Gets a variable at a specific depth in the scope chain
    /// depth=0 means current scope, depth=1 means parent, etc.
    /// This is useful for closure resolution where we know the exact depth
    pub fn get_at(&self, depth: usize, name: &str) -> Option<Object> {
        if depth == 0 {
            if let Some(cell) = self.self_ref(name) {
                return Some(cell.borrow().clone());
            }
            return self
                .variables
                .get(name)
                .map(|v| v.borrow().clone())
                .or_else(|| self.frame_value(name))
                .or_else(|| self.captured_ref(name).map(|v| v.borrow().clone()));
        }

        if let Some(parent) = &self.parent {
            return parent.borrow().get_at(depth - 1, name);
        }

        None
    }

    /// Sets a variable at a specific depth in the scope chain
    /// depth=0 means current scope, depth=1 means parent, etc.
    /// Returns true if successful, false if the depth is invalid or variable doesn't exist
    pub fn set_at(&mut self, depth: usize, name: &str, value: Object) -> bool {
        if depth == 0 {
            if let Some(value_ref) = self
                .self_ref(name)
                .cloned()
                .or_else(|| self.variables.get(name).cloned())
                .or_else(|| self.frame_ref(name))
                .or_else(|| self.captured_ref(name).cloned())
            {
                note_callable_change(&value_ref.borrow(), &value);
                *value_ref.borrow_mut() = value;
                return true;
            }
            return false;
        }

        if let Some(parent) = &self.parent {
            return parent.borrow_mut().set_at(depth - 1, name, value);
        }

        false
    }

    /// Collects all variables from the entire scope chain
    /// Returns a HashMap with all visible variables (parent scope vars may be shadowed)
    pub fn collect_all_vars(&self) -> HashMap<String, Object> {
        let mut all_vars = HashMap::new();

        // Start from parent and work backwards, so that closer scopes override farther ones
        if let Some(parent) = &self.parent {
            all_vars = parent.borrow().collect_all_vars();
        }
        if let Some(captured) = &self.captured {
            for (name, value_ref) in captured.iter() {
                all_vars.insert(name.to_string(), value_ref.borrow().clone());
            }
        }

        // Now add this scope's variables (potentially overriding parent values),
        // in the order they were bound, which is the order a block written
        // here reports them in.
        self.visit_in_order(|name, cell, _| {
            let value = cell.map_or(Object::Nil, |cell| cell.borrow().clone());
            all_vars.insert(name.to_string(), value);
        });

        all_vars
    }

    /// Names bound in this scope alone, excluding those a block captured.
    pub fn own_variable_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        self.visit_in_order(|name, _, _| {
            if !self.hidden_names.contains(name) {
                names.push(name.to_string());
            }
        });
        names
    }

    /// Names bound in this scope and the enclosing scopes a Ruby local would
    /// be visible from. The walk stops at the root, which holds the builtins,
    /// and at a method boundary, whose locals belong to the method rather
    /// than to the block running inside it.
    pub fn collect_local_variable_names(&self) -> Vec<String> {
        // A scope's own locals come before the ones carried in from a
        // Binding, which is the order Ruby reports them in.
        let mut names: Vec<String> = self
            .own_variable_names()
            .into_iter()
            .filter(|name| !self.inherited_names.contains(name))
            .collect();
        names.extend(
            self.inherited_names
                .iter()
                .filter(|name| self.binds(name))
                .filter(|name| !self.hidden_names.contains(*name))
                .cloned(),
        );
        // A method's own locals end the chain: what encloses the method is
        // not in scope inside it. A block, on the other hand, closes over the
        // scope it was written in, so the walk carries on through it.
        if self.is_method_boundary {
            return names;
        }
        if let Some(parent) = &self.parent {
            let parent_ref = parent.borrow();
            if parent_ref.parent.is_some() {
                names.extend(parent_ref.collect_local_variable_names());
            }
        }
        names
    }

    /// The names a Binding holds. A block closes over the locals of the scope
    /// it was written in, and reading or writing one of those through a
    /// binding reaches the same reference, so a captured name counts here
    /// even though it is not the block's own.
    pub fn collect_binding_variable_names(&self) -> Vec<String> {
        let holds_a_local = |name: &str| {
            !self.hidden_names.contains(name)
                && self
                    .own_value(name)
                    .is_some_and(|value| !names_a_definition_under(name, &value))
        };
        // A scope's own locals come before the ones it can see through the
        // scopes enclosing it, which is the order Ruby reports them in.
        let mut names: Vec<String> = Vec::with_capacity(self.variables.len() + 4);
        self.visit_in_order(|name, cell, _| {
            // A frame local reserved without a cell holds nil.
            let holds_a_definition =
                cell.is_some_and(|cell| names_a_definition_under(name, &cell.borrow()));
            if !holds_a_definition
                && !self.inherited_names.iter().any(|held| held == name)
                && (self.hidden_names.is_empty() || !self.hidden_names.contains(name))
            {
                names.push(name.to_string());
            }
        });
        names.extend(
            self.inherited_names
                .iter()
                .filter(|name| holds_a_local(name))
                .cloned(),
        );
        // A block lists the locals of the scope it was written in, in the
        // order they were listed there, including the ones assigned after it.
        for name in self.reserved.iter() {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        if !self.is_method_boundary
            && let Some(parent) = &self.parent
        {
            let parent_ref = parent.borrow();
            if parent_ref.parent.is_some() {
                names.extend(parent_ref.collect_binding_variable_names());
            }
        }
        // A name a block captured is a local of the scope the block was
        // written in. That scope is normally the one the walk above reaches,
        // but a block outliving it keeps the name and nothing else does.
        let mut closed_over: Vec<String> = Vec::new();
        if let Some(captured) = &self.captured {
            for (name, value) in captured.iter() {
                if !self.binds(name)
                    && !self.hidden_names.contains(name)
                    && !names_a_definition_under(name, &value.borrow())
                    && !names.iter().any(|listed| listed == name)
                    && !closed_over.iter().any(|listed| listed == name)
                {
                    closed_over.push(name.to_string());
                }
            }
        }
        names.extend(closed_over);
        names
    }

    /// Hand `visit` each name `collect_binding_variable_names` lists, in its
    /// order, without listing them. A name it lists once may be handed more
    /// than once, and a later one stands for the first.
    pub fn visit_binding_variable_names(&self, visit: &mut impl FnMut(&str)) {
        self.visit_in_order(|name, cell, _| {
            let holds_a_definition =
                cell.is_some_and(|cell| names_a_definition_under(name, &cell.borrow()));
            if !holds_a_definition
                && !self.inherited_names.iter().any(|held| held == name)
                && (self.hidden_names.is_empty() || !self.hidden_names.contains(name))
            {
                visit(name);
            }
        });
        for name in &self.inherited_names {
            if !self.hidden_names.contains(name.as_str())
                && self
                    .own_value(name)
                    .is_some_and(|value| !names_a_definition_under(name, &value))
            {
                visit(name);
            }
        }
        for name in self.reserved.iter() {
            visit(name);
        }
        if !self.is_method_boundary
            && let Some(parent) = &self.parent
            && parent.borrow().parent.is_some()
        {
            parent.borrow().visit_binding_variable_names(visit);
        }
        if let Some(captured) = &self.captured {
            for (name, value) in captured.iter() {
                if !self.binds(name)
                    && !self.hidden_names.contains(name)
                    && !names_a_definition_under(name, &value.borrow())
                {
                    visit(name);
                }
            }
        }
    }

    /// Whether the locals a block written here lists are `listed`, told
    /// without listing them. It says so only for a method's own scope that
    /// holds nothing a block, a Binding or a hidden name brought in, where
    /// no local holds a definition or a Method and none is named as
    /// `seeded` says a builtin is, and answers false wherever it cannot
    /// tell.
    pub fn lists_the_locals(&self, listed: &[String], seeded: impl Fn(&str) -> bool) -> bool {
        if !self.is_method_boundary
            || self.captured.is_some()
            || !self.reserved.is_empty()
            || !self.inherited_names.is_empty()
            || !self.hidden_names.is_empty()
        {
            return false;
        }
        let mut remaining = listed.iter();
        let mut matches = true;
        self.visit_in_order(|name, cell, _| {
            if !matches || name == SELF {
                return;
            }
            matches = !cell.is_some_and(|cell| holds_a_definition(name, &cell.borrow()))
                && !seeded(name)
                && remaining.next().is_some_and(|held| held == name);
        });
        matches && remaining.next().is_none()
    }

    /// Whether this scope is a method's own.
    pub fn is_method_boundary(&self) -> bool {
        self.is_method_boundary
    }

    /// Mark this scope as a method boundary.
    pub fn mark_method_boundary(&mut self) {
        self.version = next_version();
        self.is_method_boundary = true;
    }

    /// The reference this scope holds for `name`, ignoring enclosing scopes.
    pub fn own_var_ref(&self, name: &str) -> Option<Rc<RefCell<Object>>> {
        if let Some(cell) = self.self_ref(name) {
            return Some(Rc::clone(cell));
        }
        self.variables
            .get(name)
            .cloned()
            .or_else(|| self.frame_ref(name))
            .or_else(|| self.captured_ref(name).cloned())
    }

    /// Put `value` in the binding this scope holds for `name` itself,
    /// answering whether it holds one.
    pub fn assign_own(&mut self, name: &str, value: Object) -> bool {
        match self
            .self_ref(name)
            .cloned()
            .or_else(|| self.variables.get(name).cloned())
            .or_else(|| self.frame_ref(name))
        {
            Some(cell) => {
                *cell.borrow_mut() = value;
                true
            }
            None => false,
        }
    }

    /// Whether this scope binds or captured `name` itself.
    pub fn holds_own(&self, name: &str) -> bool {
        self.binds(name) || self.captured_ref(name).is_some()
    }

    /// The value this scope binds `name` to itself, without reading through
    /// what it captured or its parent.
    pub fn own_value(&self, name: &str) -> Option<Object> {
        if let Some(cell) = self.self_ref(name) {
            return Some(cell.borrow().clone());
        }
        self.variables
            .get(name)
            .map(|held| held.borrow().clone())
            .or_else(|| self.frame_value(name))
    }

    /// Whether this scope is the root of the chain.
    pub fn is_root(&self) -> bool {
        self.parent.is_none()
    }

    /// The cells of every name the scope chain shows, closer scopes first,
    /// for a block written here to close over.
    pub fn collect_all_var_refs(&self) -> Captures {
        let mut gathered = Gathered::default();
        self.gather_var_refs(&mut gathered);
        Captures::new(gathered.entries)
    }

    fn gather_var_refs(&self, gathered: &mut Gathered) {
        self.visit_var_refs(&mut |name, cell| gathered.take(name, cell));
    }

    /// Hand `visit` each name a block written here closes over, with its
    /// cell. A name handed again stays with the first, closer scope.
    pub fn visit_var_refs(&self, visit: &mut (impl FnMut(&str, &Rc<RefCell<Object>>) + ?Sized)) {
        // This scope's own variables come first, in the order they were
        // bound, then what it closed over, then what encloses it. The order
        // is the order `local_variables` reports them in.
        self.visit_in_order(|name, cell, hoisted| {
            // A name the program never declared is not one a block closes
            // over: a block reading `it` takes the argument it was handed
            // rather than the `it` of the block around it.
            if let Some(cell) = cell
                && !hoisted
                && !self.hidden_names.contains(name)
            {
                visit(name, cell);
            }
        });
        if let Some(captured) = &self.captured {
            for (name, cell) in captured.iter() {
                visit(name, cell);
            }
        }
        // A method body ends the walk: the scope above it holds the program's
        // own top-level locals, which a block written inside a method does not
        // close over.
        if !self.is_method_boundary
            && let Some(parent) = &self.parent
        {
            parent.borrow().visit_var_refs(visit);
        }
    }
}

/// The cells a block closes over, gathered closer scopes first, with each
/// name taken once.
#[derive(Default)]
struct Gathered {
    entries: Vec<Capture>,
    /// The names taken, kept once there are more than `NAMES_FOUND_IN_ORDER`
    /// of them to search in order.
    seen: crate::fast_hash::NameSet<Rc<str>>,
}

impl Gathered {
    fn take(&mut self, name: &str, cell: &Rc<RefCell<Object>>) {
        let taken = if self.entries.len() <= NAMES_FOUND_IN_ORDER {
            self.entries.iter().any(|(held, _)| **held == *name)
        } else {
            if self.seen.is_empty() {
                self.seen
                    .extend(self.entries.iter().map(|(held, _)| Rc::clone(held)));
            }
            self.seen.contains(name)
        };
        if taken {
            return;
        }
        let shared = crate::fast_hash::shared_name(name);
        if !self.seen.is_empty() {
            self.seen.insert(Rc::clone(&shared));
        }
        self.entries.push((shared, Rc::clone(cell)));
    }
}

impl Default for Scope {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether the value `name` holds is a definition rather than a local: a
/// method, or a class or module bound under the constant a `class` or
/// `module` statement names. A lowercase local may hold a class as any
/// other value.
pub fn names_a_definition_under(name: &str, value: &Object) -> bool {
    match value.view() {
        View::Class(_) | View::Module(_) => {
            name.starts_with(|first: char| !first.is_lowercase() && first != '_')
        }
        // A `def` registers its method under its own name, unbound. A Method
        // held under another name, or bound to a receiver, is a local's value.
        View::Method(method) => method.name == name && method.receiver.is_none(),
        _ => names_a_definition(value),
    }
}

/// Whether `value` under `name` is a definition, or a Method, which only
/// the classes a `def` installed it in can say is not a local.
fn holds_a_definition(name: &str, value: &Object) -> bool {
    names_a_definition_under(name, value) || matches!(value.view(), View::Method(_))
}

/// Whether a binding holds a definition rather than a local: a method, a
/// class, or a module reached by name is not one of a scope's locals.
pub fn names_a_definition(value: &Object) -> bool {
    matches!(
        value.view(),
        View::Method(_) | View::Class(_) | View::Module(_) | View::NativeFunction(_)
    )
}

/// A local that held or now holds a method or a function changes which
/// names a block written in its scope lists as locals.
fn note_callable_change(held: &Object, value: &Object) {
    let callable = |object: &Object| {
        matches!(
            object.view(),
            crate::object::View::Method(_) | crate::object::View::NativeFunction(_)
        )
    };
    if callable(held) || callable(value) {
        crate::vm::block_reuse::scope_state_changed();
    }
}

thread_local! {
    static NO_RESERVED_NAMES: Rc<Vec<String>> = Rc::new(Vec::new());
}

/// The reserved names of a scope no block runs in, shared by all of them.
fn no_reserved_names() -> Rc<Vec<String>> {
    NO_RESERVED_NAMES.with(Rc::clone)
}

/// Whether two names are the same, read a byte at a time: a local's name is
/// a few bytes long, and a call of `memcmp` takes longer than the loop.
fn same_name(held: &str, name: &str) -> bool {
    held.len() == name.len()
        && held
            .bytes()
            .zip(name.bytes())
            .all(|(left, right)| left == right)
}
