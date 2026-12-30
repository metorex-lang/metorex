// What a class is made of.

use super::*;

/// What a lookup found, and how many times the ancestry was walked for the
/// name rather than the cache answering, with `STALE_LOOKUP` added once the
/// method state has moved on from the one it was found under.
pub(crate) type CachedLookup = (Option<Rc<Method>>, u32);

/// The mark on the walk count of a lookup found under an earlier state.
pub(crate) const STALE_LOOKUP: u32 = 1 << 31;

/// The mark on the walk count of the lookup of `hash` when the class has
/// none and Kernel answered `#hash` for an instance of it under the state
/// the lookup holds for.
pub(crate) const KERNEL_ANSWERED: u32 = 1 << 30;

/// The walk count a lookup's count holds, without its marks.
pub(crate) const WALKS: u32 = KERNEL_ANSWERED - 1;

/// What each name's lookup found, keyed by the name as every class's cache
/// shares it, and the method state the entries not marked stale hold under.
/// `answers` holds what `respond_to?` answered an instance of the class,
/// keyed by `respond_to_key`, and only for the state the cache is at. It is
/// made the first time an answer is kept, as most classes are never asked.
#[derive(Debug, Default)]
pub(crate) struct MethodCache {
    pub(crate) state: u64,
    pub(crate) entries: crate::fast_hash::NameMap<Rc<str>, CachedLookup>,
    pub(crate) answers: Option<Box<crate::fast_hash::AddressMap<u64, bool>>>,
}

impl MethodCache {
    /// Move the cache on to `state`, marking each lookup found under an
    /// earlier one stale and forgetting the `respond_to?` answers.
    pub(crate) fn move_to(&mut self, state: u64) {
        if self.state == state {
            return;
        }
        for (_, walks) in self.entries.values_mut() {
            *walks |= STALE_LOOKUP;
        }
        if let Some(answers) = &mut self.answers {
            answers.clear();
        }
        self.state = state;
    }
}

/// The key `respond_to?`'s answer for the Symbol with `bits` is kept under,
/// with private methods counted or not.
pub(crate) fn respond_to_key(bits: u64, include_private: bool) -> u64 {
    bits | u64::from(include_private)
}

/// The modules mixed into a class in lookup order, with the method state they
/// were worked out under, and again with the number of the include that
/// brought each in.
pub(crate) type LinearMixins = (u64, Rc<LinearMixinLists>);

/// The two forms of a class's worked-out mixins, behind one pointer so the
/// cache stays the size of one.
#[derive(Debug)]
pub(crate) struct LinearMixinLists {
    pub(crate) modules: Rc<[Rc<Class>]>,
    pub(crate) timed: Rc<[(Rc<Class>, u64)]>,
}

/// Runtime class definition with method table and inheritance.
pub struct Class {
    pub(crate) name: String,
    /// Ruby-visible name, set the first time an anonymous class is assigned
    /// to a constant. `name()` still returns the original (immutable) name —
    /// use `ruby_name()` to pick up the assigned override.
    pub(crate) assigned_name: RefCell<Option<String>>,
    /// The subclass of Module this module was made from, for a module
    /// `new` made on one, which is what its `class` answers.
    pub(crate) instance_of: RefCell<Option<Rc<Class>>>,
    pub(crate) superclass: Option<Rc<Class>>,
    pub(crate) methods: RefCell<crate::fast_hash::NameMap<String, Rc<Method>>>,
    pub(crate) instance_variables: RefCell<crate::fast_hash::NameSet<String>>,
    /// Class variables, constants, and class-level bookkeeping keyed by name.
    /// Insertion-ordered so `Module#class_variables` reports definition order.
    pub(crate) class_variables:
        RefCell<crate::fast_hash::NameIndexMap<String, crate::object::Object>>,
    /// Included modules, in reverse inclusion order (last included = first
    /// searched), each with the number `include_sequence` gave its include.
    pub(crate) mixins: RefCell<Vec<(Rc<Class>, u64)>>,
    /// Lazily-allocated singleton class attached to *this class object* — the
    /// thing `class << SomeClass; end` opens. Holds class-level (def self.x)
    /// methods once we start tracking them as a real class.
    pub(crate) singleton_class: RefCell<Option<Rc<Class>>>,
    /// Direct subclasses (weak refs to avoid keeping garbage subclasses alive).
    pub(crate) subclasses: RefCell<Vec<Weak<Class>>>,
    /// Whether this object is a module rather than a class. Modules and
    /// classes share this representation, and error messages name which one
    /// the receiver is.
    pub(crate) module_flag: std::cell::Cell<bool>,
    /// Frozen flag — once true, mutating methods (alias_method, define_method,
    /// include, etc.) raise FrozenError.
    pub(crate) frozen: std::cell::Cell<bool>,
    /// Current visibility state set by bare `private`/`public`/`protected`
    /// inside the class body. Methods defined while this is `private` are
    /// auto-marked as private. `protected` is treated like `private` for now.
    pub(crate) current_visibility: std::cell::Cell<&'static str>,
    /// Source location (file, line) of each constant assignment that
    /// produced a class_var on this class — `class Foo; X = 1; end`,
    /// `class Foo; class Bar; end; end`, etc. Returned by
    /// `Module#const_source_location` once the constant is bound.
    pub(crate) const_locations: RefCell<crate::fast_hash::NameMap<String, (String, i64)>>,
    /// What `find_method` found for each name. An entry from an earlier
    /// state is looked up again.
    pub(crate) method_cache: RefCell<MethodCache>,
    /// What `linear_mixins` answered, with the method state it was worked
    /// out under, which a change to any mixin chain moves on.
    pub(crate) linear_mixins_cache: RefCell<Option<LinearMixins>>,
    /// Whether the method table holds a `def self.name`, kept under a
    /// `__class__` name, which spares a lookup of one building that name
    /// when there is none.
    pub(crate) holds_class_methods: std::cell::Cell<bool>,
    /// Whether a module this extended left a copy of one of its methods
    /// here, under an `__ext__` name.
    pub(crate) holds_extended_copies: std::cell::Cell<bool>,
    /// Methods explicitly marked public on this class via `public :name` —
    /// distinct from "no entry" so we can override an inherited private
    /// without adding the method itself to this class's method table.
    pub(crate) public_overrides: RefCell<crate::fast_hash::NameSet<String>>,
    /// What few classes and modules are given, made the first time one of
    /// its parts is written.
    pub(crate) rare: std::cell::OnceCell<Box<RareParts>>,
}

