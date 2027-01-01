// Environment stack for managing lexical scopes in Metorex
// This module implements a stack-based scope management system

use crate::object::Object;
use crate::scope::{BodyFrame, CapturedNames, FrameLayout, FrameSpares, Scope};
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

/// Represents the environment with a stack of scopes
/// The environment manages the scope chain and tracks the current depth
#[derive(Debug)]
pub struct Environment {
    /// Stack of scopes, with the top being the current scope
    entries: Vec<Entry>,

    /// The scope every other one reads through last.
    root: Rc<RefCell<Scope>>,

    /// Current depth in the scope stack (0 = global scope)
    depth: usize,

    /// Scopes popped while nothing else held them, which a push takes
    /// rather than allocating one.
    spare: RefCell<Vec<Rc<RefCell<Scope>>>>,

    /// What method frames let go of, for the next frames to take.
    frame_spares: FrameSpares,

    /// A method body's frame not pushed among the entries, which execution
    /// stands in above them until something needs it there.
    unpushed: Unpushed,

    /// What each body frame marked as holding a block literal not made yet
    /// holds of it, innermost last.
    handed: Vec<crate::vm::unmade_block::HandedBlock>,
}

#[derive(Debug)]
struct Unpushed {
    /// Whether execution stands in `frame`. While it does not, the frame
    /// is idle, kept for the next body entered unpushed.
    active: bool,
    frame: BodyFrame,
    /// The locals the frame is given once it is pushed.
    layout: Option<Rc<FrameLayout>>,
}

impl Unpushed {
    fn idle() -> Self {
        Unpushed {
            active: false,
            frame: BodyFrame::idle(),
            layout: None,
        }
    }
}

/// One level of the stack: a scope, or a method's or block's body frame,
/// which has a scope only once something asked for one.
#[derive(Debug)]
enum Entry {
    Scope(Rc<RefCell<Scope>>),
    Method(MethodEntry),
}

#[derive(Debug)]
struct MethodEntry {
    frame: BodyFrame,
    scope: OnceCell<Rc<RefCell<Scope>>>,
}

/// Entries set aside above where a call was made, kept between uses.
#[derive(Debug, Default)]
pub struct AsideEntries(Vec<Entry>);

/// Where the code making a call stood: its scope, or the depth of a method
/// frame not yet given one, which `Environment::scope_at` makes it.
#[derive(Debug, Clone)]
pub enum Standing {
    Scope(Rc<RefCell<Scope>>),
    Depth(usize),
}

/// How many popped scopes an environment keeps for the next pushes.
const SPARE_SCOPES: usize = 64;

impl Environment {
    /// Creates a new environment with a global scope
    pub fn new() -> Self {
        let global_scope = Rc::new(RefCell::new(Scope::new()));
        Environment {
            entries: vec![Entry::Scope(Rc::clone(&global_scope))],
            root: global_scope,
            depth: 0,
            spare: RefCell::new(Vec::new()),
            frame_spares: FrameSpares::default(),
            handed: Vec::new(),
            unpushed: Unpushed::idle(),
        }
    }

    /// An environment standing where `scope` is current, for reading the
    /// locals of a frame further out than the running one.
    pub fn viewing(&self, scope: Rc<RefCell<Scope>>) -> Self {
        let global = self.global_scope();
        let mut entries = vec![Entry::Scope(Rc::clone(&global))];
        if !Rc::ptr_eq(&global, &scope) {
            entries.push(Entry::Scope(scope));
        }
        Environment {
            depth: entries.len() - 1,
            entries,
            root: global,
            spare: RefCell::new(Vec::new()),
            frame_spares: FrameSpares::default(),
            handed: Vec::new(),
            unpushed: Unpushed::idle(),
        }
    }

    /// Pushes a new scope onto the stack
    /// The new scope's parent will be the current top scope
    pub fn push_scope(&mut self) {
        self.push_unpushed();
        let parent = self.current_scope();
        let new_scope = self.scope_under(parent);
        self.entries.push(Entry::Scope(new_scope));
        self.depth += 1;
    }

