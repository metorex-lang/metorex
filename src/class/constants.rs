// The constants a class holds, and the autoloads registered on it.

use super::*;

thread_local! {
    /// A number every change to a constant or an autoload registration
    /// moves on, so a constant read under an earlier one is not trusted.
    static CONSTANT_STATE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Each name any class has marked deprecated.
    static DEPRECATED_NAMES: std::cell::RefCell<std::collections::HashSet<String>> =
        std::cell::RefCell::new(std::collections::HashSet::new());
}

/// Whether some class has marked a constant of this name deprecated.
pub(crate) fn named_deprecated_somewhere(name: &str) -> bool {
    DEPRECATED_NAMES.with(|names| names.borrow().contains(name))
}

/// Mark every cached constant read out of date.
pub(crate) fn constant_state_changed() {
    CONSTANT_STATE.with(|state| state.set(state.get() + 1));
}

/// The number `constant_state_changed` moves on, which is also how many
/// times it has.
pub fn constant_state() -> u64 {
    CONSTANT_STATE.with(|state| state.get())
}

/// Whether `name` is written as a constant.
pub(crate) fn names_a_constant(name: &str) -> bool {
    name.starts_with(char::is_uppercase)
}

impl Class {
    /// Make a class with an optional superclass, recorded among the objects
    /// still alive.
    pub fn new(name: impl Into<String>, superclass: Option<Rc<Class>>) -> Rc<Self> {
        let made = Rc::new(Self::unrecorded(name, superclass));
        crate::object::live::record_class(&made);
        made
    }

    fn unrecorded(name: impl Into<String>, superclass: Option<Rc<Class>>) -> Self {
        Self {
            name: name.into(),
            assigned_name: RefCell::new(None),
            instance_of: RefCell::new(None),
            superclass,
            methods: RefCell::new(crate::fast_hash::NameMap::default()),
            instance_variables: RefCell::default(),
            class_variables: RefCell::new(crate::fast_hash::NameIndexMap::default()),
            mixins: RefCell::new(Vec::new()),
            public_overrides: RefCell::default(),
            singleton_class: RefCell::new(None),
            subclasses: RefCell::new(Vec::new()),
            module_flag: std::cell::Cell::new(false),
            frozen: std::cell::Cell::new(false),
            current_visibility: std::cell::Cell::new("public"),
            const_locations: RefCell::default(),
            rare: std::cell::OnceCell::new(),
            method_cache: RefCell::new(MethodCache::default()),
            linear_mixins_cache: RefCell::new(None),
            holds_class_methods: std::cell::Cell::new(false),
            holds_extended_copies: std::cell::Cell::new(false),
        }
    }

    /// Create a module: a class object that reports itself as a module.
    pub fn new_module(name: impl Into<String>) -> Rc<Self> {
        let module = Self::new(name, None);
        module.module_flag.set(true);
        module
    }

    /// Whether this object is a module rather than a class.
    pub fn is_module(&self) -> bool {
        self.module_flag.get()
    }

