//! A block literal run again where it ran last, with nothing holding the
//! block it made then, hands out that block again rather than building one.
//! Everything building a block reads is recorded beside it, and the block is
//! used again only while all of it is unchanged.

use crate::class::Class;
use crate::object::{BlockStatement, CodePlaces, Object, View};
use crate::scope::Scope;
use crate::vm::VirtualMachine;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

thread_local! {
    /// Every literal's kept block, which a collection lets go of so that
    /// what the blocks captured can be freed.
    static KEPT: RefCell<Vec<Weak<KeptBlock>>> = const { RefCell::new(Vec::new()) };
    /// A number every change to a top-level name, or to a local holding a
    /// method or a function, moves on. Either changes which names a block
    /// lists as locals.
    static SCOPE_STATE: Cell<u64> = const { Cell::new(0) };
}

/// Mark every kept block out of date.
pub(crate) fn scope_state_changed() {
    SCOPE_STATE.with(|state| state.set(state.get() + 1));
}

fn scope_state() -> u64 {
    SCOPE_STATE.with(Cell::get)
}

/// Let go of every kept block.
pub(crate) fn release_kept_blocks() {
    KEPT.with(|kept| {
        for held in kept.borrow_mut().drain(..) {
            if let Some(held) = held.upgrade() {
                held.kept.borrow_mut().take();
            }
        }
    });
}

/// The block a literal made last, with what it was built from.
#[derive(Debug, Default)]
pub struct KeptBlock {
    kept: RefCell<Option<(Object, Built)>>,
}

/// What building a block read. The classes are held weakly, which keeps
/// their addresses from being taken by another while they are compared by
/// address. A scope is told by its address and its version, which no other
/// scope has had, so one that takes the address of another, as a scope
/// used again does, is not taken for it.
#[derive(Debug)]
struct Built {
    /// The scope the block was built in and each it reads names through,
    /// with the version each had.
    scopes: Vec<(*const RefCell<Scope>, u64)>,
    scope_state: u64,
    method_frame: Option<u64>,
    lexical_home_frame: Option<Option<u64>>,
    frames: usize,
    bodies: Vec<Weak<Class>>,
    nesting: Option<Vec<Weak<Class>>>,
    method_owner: Option<Option<Weak<Class>>>,
    source_file: Option<Rc<str>>,
    current_file: Option<std::path::PathBuf>,
    within: Option<CodePlaces>,
}

fn weak_list(classes: &[Rc<Class>]) -> Vec<Weak<Class>> {
    classes.iter().map(Rc::downgrade).collect()
}

fn same_classes(kept: &[Weak<Class>], open: &[Rc<Class>]) -> bool {
    kept.len() == open.len()
        && kept
            .iter()
            .zip(open)
            .all(|(kept, open)| std::ptr::eq(kept.as_ptr(), Rc::as_ptr(open)))
}

/// The block `object` is, when nothing holds it but `object` and the list
/// of live objects, which holds every block weakly, and no copy shares its
/// flags.
fn unshared_block(object: &Object) -> Option<&Rc<BlockStatement>> {
    match object.view() {
        View::Block(block)
            if object.references() == 1
                && Rc::weak_count(block) <= 1
                && Rc::strong_count(&block.flags) == 1 =>
        {
            Some(block)
        }
        _ => None,
    }
}

impl VirtualMachine {
    fn block_built_here(&self) -> Built {
        let mut scopes = Vec::new();
        let mut cursor = Some(self.environment().current_scope());
        while let Some(scope) = cursor {
            let held = scope.borrow();
            scopes.push((Rc::as_ptr(&scope), held.version()));
            cursor = held.parent().cloned();
        }
        Built {
            scopes,
            scope_state: scope_state(),
            method_frame: self.current_method_frame,
            lexical_home_frame: self.lexical_home_frame,
            frames: self.call_stack.len(),
            bodies: weak_list(&self.def_scope_stack),
            nesting: self
                .method_nesting_stack
                .last()
                .map(|nesting| weak_list(nesting)),
            method_owner: self
                .running_methods
                .last()
                .map(|running| running.owner.as_ref().map(Rc::downgrade)),
            source_file: self.current_source_file.clone(),
            current_file: self.current_file.clone(),
            within: self
                .running_code
                .last()
                .map(|running| Rc::clone(&running.within)),
        }
    }