    /// A fresh scope under `parent`, a spare one when there is one.
    fn scope_under(&mut self, parent: Rc<RefCell<Scope>>) -> Rc<RefCell<Scope>> {
        match self.spare.get_mut().pop() {
            Some(scope) => {
                scope.borrow_mut().renew(parent);
                scope
            }
            None => Rc::new(RefCell::new(Scope::with_parent(parent))),
        }
    }

    /// Pushes an isolated scope (method boundary). The parent is the global
    /// scope, not the caller's scope, so local variable assignment inside a
    /// method body cannot accidentally modify the caller's variables.
    pub fn push_isolated_scope(&mut self) {
        self.push_unpushed();
        let new_scope = self.scope_under(Rc::clone(&self.root));
        new_scope.borrow_mut().mark_method_boundary();
        self.entries.push(Entry::Scope(new_scope));
        self.depth += 1;
    }

    /// Enter a method body run on `receiver` with `block`, holding
    /// `layout`'s locals, which is given a scope under the root, as
    /// `push_isolated_scope` pushes, once something asks for one.
    pub fn enter_method_frame(
        &mut self,
        receiver: Object,
        block: Option<Object>,
        layout: Option<&Rc<FrameLayout>>,
    ) {
        let frame = BodyFrame::new(receiver, block, layout, &mut self.frame_spares);
        self.enter_frame(frame);
    }

    /// `enter_method_frame`, for a body that reads and writes `captured`
    /// through their cells, as a `define_method` block's body does.
    pub fn enter_closure_frame(
        &mut self,
        receiver: Object,
        block: Option<Object>,
        layout: Option<&Rc<FrameLayout>>,
        captured: Option<CapturedNames>,
    ) {
        let frame =
            BodyFrame::closing_over(receiver, block, layout, captured, &mut self.frame_spares);
        self.enter_frame(frame);
    }

    /// Enter a block's body, which closed over `captured` where the locals
    /// `reserved` lists were in scope, and is given a scope under the root,
    /// as `push_isolated_scope` pushes, once something asks for one.
    pub fn enter_block_frame(&mut self, captured: CapturedNames, reserved: Rc<Vec<String>>) {
        let frame = BodyFrame::of_block(captured, reserved, &mut self.frame_spares);
        self.enter_frame(frame);
    }

    /// Enter a method body run on `receiver` with `block`, as
    /// `enter_method_frame` enters one, without pushing its frame among the
    /// entries until something needs it there. Only the body's own reads of
    /// `self` and its block are answered from it unpushed.
    pub fn enter_unpushed_method_frame(
        &mut self,
        receiver: Object,
        block: Option<Object>,
        layout: Option<&Rc<FrameLayout>>,
    ) {
        self.push_unpushed();
        self.unpushed.frame.enter_as_method(receiver, block);
        self.unpushed.layout = layout.cloned();
        self.unpushed.active = true;
    }

    /// Leave the frame `enter_unpushed_method_frame` entered, popping it
    /// when something pushed it.
    pub fn leave_unpushed_method_frame(&mut self) {
        if !self.unpushed.active {
            self.pop_entry();
            return;
        }
        self.unpushed.active = false;
        self.unpushed.layout = None;
        if self.unpushed.frame.leave_as_method() {
            self.drop_handed();
        }
    }

    /// Push the unpushed method frame among the entries, given its locals,
    /// when there is one.
    fn push_unpushed(&mut self) {
        if !self.unpushed.active {
            return;
        }
        self.unpushed.active = false;
        let mut frame = std::mem::replace(&mut self.unpushed.frame, BodyFrame::idle());
        if let Some(layout) = self.unpushed.layout.take() {
            frame.lay_out(layout, &mut self.frame_spares);
        }
        self.push_entry(frame);
    }

    fn enter_frame(&mut self, frame: BodyFrame) {
        self.push_unpushed();
        self.push_entry(frame);
    }

    /// Let go of what the innermost frame holding a block literal not made
    /// yet holds of it, where it lies.
    fn drop_handed(&mut self) {
        self.handed.truncate(self.handed.len().saturating_sub(1));
    }

    /// The method frame execution stands in unpushed, when it does.
    fn unpushed(&self) -> Option<&Unpushed> {
        self.unpushed.active.then_some(&self.unpushed)
    }