/// The parts of a class or module few of them are given.
#[derive(Debug, Default, Clone)]
pub(crate) struct RareParts {
    /// Prepended modules, in reverse prepend order. These sit ahead of the
    /// class's own methods, so one of them shadows a same-named method here
    /// and the class's copy is what `super` reaches from it.
    pub(crate) prepends: RefCell<Vec<Rc<Class>>>,
    /// Names of methods whose visibility has been set to private.
    pub(crate) private_method_names: RefCell<crate::fast_hash::NameSet<String>>,
    /// Name set by `Module#set_temporary_name`. It takes precedence over the
    /// assigned name until the module gains a permanent one.
    pub(crate) temporary_name: RefCell<Option<String>>,
    /// Names of methods whose visibility has been set to protected. Like
    /// private, these cannot be called with an explicit receiver from
    /// outside, but they are reported as instance methods rather than
    /// private ones.
    pub(crate) protected_method_names: RefCell<crate::fast_hash::NameSet<String>>,
    /// `autoload :Const, "path"` registry. Maps constant name → unresolved
    /// path string (the value Ruby's `autoload?` returns verbatim).
    pub(crate) autoloads: RefCell<crate::fast_hash::NameMap<String, String>>,
    /// Constant names that *were* registered as autoloads, fired, and
    /// completed loading without actually defining the constant. MRI keeps
    /// these visible in `Module#constants` for a while afterward (so the
    /// name persists as an "unrealized" constant) even though `autoload?`
    /// and `const_defined?` both report nothing. Storing them separately
    /// here keeps `#constants` in sync without resurrecting the autoload.
    pub(crate) unrealized_autoloads: RefCell<crate::fast_hash::NameSet<String>>,
    /// Constant names marked private via `Module#private_constant`. When
    /// any of these is referenced via qualified `Mod::Const` access from
    /// outside the module's lexical scope, MRI raises NameError /private
    /// constant/.
    pub(crate) private_constants: RefCell<crate::fast_hash::NameSet<String>>,
    /// Constant names marked deprecated via `Module#deprecate_constant`.
    /// Reading one emits a "constant Mod::Const is deprecated" warning.
    pub(crate) deprecated_constants: RefCell<crate::fast_hash::NameSet<String>>,
    /// Source location (file, line) of each `autoload :Const, ...` call.
    /// Returned by `Module#const_source_location` when an autoload is
    /// pending or when another thread asks during a load.
    pub(crate) autoload_locations: RefCell<crate::fast_hash::NameMap<String, (String, i64)>>,
}

thread_local! {
    /// The parts a class or module given none of them reads.
    static NO_RARE_PARTS: &'static RareParts = Box::leak(Box::default());
}

impl Class {
    /// The parts few classes are given, read from an empty set for a class
    /// given none of them. Nothing may be written through this.
    pub(crate) fn rare(&self) -> &RareParts {
        match self.rare.get() {
            Some(parts) => parts,
            None => NO_RARE_PARTS.with(|parts| *parts),
        }
    }

    /// The parts few classes are given, when this class was given any.
    pub(crate) fn rare_given(&self) -> Option<&RareParts> {
        self.rare.get().map(|parts| &**parts)
    }

    /// The parts few classes are given, made for writing.
    pub(crate) fn rare_for_writing(&self) -> &RareParts {
        self.rare.get_or_init(Box::default)
    }

    /// A copy of the parts few classes are given, for a copy of the class,
    /// which takes no temporary name.
    pub(crate) fn rare_copy(&self) -> std::cell::OnceCell<Box<RareParts>> {
        let copy = std::cell::OnceCell::new();
        if let Some(parts) = self.rare.get() {
            let copied = (**parts).clone();
            *copied.temporary_name.borrow_mut() = None;
            let _ = copy.set(Box::new(copied));
        }
        copy
    }
}

/// A class is written out by name alone. Following what it holds would go on
/// forever, since each of its methods carries the class it was defined in.
impl std::fmt::Debug for Class {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Class").field("name", &self.name).finish()
    }
}