    /// Make `built` what `block_built_here` answers, keeping the lists it
    /// already holds.
    fn rebuild_here(&self, built: &mut Built) {
        built.scopes.clear();
        let mut cursor = Some(self.environment().current_scope());
        while let Some(scope) = cursor {
            let held = scope.borrow();
            built.scopes.push((Rc::as_ptr(&scope), held.version()));
            cursor = held.parent().cloned();
        }
        built.scope_state = scope_state();
        built.method_frame = self.current_method_frame;
        built.lexical_home_frame = self.lexical_home_frame;
        built.frames = self.call_stack.len();
        built.bodies.clear();
        built
            .bodies
            .extend(self.def_scope_stack.iter().map(Rc::downgrade));
        match (self.method_nesting_stack.last(), &mut built.nesting) {
            (Some(open), Some(kept)) => {
                kept.clear();
                kept.extend(open.iter().map(Rc::downgrade));
            }
            (open, kept) => *kept = open.map(|nesting| weak_list(nesting)),
        }
        built.method_owner = self
            .running_methods
            .last()
            .map(|running| running.owner.as_ref().map(Rc::downgrade));
        built.source_file.clone_from(&self.current_source_file);
        built.current_file.clone_from(&self.current_file);
        built.within = self
            .running_code
            .last()
            .map(|running| Rc::clone(&running.within));
    }

    fn built_here(&self, built: &Built) -> bool {
        self.same_scopes(&built.scopes) && self.built_here_apart_from_scopes(built)
    }

    /// Whether `built` holds everything building a block here reads, the
    /// scopes open aside.
    fn built_here_apart_from_scopes(&self, built: &Built) -> bool {
        let same_owner = match (
            &built.method_owner,
            self.running_methods.last().map(|running| &running.owner),
        ) {
            (None, None) | (Some(None), Some(None)) => true,
            (Some(Some(kept)), Some(Some(open))) => std::ptr::eq(kept.as_ptr(), Rc::as_ptr(open)),
            _ => false,
        };
        let same_nesting = match (&built.nesting, self.method_nesting_stack.last()) {
            (None, None) => true,
            (Some(kept), Some(open)) => same_classes(kept, open),
            _ => false,
        };
        let same_within = match (&built.within, self.running_code.last()) {
            (None, None) => true,
            (Some(kept), Some(running)) => Rc::ptr_eq(kept, &running.within),
            _ => false,
        };
        built.scope_state == scope_state()
            && built.method_frame == self.current_method_frame
            && built.lexical_home_frame == self.lexical_home_frame
            && built.frames == self.call_stack.len()
            && same_classes(&built.bodies, &self.def_scope_stack)
            && same_nesting
            && same_owner
            && same_within
            && built.source_file == self.current_source_file
            && built.current_file == self.current_file
    }

    /// Whether the scope running now and those it reads through are the ones
    /// `scopes` lists, whatever version each is at.
    fn same_scope_places(&self, scopes: &[(*const RefCell<Scope>, u64)]) -> bool {
        let mut cursor = Some(self.environment().current_scope());
        for (kept, _) in scopes {
            let Some(scope) = cursor else {
                return false;
            };
            if !std::ptr::eq(*kept, Rc::as_ptr(&scope)) {
                return false;
            }
            cursor = scope.borrow().parent().cloned();
        }
        cursor.is_none()
    }

    /// Whether the scope running now and those it reads through are the ones
    /// `scopes` lists, each at the version listed.
    fn same_scopes(&self, scopes: &[(*const RefCell<Scope>, u64)]) -> bool {
        let mut cursor = Some(self.environment().current_scope());
        for (kept, version) in scopes {
            let Some(scope) = cursor else {
                return false;
            };
            let held = scope.borrow();
            if !std::ptr::eq(*kept, Rc::as_ptr(&scope)) || held.version() != *version {
                return false;
            }
            cursor = held.parent().cloned();
        }
        cursor.is_none()
    }

    /// The block `kept` made last, when nothing else holds it or the flags
    /// it shares and it would be built the same way here.
    pub(crate) fn reusable_block(&self, kept: &KeptBlock) -> Option<Object> {
        let held = kept.kept.borrow();
        let (object, built) = held.as_ref()?;
        let block = unshared_block(object)?;
        if !self.built_here(built) {
            return None;
        }
        // A block starts out attached to the call it is written on.
        block.flags.attached_call_running.set(true);
        Some(object.clone())
    }

    /// The block `kept` made last, when nothing else holds it or the flags
    /// it shares and it was built in the scopes open here, though they have
    /// changed since. What it closed over is to be read again.
    pub(crate) fn refreshable_block(
        &self,
        kept: &KeptBlock,
    ) -> Option<(Object, Rc<BlockStatement>)> {
        let held = kept.kept.borrow();
        let (object, built) = held.as_ref()?;
        let block = unshared_block(object)?;
        (self.same_scope_places(&built.scopes) && self.built_here_apart_from_scopes(built))
            .then(|| (object.clone(), Rc::clone(block)))
    }