    /// `unpushed`, to write to.
    fn unpushed_mut(&mut self) -> Option<&mut Unpushed> {
        self.unpushed.active.then_some(&mut self.unpushed)
    }

    fn push_entry(&mut self, frame: BodyFrame) {
        self.entries.push(Entry::Method(MethodEntry {
            frame,
            scope: OnceCell::new(),
        }));
        self.depth += 1;
    }

    /// Pops the current scope from the stack
    /// Returns whether a scope was popped, which it is not at the global scope
    /// Note: The global scope can never be popped
    pub fn pop_scope(&mut self) -> bool {
        self.pop_entry()
    }

    /// Leave the method or block frame `enter_method_frame`,
    /// `enter_closure_frame`, or `enter_block_frame` entered.
    pub fn leave_frame(&mut self) {
        self.pop_entry();
    }

    #[inline(always)]
    fn pop_entry(&mut self) -> bool {
        debug_assert!(!self.unpushed.active, "an unpushed frame stands above");
        let above_root = self.entries.len() > 1;
        let Some(top) = self.entries.pop_if(|_| above_root) else {
            return false;
        };
        self.depth -= 1;
        let popped = match top {
            Entry::Scope(scope) => scope,
            Entry::Method(entry) => {
                let made = entry.scope.into_inner();
                if entry.frame.block_unmade() {
                    self.drop_handed();
                }
                entry.frame.release(&mut self.frame_spares);
                match made {
                    Some(scope) => scope,
                    None => return true,
                }
            }
        };
        // A scope something still holds, a block's binding or a kept block
        // among them, is left to it.
        let spare = self.spare.get_mut();
        if Rc::strong_count(&popped) == 1
            && Rc::weak_count(&popped) == 0
            && spare.len() < SPARE_SCOPES
        {
            popped.borrow_mut().empty();
            spare.push(popped);
        }
        true
    }

    /// The scope of `entry`, made for it when it is a method frame given
    /// none yet.
    fn scope_of<'a>(&'a self, entry: &'a Entry) -> &'a Rc<RefCell<Scope>> {
        match entry {
            Entry::Scope(scope) => scope,
            Entry::Method(method) => {
                // A body holding its locals in registers has them read here
                // by name.
                if let Some(registers) = method.frame.registers() {
                    match method.scope.get() {
                        Some(scope) => scope.borrow_mut().write_held_registers(registers),
                        None => method.frame.write_registers_to_locals(),
                    }
                }
                method.scope.get_or_init(|| self.make_method_scope(method))
            }
        }
    }

    /// Say that the body running in the method frame execution stands in
    /// holds its locals in `registers`, or with None, that it no longer
    /// does.
    pub fn hold_registers(&mut self, registers: Option<crate::scope::HeldRegisters>) {
        if let Some(unpushed) = self.unpushed_mut() {
            unpushed.frame.hold_registers(registers);
        } else if let Some(Entry::Method(method)) = self.entries.last_mut() {
            method.frame.hold_registers(registers);
        }
    }

    #[inline(never)]
    fn make_method_scope(&self, method: &MethodEntry) -> Rc<RefCell<Scope>> {
        let spare = self.spare.borrow_mut().pop();
        method.frame.make_scope(&self.root, spare)
    }

    /// The body frame execution stands in, while it has no scope. Only
    /// its own body's unit runs in it: a block, `eval`, or another
    /// method's body runs in a scope or frame of its own.
    fn bare_frame(&self) -> Option<&BodyFrame> {
        if let Some(unpushed) = self.unpushed() {
            return Some(&unpushed.frame);
        }
        match self.entries.last() {
            Some(Entry::Method(method)) if method.scope.get().is_none() => Some(&method.frame),
            _ => None,
        }
    }

    /// How many entries the stack holds.
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Move the entries above the first `count` to `aside`, leaving
    /// execution standing where the `count`th stands.
    pub fn set_aside_above(&mut self, count: usize, aside: &mut AsideEntries) {
        self.push_unpushed();
        aside
            .0
            .extend(self.entries.drain(count.min(self.entries.len())..));
        self.depth = self.entries.len() - 1;
    }