    /// The word Ruby uses for this object in error messages.
    pub fn kind_name(&self) -> &'static str {
        if self.is_module() { "Module" } else { "Class" }
    }

    /// Record where an autoload was registered (for
    /// `Module#const_source_location`).
    pub fn set_autoload_location(&self, name: impl Into<String>, file: String, line: i64) {
        self.rare_for_writing()
            .autoload_locations
            .borrow_mut()
            .insert(name.into(), (file, line));
    }

    /// Source location of an autoload registration, if any.
    pub fn get_autoload_location(&self, name: &str) -> Option<(String, i64)> {
        self.rare().autoload_locations.borrow().get(name).cloned()
    }

    /// Record where a constant was actually defined (for
    /// `Module#const_source_location`).
    pub fn set_const_location(&self, name: impl Into<String>, file: String, line: i64) {
        self.const_locations
            .borrow_mut()
            .insert(name.into(), (file, line));
    }

    /// Source location of a defined constant on this class, if any.
    pub fn get_const_location(&self, name: &str) -> Option<(String, i64)> {
        self.const_locations.borrow().get(name).cloned()
    }

    /// Forget the source location for a constant. Called by `remove_const` so
    /// a follow-up `autoload` registration's location surfaces through
    /// `Module#const_source_location` instead of the now-removed constant's.
    pub fn remove_const_location(&self, name: &str) {
        self.const_locations.borrow_mut().remove(name);
    }

    /// Mark `name` as a private constant — qualified access from outside
    /// the class raises NameError /private constant/.
    pub fn mark_private_constant(&self, name: impl Into<String>) {
        constant_state_changed();
        self.rare_for_writing()
            .private_constants
            .borrow_mut()
            .insert(name.into());
    }

    /// Whether `name` is marked private on this class.
    pub fn is_private_constant(&self, name: &str) -> bool {
        self.rare().private_constants.borrow().contains(name)
    }

    /// Remove the private flag from `name` (the inverse of
    /// `mark_private_constant`). Used by `Module#public_constant`.
    pub fn unmark_private_constant(&self, name: &str) {
        constant_state_changed();
        if let Some(parts) = self.rare_given() {
            parts.private_constants.borrow_mut().remove(name);
        }
    }

    /// Mark `name` as deprecated — reading it warns but still returns the
    /// value.
    pub fn mark_deprecated_constant(&self, name: impl Into<String>) {
        let name = name.into();
        constant_state_changed();
        DEPRECATED_NAMES.with(|names| names.borrow_mut().insert(name.clone()));
        self.rare_for_writing()
            .deprecated_constants
            .borrow_mut()
            .insert(name);
    }

    /// Whether `name` is marked deprecated on this class.
    pub fn is_deprecated_constant(&self, name: &str) -> bool {
        self.rare().deprecated_constants.borrow().contains(name)
    }

    /// Mark `name` as an autoload that fired, loaded its file, and didn't
    /// produce the constant. MRI keeps the name in `#constants` afterward.
    pub fn mark_unrealized_autoload(&self, name: impl Into<String>) {
        self.rare_for_writing()
            .unrealized_autoloads
            .borrow_mut()
            .insert(name.into());
    }

    /// Names of unrealized autoloads on this class.
    pub fn unrealized_autoload_names(&self) -> Vec<String> {
        self.rare()
            .unrealized_autoloads
            .borrow()
            .iter()
            .cloned()
            .collect()
    }

    /// Drop the unrealized-autoload bookkeeping for `name`.
    pub fn clear_unrealized_autoload(&self, name: &str) {
        constant_state_changed();
        if let Some(parts) = self.rare_given() {
            parts.unrealized_autoloads.borrow_mut().remove(name);
        }
    }

    /// Register an autoload mapping. `path` is stored verbatim (Ruby's
    /// `autoload?` returns whatever was passed in).
    pub fn set_autoload(&self, name: impl Into<String>, path: impl Into<String>) {
        constant_state_changed();
        self.rare_for_writing()
            .autoloads
            .borrow_mut()
            .insert(name.into(), path.into());
    }

    /// Return the autoload path registered on *this* class (no recursion).
    pub fn get_autoload(&self, name: &str) -> Option<String> {
        self.rare().autoloads.borrow().get(name).cloned()
    }

    /// Look up an autoload across this class and its ancestor chain
    /// (superclass + included mixins). Mirrors Ruby's `autoload?` recursion.
    pub fn lookup_autoload(&self, name: &str) -> Option<String> {
        if let Some(p) = self.get_autoload(name) {
            return Some(p);
        }
        for (mixin, _) in self.mixins.borrow().iter() {
            if let Some(p) = mixin.lookup_autoload(name) {
                return Some(p);
            }
        }
        if let Some(sc) = &self.superclass {
            return sc.lookup_autoload(name);
        }
        None
    }

    /// Remove the autoload entry for `name`, returning the previous path.
    pub fn remove_autoload(&self, name: &str) -> Option<String> {
        constant_state_changed();
        self.rare_given()
            .and_then(|parts| parts.autoloads.borrow_mut().remove(name))
    }

    /// All autoload-registered names on this class (no recursion). Listed by
    /// `Module#constants` even before the autoload fires, per Ruby semantics.
    pub fn autoload_names(&self) -> Vec<String> {
        self.rare().autoloads.borrow().keys().cloned().collect()
    }
}