    /// Mark the block `kept` holds as made in the scopes open here.
    pub(crate) fn rekeep_block(&self, kept: &KeptBlock) {
        if let Some((_, built)) = kept.kept.borrow_mut().as_mut() {
            self.rebuild_here(built);
        }
    }

    /// Keep `block` as the one its literal made here.
    pub(crate) fn keep_block(&self, kept: &Rc<KeptBlock>, block: &Object) {
        let mut held = kept.kept.borrow_mut();
        let mut replaced = None;
        let first = match held.as_mut() {
            Some((kept_block, built)) => {
                replaced = Some(std::mem::replace(kept_block, block.clone()));
                self.rebuild_here(built);
                false
            }
            None => {
                *held = Some((block.clone(), self.block_built_here()));
                true
            }
        };
        // The block let go of may hold the last reference to what it
        // captured, which is freed once nothing here is borrowed.
        drop(held);
        drop(replaced);
        if first {
            KEPT.with(|registry| registry.borrow_mut().push(Rc::downgrade(kept)));
        }
    }
}

/// The cells and the local names blocks written in one scope close over,
/// kept for the next block written there while what they were read from
/// is unchanged, and how many times they were kept and taken.
#[derive(Default)]
pub(crate) struct ClosureCache {
    kept: RefCell<Option<KeptClosure>>,
    keeps: Cell<u32>,
    taken: Cell<bool>,
}

/// How many times a cache keeps a closure no block takes before it keeps
/// none, as for code that makes one block in each scope it runs in.
const KEEPS_UNTAKEN_BEFORE_GIVING_UP: u32 = 16;

impl ClosureCache {
    /// Let go of the cells at `captured`, when they are what the cache
    /// keeps, so a block holding them alone can change them.
    pub(crate) fn let_go_of(&self, captured: *const CapturedCells) {
        if let Some(kept) = self.kept.borrow_mut().as_mut()
            && std::ptr::eq(kept.captured.as_ptr(), captured)
        {
            kept.captured = Weak::new();
        }
    }

    /// Whether the cache has kept closures often enough without a block
    /// taking one to stop keeping them.
    pub(crate) fn gave_up(&self) -> bool {
        !self.taken.get() && self.keeps.get() >= KEEPS_UNTAKEN_BEFORE_GIVING_UP
    }
}

/// What a block written in the scope chain `scopes` closed over. The
/// cells are held weakly, so the cache keeps nothing alive.
struct KeptClosure {
    scopes: Vec<(*const RefCell<Scope>, u64)>,
    scope_state: u64,
    method_state: u64,
    captured: Weak<CapturedCells>,
    reserved: Rc<Vec<String>>,
}

type CapturedCells = crate::scope::Captures;

impl VirtualMachine {
    /// The cells and local names `cache` keeps, when the scopes open here
    /// and everything else they were read under are as they were.
    pub(crate) fn kept_closure(
        &self,
        cache: &ClosureCache,
    ) -> Option<(Rc<CapturedCells>, Rc<Vec<String>>)> {
        let kept = cache.kept.borrow();
        let kept = kept.as_ref()?;
        if kept.scope_state != scope_state()
            || kept.method_state != crate::class::method_state()
            || !self.same_scopes(&kept.scopes)
        {
            return None;
        }
        let captured = kept.captured.upgrade()?;
        cache.taken.set(true);
        Some((captured, Rc::clone(&kept.reserved)))
    }

    /// Keep `captured` and `reserved` in `cache` as what a block written
    /// here closes over.
    pub(crate) fn keep_closure(
        &self,
        cache: &ClosureCache,
        captured: &Rc<CapturedCells>,
        reserved: &Rc<Vec<String>>,
    ) {
        cache.keeps.set(cache.keeps.get().saturating_add(1));
        let mut kept = cache.kept.borrow_mut();
        let mut scopes = kept
            .take()
            .map(|earlier| earlier.scopes)
            .unwrap_or_default();
        scopes.clear();
        let mut cursor = Some(self.environment().current_scope());
        while let Some(scope) = cursor {
            let held = scope.borrow();
            scopes.push((Rc::as_ptr(&scope), held.version()));
            cursor = held.parent().cloned();
        }
        *kept = Some(KeptClosure {
            scopes,
            scope_state: scope_state(),
            method_state: crate::class::method_state(),
            captured: Rc::downgrade(captured),
            reserved: Rc::clone(reserved),
        });
    }
}