    /// Put back the entries `set_aside_above` moved to `aside`.
    pub fn restore_aside(&mut self, aside: &mut AsideEntries) {
        self.entries.append(&mut aside.0);
        self.depth = self.entries.len() - 1;
    }

    /// Give the body frame execution stands in `handed`, of a block
    /// literal it was handed not made yet.
    /// The frame is left unpushed when it is.
    pub(crate) fn hold_handed_block(&mut self, handed: crate::vm::unmade_block::HandedBlock) {
        if let Some(unpushed) = self.unpushed_mut() {
            unpushed.frame.mark_block_unmade(true);
        } else {
            let (frame, _) = self
                .bare_frame_mut()
                .expect("a body handed a literal unmade has no scope");
            frame.mark_block_unmade(true);
        }
        self.handed.push(handed);
    }

    /// What the body frame execution stands in holds of the block literal
    /// it was handed not made yet, taken out of it.
    pub(crate) fn take_handed_block(&mut self) -> Option<crate::vm::unmade_block::HandedBlock> {
        let (frame, _) = self
            .bare_frame_mut()
            .expect("a body handed a literal unmade has no scope");
        frame.mark_block_unmade(false);
        self.handed.pop()
    }

    /// Whether the body frame execution stands in holds a block literal
    /// not made yet.
    pub fn bare_block_unmade(&self) -> bool {
        self.bare_frame().is_some_and(BodyFrame::block_unmade)
    }

    /// Give the body frame execution stands in `block`, made from the
    /// literal it held unmade.
    pub fn hold_made_block(&mut self, block: Object) {
        if let Some((frame, _)) = self.bare_frame_mut() {
            frame.hold_made_block(block);
        }
    }

    /// The receiver of the body frame execution stands in, while it has
    /// no scope: `Some(None)` for a block that closed over no `self`, which
    /// reads the one the root scope or the top level answers.
    pub fn bare_receiver(&self) -> Option<Option<Object>> {
        self.bare_frame().map(BodyFrame::receiver)
    }

    /// `bare_frame`, to write to, with what frames let go of.
    fn bare_frame_mut(&mut self) -> Option<(&mut BodyFrame, &mut FrameSpares)> {
        self.push_unpushed();
        match self.entries.last_mut() {
            Some(Entry::Method(method)) if method.scope.get().is_none() => {
                Some((&mut method.frame, &mut self.frame_spares))
            }
            _ => None,
        }
    }

    /// `read` of the names the body execution stands in closed over, and
    /// whether it binds `name` itself, or None when it closed over none.
    pub fn read_closed_over<T>(
        &self,
        name: &str,
        read: impl FnOnce(&crate::scope::Captures, bool) -> Option<T>,
    ) -> Option<T> {
        self.read_captures(|captured, binds| read(captured, binds(name)))
    }

    /// `read` of the names the body execution stands in closed over, or
    /// None when it closed over none.
    pub fn read_captured<T>(
        &self,
        read: impl FnOnce(&crate::scope::Captures) -> Option<T>,
    ) -> Option<T> {
        self.read_captures(|captured, _| read(captured))
    }

    /// The identity of the names the body execution stands in closed over,
    /// with where among them each of `names` sits that the body does not
    /// bind itself.
    pub fn closed_over_places<'name>(
        &self,
        names: impl Iterator<Item = &'name str>,
    ) -> Option<(u64, Rc<[Option<u32>]>)> {
        self.read_captures(|captured, binds| {
            let places = names
                .map(|name| {
                    (!binds(name))
                        .then(|| captured.get_index_of(name))
                        .flatten()
                        .map(|at| at as u32)
                })
                .collect();
            Some((captured.identity(), places))
        })
    }

    /// The identity of the names the body execution stands in closed over,
    /// with the cell at each of `places` that holds no method, function,
    /// class, or module, handed to `found` with the place's index.
    pub fn closed_over_cells(
        &self,
        places: &[Option<u32>],
        mut found: impl FnMut(usize, Rc<RefCell<Object>>),
    ) -> Option<u64> {
        self.read_captured(|captured| {
            for (index, place) in places.iter().enumerate() {
                let Some((_, cell)) = place.and_then(|at| captured.get_index(at as usize)) else {
                    continue;
                };
                if !crate::scope::names_a_definition(&cell.borrow()) {
                    found(index, Rc::clone(cell));
                }
            }
            Some(captured.identity())
        })
    }

    /// The cell the body execution stands in binds `name` to itself, when
    /// it holds no method, function, class, or module.
    pub fn bound_cell(&self, name: &str) -> Option<Rc<RefCell<Object>>> {
        let binds = match self.bare_frame() {
            Some(frame) => frame.binds(name) && !frame.binds_apart(name),
            None => self.current_scope_ref().borrow().holds_variable(name),
        };
        let cell = self.get_ref(name).filter(|_| binds)?;
        let holds_a_definition = crate::scope::names_a_definition(&cell.borrow());
        (!holds_a_definition).then_some(cell)
    }

    /// `read` of the names the body execution stands in closed over, with
    /// whether that body binds a name itself.
    fn read_captures<T>(
        &self,
        read: impl FnOnce(&crate::scope::Captures, &dyn Fn(&str) -> bool) -> Option<T>,
    ) -> Option<T> {
        if let Some(frame) = self.bare_frame() {
            return read(frame.captured_names()?, &|name| frame.binds(name));
        }
        let scope = self.current_scope_ref().borrow();
        read(scope.captured_names()?, &|name| scope.binds(name))
    }

    /// Where execution stands, for a call made from here to record. An
    /// unpushed method frame stands at the depth it is pushed at, which
    /// happens before anything enters above it.
    pub fn standing(&self) -> Standing {
        if self.unpushed.active {
            return Standing::Depth(self.entries.len());
        }
        match self.entries.last() {
            Some(Entry::Method(method)) if method.scope.get().is_none() => {
                Standing::Depth(self.entries.len() - 1)
            }
            _ => Standing::Scope(self.current_scope()),
        }
    }

    /// The scope of where `standing` says a call was made from.
    pub fn scope_at(&self, standing: &Standing) -> Rc<RefCell<Scope>> {
        match standing {
            Standing::Scope(scope) => Rc::clone(scope),
            Standing::Depth(depth) => Rc::clone(self.scope_of(&self.entries[*depth])),
        }
    }

    /// Whether the method frame or method scope execution stands in holds
    /// `layout`'s locals by place. A scope that does not runs the body's
    /// locals by name.
    pub fn hold_frame(&self, layout: &Rc<FrameLayout>) -> bool {
        if let Some(unpushed) = self.unpushed() {
            return unpushed
                .layout
                .as_ref()
                .is_some_and(|held| Rc::ptr_eq(held, layout));
        }
        if let Some(frame) = self.bare_frame() {
            debug_assert!(frame.holds_frame(layout));
            return true;
        }
        self.current_scope_ref().borrow().holds_frame(layout)
    }

    /// The cell of the local at `place` among `layout`'s, binding one
    /// holding nil when it is reserved, when execution stands in the method
    /// frame or scope holding them by place.
    pub fn frame_cell(
        &self,
        layout: &Rc<FrameLayout>,
        place: usize,
    ) -> Option<Rc<RefCell<Object>>> {
        if let Some(frame) = self.bare_frame() {
            debug_assert!(frame.holds_frame(layout));
            return frame.frame_cell(place);
        }
        let scope = self.current_scope_ref().borrow();
        if scope.holds_frame(layout) {
            scope.frame_cell(place)
        } else {
            None
        }
    }

    /// Write `value` to the local at `place` among `layout`'s, answering
    /// its cell, or the value back when execution stands in no method frame
    /// or scope holding them by place.
    pub fn assign_frame_local(
        &mut self,
        layout: &Rc<FrameLayout>,
        place: usize,
        value: Object,
    ) -> Result<Rc<RefCell<Object>>, Object> {
        if let Some((frame, spares)) = self.bare_frame_mut() {
            debug_assert!(frame.holds_frame(layout));
            return frame.assign_frame_local(place, value, spares);
        }
        let mut scope = self.current_scope_ref().borrow_mut();
        if !scope.holds_frame(layout) {
            return Err(value);
        }
        scope.assign_frame_local(place, value)
    }

    /// Unhoist the local at `place` among `layout`'s, answering whether
    /// execution stands in a method frame or scope holding them by place.
    pub fn unhoist_frame_local(&mut self, layout: &Rc<FrameLayout>, place: usize) -> bool {
        if let Some((frame, spares)) = self.bare_frame_mut() {
            debug_assert!(frame.holds_frame(layout));
            return frame.unhoist_frame_local(place, spares);
        }
        let mut scope = self.current_scope_ref().borrow_mut();
        scope.holds_frame(layout) && scope.unhoist_frame_local(place)
    }

    /// `Scope::bind_frame_place` where execution stands.
    pub fn bind_frame_place(
        &mut self,
        place: usize,
        name: &str,
        value: Object,
    ) -> Result<(), Object> {
        if let Some((frame, spares)) = self.bare_frame_mut() {
            return frame.bind_frame_place(place, name, value, spares);
        }
        self.current_scope_ref()
            .borrow_mut()
            .bind_frame_place(place, name, value)
    }

    /// `Scope::frame_leads_with` where execution stands.
    pub fn frame_leads_with(&self, parameters: &[String]) -> bool {
        match self.bare_frame() {
            Some(frame) => frame.frame_leads_with(parameters),
            None => self
                .current_scope_ref()
                .borrow()
                .frame_leads_with(parameters),
        }
    }

    /// `Scope::bind_frame_parameter` where execution stands.
    pub fn bind_frame_parameter(&mut self, place: usize, value: Object) -> Result<(), Object> {
        if let Some((frame, spares)) = self.bare_frame_mut() {
            return frame.bind_frame_parameter(place, value, spares);
        }
        self.current_scope_ref()
            .borrow_mut()
            .bind_frame_parameter(place, value)
    }

    /// `Scope::bind_frame_named` where execution stands.
    pub fn bind_frame_named(&mut self, name: &str, value: Object) -> Result<(), Object> {
        if let Some((frame, spares)) = self.bare_frame_mut() {
            return frame.bind_frame_named(name, value, spares);
        }
        self.current_scope_ref()
            .borrow_mut()
            .bind_frame_named(name, value)
    }

    /// The scope every other one reads through last.
    pub fn root_scope(&self) -> &Rc<RefCell<Scope>> {
        &self.root
    }

    /// The current scope, borrowed rather than shared.
    pub fn current_scope_ref(&self) -> &Rc<RefCell<Scope>> {
        debug_assert!(!self.unpushed.active, "an unpushed frame has no scope");
        self.scope_of(self.entries.last().unwrap())
    }

    /// Returns a reference to the current (top) scope
    pub fn current_scope(&self) -> Rc<RefCell<Scope>> {
        Rc::clone(self.current_scope_ref())
    }

    /// Returns the current scope depth
    /// 0 = global scope, 1 = first nested scope, etc.
    pub fn current_depth(&self) -> usize {
        self.depth + usize::from(self.unpushed.active)
    }

    /// `current_scope_ref`, for a write, which pushes an unpushed frame.
    fn current_scope_mut(&mut self) -> &Rc<RefCell<Scope>> {
        self.push_unpushed();
        self.current_scope_ref()
    }

    /// Returns a reference to the global scope
    pub fn global_scope(&self) -> Rc<RefCell<Scope>> {
        Rc::clone(&self.root)
    }

    /// Defines a variable in the current scope
    pub fn define(&mut self, name: String, value: Object) {
        let value = match self.bare_frame_mut() {
            Some((frame, spares)) => match frame.bind_frame_named(&name, value, spares) {
                Ok(()) => return,
                Err(value) => value,
            },
            None => value,
        };
        self.current_scope_ref().borrow_mut().define(name, value);
    }

    /// Bind each of a block's `names` to the value in its place among
    /// `values`, as `define_named` binds them. Only a block's body runs in
    /// a bare frame when its parameters are bound.
    pub fn bind_block_parameters(&mut self, names: &[String], values: &mut Vec<Object>) {
        if let Some((frame, spares)) = self.bare_frame_mut() {
            frame.bind_block_parameters(names, values, spares);
            return;
        }
        let mut scope = self.current_scope_ref().borrow_mut();
        for (name, value) in names.iter().zip(values.drain(..)) {
            scope.define_named(name, value);
        }
    }

    /// `define`, from a borrowed name, which the scope copies into a binding
    /// it let go of earlier when it has one.
    pub fn define_named(&mut self, name: &str, value: Object) {
        self.current_scope_mut()
            .borrow_mut()
            .define_named(name, value);
    }

    /// `Scope::assign_own` on the current scope.
    pub fn assign_own(&mut self, name: &str, value: Object) -> bool {
        self.current_scope_mut()
            .borrow_mut()
            .assign_own(name, value)
    }

    /// Reserves a name for the rest of the current scope ahead of the
    /// assignment that introduces it, the way Ruby's parser does.
    pub fn hoist(&mut self, name: &str) {
        self.current_scope_mut().borrow_mut().hoist(name);
    }

    /// Whether an assignment to `name` in the body being entered introduces a
    /// local. A name nothing has bound does, and so does one that only a
    /// builtin method of the same name answers to: `p = 5` makes `p` a local
    /// of that scope even though `Kernel#p` shares the name.
    pub fn assignment_introduces_a_local(&self, name: &str) -> bool {
        match self.get(name) {
            None => true,
            Some(value) => {
                crate::scope::names_a_definition(&value) && self.resolves_to_root_binding(name)
            }
        }
    }

    /// Whether `name` is only reserved for an assignment further down, which
    /// means no local of that name is in scope where execution stands.
    pub fn name_is_only_hoisted(&self, name: &str) -> bool {
        if let Some(frame) = self.bare_frame() {
            return match frame.is_only_hoisted(name) {
                Some(hoisted) => hoisted,
                None => self.root.borrow().is_only_hoisted(name),
            };
        }
        self.current_scope_ref().borrow().is_only_hoisted(name)
    }

    /// Binds a name the program did not declare, which `local_variables`
    /// and a Binding leave out.
    pub fn define_hidden(&mut self, name: String, value: Object) {
        self.current_scope_mut()
            .borrow_mut()
            .define_hidden(name, value);
    }

    /// The implicit parameters the block running here took, leaving out
    /// those of any block around it.
    pub fn implicit_parameters(&self) -> Vec<(String, Rc<RefCell<Object>>)> {
        self.current_scope_ref().borrow().implicit_parameters()
    }

    /// Say that the assignment a hoisted name was reserved for has begun,
    /// so a block written in its value closes over the name.
    pub fn unhoist(&mut self, name: &str) {
        if let Some((frame, spares)) = self.bare_frame_mut() {
            frame.unhoist(name, spares);
            return;
        }
        self.current_scope_ref().borrow_mut().unhoist(name);
    }

    /// Remove a variable from the current scope (does not touch parent scopes).
    pub fn undefine(&mut self, name: &str) {
        self.current_scope_mut().borrow_mut().undefine(name);
    }

    /// Gets a variable value by traversing the scope chain from the current scope
    pub fn get(&self, name: &str) -> Option<Object> {
        if let Some(frame) = self.bare_frame() {
            return frame
                .get_here(name)
                .or_else(|| self.root.borrow().get(name));
        }
        self.current_scope_ref().borrow().get(name)
    }

    /// `get`, with what `root_lacks` says of the root scope, as
    /// `Scope::get_through` takes it.
    pub fn get_through(
        &self,
        name: &str,
        root_lacks: &std::cell::Cell<(usize, u64)>,
    ) -> Option<Object> {
        if let Some(frame) = self.bare_frame() {
            return frame
                .get_here(name)
                .or_else(|| self.root.borrow().get_through(name, root_lacks));
        }
        self.current_scope_ref()
            .borrow()
            .get_through(name, root_lacks)
    }

    /// Sets a variable value by traversing the scope chain from the current scope
    /// Returns true if the variable was found and updated, false otherwise
    pub fn set(&mut self, name: &str, value: Object) -> bool {
        if let Some((frame, spares)) = self.bare_frame_mut()
            && !frame.binds_apart(name)
        {
            return frame.set(name, value, spares);
        }
        self.current_scope_ref().borrow_mut().set(name, value)
    }

    /// Gets a variable at a specific depth relative to the current scope
    pub fn get_at(&self, depth: usize, name: &str) -> Option<Object> {
        self.current_scope_ref().borrow().get_at(depth, name)
    }

    /// Sets a variable at a specific depth relative to the current scope
    pub fn set_at(&mut self, depth: usize, name: &str, value: Object) -> bool {
        self.current_scope_mut()
            .borrow_mut()
            .set_at(depth, name, value)
    }

    /// Collects all variables from the current scope chain
    /// This is used for lambda closure capture
    pub fn current_scope_vars(&self) -> std::collections::HashMap<String, Object> {
        self.current_scope_ref().borrow().collect_all_vars()
    }

    /// Collects all variable references from the current scope chain
    /// This is used for lambda closure capture with mutable closures
    pub fn current_scope_var_refs(&self) -> crate::scope::Captures {
        self.current_scope_ref().borrow().collect_all_var_refs()
    }

    /// Names bound as local variables where execution currently sits. At the
    /// top level that is the root scope's own names; anywhere else it is the
    /// chain up to but not including the root, which holds the builtins.
    pub fn local_variable_names(&self) -> Vec<String> {
        let current = self.current_scope();
        let scope = current.borrow();
        if scope.is_root() {
            scope.own_variable_names()
        } else {
            scope.collect_local_variable_names()
        }
    }

    /// The names a Binding captured here holds, which take in the locals a
    /// block closed over as well as its own.
    pub fn binding_variable_names(&self) -> Vec<String> {
        let current = self.current_scope();
        let scope = current.borrow();
        if scope.is_root() {
            scope.own_variable_names()
        } else {
            scope.collect_binding_variable_names()
        }
    }

    /// Whether `name` resolves to the very reference the root scope holds.
    /// A block captures enclosing names by reference, so a builtin or a
    /// top-level local reaches a block's own scope as the same reference
    /// rather than as a local of its own.
    pub fn resolves_to_root_binding(&self, name: &str) -> bool {
        if self.current_scope_ref().borrow().is_root() {
            return false;
        }
        let Some(root_ref) = self.root.borrow().own_var_ref(name) else {
            return false;
        };
        self.get_ref(name)
            .is_some_and(|current| std::rc::Rc::ptr_eq(&current, &root_ref))
    }

    /// Defines a variable in the current scope with a shared reference
    /// Used when a closure defines a captured variable
    pub fn define_shared(&mut self, name: String, value: std::rc::Rc<std::cell::RefCell<Object>>) {
        self.current_scope_mut()
            .borrow_mut()
            .define_shared(name, value);
    }

    /// Defines a name a block captured from its definition site. It resolves
    /// like any other variable but is not reported as a local of this scope.
    /// Binds a name carried in from a Binding in the current scope.
    pub fn define_inherited(
        &mut self,
        name: String,
        value: std::rc::Rc<std::cell::RefCell<Object>>,
    ) {
        self.current_scope_mut()
            .borrow_mut()
            .define_inherited(name, value);
    }

    /// Read and write through the names a block closed over in the current
    /// scope, without copying them into it.
    pub fn attach_reserved(&mut self, reserved: std::rc::Rc<Vec<String>>) {
        self.current_scope_mut()
            .borrow_mut()
            .attach_reserved(reserved);
    }

    pub fn attach_captured(&mut self, captured: crate::scope::CapturedNames) {
        self.current_scope_mut()
            .borrow_mut()
            .attach_captured(captured);
    }

    /// Gets a shared reference to a variable
    pub fn get_ref(&self, name: &str) -> Option<std::rc::Rc<std::cell::RefCell<Object>>> {
        if let Some(frame) = self.bare_frame()
            && !frame.binds_apart(name)
        {
            return frame
                .get_ref(name)
                .or_else(|| self.root.borrow().get_ref(name));
        }
        self.current_scope_ref().borrow().get_ref(name)
    }
}

impl Default for Environment {
    fn default() -> Self {
        Self::new()
    }
}
