//! Objects wrapping a C pointer, typed by an `rb_data_type_t` or untyped
//! with a mark and a free function, and the allocator a class makes its
//! instances with.

use super::values::{Value, to_object, to_value};
use super::{Caller, called_from, raise};
use crate::class::Class;
use crate::error::MetorexError;
use crate::lexer::Position;
use crate::object::{Instance, Object};
use crate::object::{OptionView, View};
use crate::vm::VirtualMachine;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::rc::Rc;

/// MRI's `rb_data_type_t`, which C fills in and metorex only reads.
#[repr(C)]
pub struct DataType {
    wrap_struct_name: *const c_char,
    mark: *const c_void,
    free: *const c_void,
    size: Option<extern "C-unwind" fn(*const c_void) -> usize>,
    compact: *const c_void,
    reserved: *const c_void,
    parent: *const DataType,
    data: *const c_void,
    flags: Value,
}

/// The struct `RDATA` and `RTYPEDDATA` point C at: `struct RData` and
/// `struct RTypedData` share this layout, with the wrapped pointer last.
#[repr(C)]
struct DataSlot {
    flags: Value,
    klass: Value,
    mark_or_fields: usize,
    free_or_type: usize,
    data: *mut c_void,
}

/// A wrapped pointer, the type it was wrapped with when it is typed, and the
/// VALUE C knows the object by.
struct Wrapped {
    slot: Box<DataSlot>,
    data_type: Option<*const DataType>,
    value: Value,
    /// How many Data objects were made before this one.
    made: u64,
}

/// A mark or free function, which C hands the wrapped pointer.
type DataFunction = extern "C-unwind" fn(*mut c_void);

/// The free function that says to hand the pointer to `free`.
const DEFAULT_FREE: usize = usize::MAX;

impl Wrapped {
    /// What a collection needs to know of this object.
    fn collectable(&self) -> Collectable {
        let (mark, free) = self.functions();
        Collectable {
            value: self.value,
            made: self.made,
            mark,
            free,
            slot: &*self.slot as *const DataSlot,
            // The pinned copy is one reference, and every other one is
            // something reaching the object.
            outside: super::values::references_to(self.value).saturating_sub(1),
        }
    }

    /// The mark function and the free function, read from where C can still
    /// change them: the struct itself, or the type it names.
    fn functions(&self) -> (usize, usize) {
        match self.data_type {
            None => (self.slot.mark_or_fields, self.slot.free_or_type),
            Some(_) => {
                let data_type = self.slot.free_or_type as *const DataType;
                // SAFETY: the type C wrapped the pointer with outlives the
                // object.
                unsafe { ((*data_type).mark as usize, (*data_type).free as usize) }
            }
        }
    }
}

/// What a collection does with one Data object: its VALUE, its mark and free
/// functions, the pointer they are handed, and how many references besides
/// its pinned copy reach it.
#[derive(Clone, Copy)]
struct Collectable {
    value: Value,
    made: u64,
    mark: usize,
    free: usize,
    /// Where the wrapped pointer is kept, which stays put while the object is
    /// in the table or being freed. Each function is handed what it holds
    /// when it runs, since a free function run before may have changed it.
    slot: *const DataSlot,
    outside: usize,
}

impl Collectable {
    /// The pointer the object holds now.
    fn data(&self) -> *mut c_void {
        // SAFETY: the slot stays where it is while the object is in the
        // table or among those being freed, which is while this is used.
        unsafe { (*self.slot).data }
    }

    fn mark(&self) {
        run_data_function(self.mark, self.data());
    }

    fn free(&self) {
        let data = self.data();
        if self.free == DEFAULT_FREE {
            if !data.is_null() {
                // SAFETY: a pointer wrapped to be freed this way came from
                // malloc.
                unsafe { free(data) };
            }
            return;
        }
        run_data_function(self.free, data);
    }
}

fn run_data_function(address: usize, data: *mut c_void) {
    if address == 0 || data.is_null() {
        return;
    }
    // SAFETY: C gave the address of a function taking the wrapped pointer.
    let function: DataFunction = unsafe { std::mem::transmute(address as *const ()) };
    function(data);
}

/// Take every Data object `keep` does not hold on to out of the table,
/// answering what each one needs to be freed.
fn take_collectables(keep: impl Fn(&Collectable) -> bool) -> Vec<Collectable> {
    WRAPPED.with(|held| {
        let mut held = held.borrow_mut();
        let mut taken = Vec::new();
        let mut freeing = Vec::new();
        let keys: Vec<usize> = held.keys().copied().collect();
        for key in keys {
            let found = held[&key].collectable();
            if keep(&found) {
                continue;
            }
            taken.push(found);
            if let Some(wrapped) = held.remove(&key) {
                freeing.push((key, wrapped));
            }
        }
        FREEING.with(|being_freed| being_freed.borrow_mut().extend(freeing));
        // Freed in the order they were made.
        taken.sort_by_key(|found| found.made);
        taken
    })
}

fn every_collectable() -> Vec<Collectable> {
    WRAPPED.with(|held| held.borrow().values().map(Wrapped::collectable).collect())
}

/// The VALUEs of the Data objects something reaches, Ruby or a VALUE C
/// keeps or the mark function of one reached, and every VALUE the reached
/// ones' mark functions mark.
fn reached_values(
    every: &[Collectable],
) -> (
    std::collections::HashSet<Value>,
    std::collections::HashSet<Value>,
) {
    let roots = kept_by_c();
    let by_value: HashMap<Value, &Collectable> =
        every.iter().map(|found| (found.value, found)).collect();
    let mut reached: std::collections::HashSet<Value> = std::collections::HashSet::new();
    let mut marked: std::collections::HashSet<Value> = std::collections::HashSet::new();
    let mut waiting: Vec<&Collectable> = Vec::new();
    for found in every {
        if found.outside > 0 || roots.contains(&found.value) {
            reached.insert(found.value);
            waiting.push(found);
        }
    }
    while let Some(found) = waiting.pop() {
        for one in super::collection::marks_made_by(|| found.mark()) {
            marked.insert(one);
            if let Some(next) = by_value.get(&one)
                && reached.insert(one)
            {
                waiting.push(next);
            }
        }
    }
    (reached, marked)
}

/// The VALUEs C keeps: the ones it asked to keep alive, and the ones the C
/// API's own tables name.
fn kept_by_c() -> std::collections::HashSet<Value> {
    let mut kept: std::collections::HashSet<Value> =
        super::collection::roots().into_iter().collect();
    super::flags::named_values(&mut kept);
    super::io::named_values(&mut kept);
    super::arrays::named_values(&mut kept);
    super::sequences::named_values(&mut kept);
    super::string_functions::named_values(&mut kept);
    super::digests::named_values(&mut kept);
    super::objects::named_values(&mut kept);
    super::encodings::named_values(&mut kept);
    super::exiting::named_values(&mut kept);
    kept
}

/// The VALUEs C may still reach: what it keeps, what the reached Data
/// objects mark, and every Data object, which is freed apart from the rest.
fn values_c_reaches(every: &[Collectable]) -> std::collections::HashSet<Value> {
    let (_, mut kept) = reached_values(every);
    kept.extend(kept_by_c());
    kept.extend(every.iter().map(|found| found.value));
    kept
}

/// The class variable holding the address of the allocator C gave a class.
pub(crate) const ALLOCATOR_VAR: &str = "__c_allocator__";

thread_local! {
    /// The wrapped pointer of every Data object, by the address of the
    /// instance. Each stays pinned until it is freed, so no address is
    /// reused while it is here.
    static WRAPPED: RefCell<HashMap<usize, Wrapped>> = RefCell::new(HashMap::new());
    /// The Data objects a collection is freeing, kept until every free
    /// function has run, since one may write to another freed with it, as
    /// markly's free function clears the pointer of each child node's
    /// object.
    static FREEING: RefCell<HashMap<usize, Wrapped>> = RefCell::new(HashMap::new());
    /// How many Data objects have been made.
    static MADE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn instance_key(object: &Object) -> Option<usize> {
    match object.view() {
        View::Instance(instance) => Some(Rc::as_ptr(instance) as usize),
        _ => None,
    }
}

/// Whether `object` wraps a C pointer.
/// The pointer the Data object `object` wraps.
pub(super) fn wrapped_pointer(object: Value) -> *mut c_void {
    // SAFETY: the slot of a Data object stays where it was made.
    unsafe { (*(rb_metorex_data_struct(object) as *const DataSlot)).data }
}

pub(super) fn is_data(object: &Object) -> bool {
    instance_key(object).is_some_and(|key| WRAPPED.with(|held| held.borrow().contains_key(&key)))
}

fn data_type_of(object: &Object) -> Option<*const DataType> {
    let key = instance_key(object)?;
    WRAPPED.with(|held| {
        held.borrow()
            .get(&key)
            .and_then(|wrapped| wrapped.data_type)
    })
}

fn type_name(data_type: *const DataType) -> String {
    // SAFETY: an `rb_data_type_t` names its struct with a C string.
    unsafe { CStr::from_ptr((*data_type).wrap_struct_name) }
        .to_string_lossy()
        .into_owned()
}

fn wrap(
    klass: Value,
    data: *mut c_void,
    first: usize,
    second: usize,
    data_type: Option<*const DataType>,
) -> Value {
    let class = match klass {
        0 => match super::calls::top_level_module("Object").view() {
            View::Class(class) => class.clone(),
            _ => unreachable!("Object is a class"),
        },
        _ => super::exports::class_from(klass),
    };
    let instance = Instance::new(class);
    let object = Object::Instance(Rc::clone(&instance));
    let value = to_value(&object);
    let slot = Box::new(DataSlot {
        flags: 0,
        klass,
        mark_or_fields: first,
        free_or_type: second,
        data,
    });
    let key = Rc::as_ptr(&instance) as usize;
    WRAPPED.with(|held| {
        held.borrow_mut().insert(
            key,
            Wrapped {
                slot,
                data_type,
                value,
                made: MADE.with(|made| made.replace(made.get() + 1)),
            },
        )
    });
    value
}

#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_data_object_wrap(
    klass: Value,
    data: *mut c_void,
    mark: *const c_void,
    free: *const c_void,
) -> Value {
    wrap(klass, data, mark as usize, free as usize, None)
}

#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_data_typed_object_wrap(
    klass: Value,
    data: *mut c_void,
    data_type: *const DataType,
) -> Value {
    wrap(klass, data, 0, data_type as usize, Some(data_type))
}

/// A Data object wrapping `size` zeroed bytes, for `Data_Make_Struct`.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_data_object_zalloc(
    klass: Value,
    size: usize,
    mark: *const c_void,
    free: *const c_void,
) -> Value {
    rb_data_object_wrap(klass, zeroed(size), mark, free)
}

/// A typed Data object wrapping `size` zeroed bytes, for
/// `TypedData_Make_Struct`.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_data_typed_object_zalloc(
    klass: Value,
    size: usize,
    data_type: *const DataType,
) -> Value {
    rb_data_typed_object_wrap(klass, zeroed(size), data_type)
}

unsafe extern "C" {
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn free(pointer: *mut c_void);
}

fn zeroed(size: usize) -> *mut c_void {
    // SAFETY: calloc takes a count and a size and answers memory C frees.
    unsafe { calloc(1, size.max(1)) }
}

fn expected_data(object: &Object) -> ! {
    raise(crate::vm::errors::simple_exception(
        "TypeError",
        &format!(
            "wrong argument type {} (expected Data)",
            displayed_class(object)
        ),
        called_from(),
    ))
}

/// The struct `RDATA` and `RTYPEDDATA` read and write the wrapped pointer
/// through.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_metorex_data_struct(object: Value) -> *mut c_void {
    let held = to_object(object);
    let Some(key) = instance_key(&held) else {
        expected_data(&held)
    };
    let slot = WRAPPED
        .with(|wrapped| {
            wrapped
                .borrow_mut()
                .get_mut(&key)
                .map(|found| &mut *found.slot as *mut DataSlot as *mut c_void)
        })
        .or_else(|| {
            FREEING.with(|being_freed| {
                being_freed
                    .borrow_mut()
                    .get_mut(&key)
                    .map(|found| &mut *found.slot as *mut DataSlot as *mut c_void)
            })
        });
    slot.unwrap_or_else(|| expected_data(&held))
}

#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_metorex_typeddata_p(object: Value) -> i32 {
    data_type_of(&to_object(object)).is_some() as i32
}

/// Whether `child` is `parent` or reaches it through its parents.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_typeddata_inherited_p(
    child: *const DataType,
    parent: *const DataType,
) -> i32 {
    let mut current = child;
    while !current.is_null() {
        if std::ptr::eq(current, parent) {
            return 1;
        }
        // SAFETY: each `rb_data_type_t` C passes names its parent or NULL.
        current = unsafe { (*current).parent };
    }
    0
}

#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_typeddata_is_kind_of(object: Value, data_type: *const DataType) -> i32 {
    data_type_of(&to_object(object))
        .is_some_and(|held| rb_typeddata_inherited_p(held, data_type) == 1) as i32
}

/// The class a TypeError names for `object`, or `nil`, `true` or `false`.
fn displayed_class(object: &Object) -> String {
    match object.view() {
        View::Nil => "nil".to_string(),
        View::Bool(true) => "true".to_string(),
        View::Bool(false) => "false".to_string(),
        _ => super::calls::class_name_of(object.clone()),
    }
}

/// The pointer a typed Data object wraps, refusing an object that is not
/// one of `data_type` or a type descending from it.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_check_typeddata(
    object: Value,
    data_type: *const DataType,
) -> *mut c_void {
    let held = to_object(object);
    let actual = match data_type_of(&held) {
        Some(held_type) if rb_typeddata_inherited_p(held_type, data_type) == 1 => {
            // SAFETY: the slot of a Data object stays where it was made.
            return unsafe { (*(rb_metorex_data_struct(object) as *const DataSlot)).data };
        }
        Some(held_type) => type_name(held_type),
        None => displayed_class(&held),
    };
    raise(crate::vm::errors::simple_exception(
        "TypeError",
        &format!(
            "wrong argument type {} (expected {})",
            actual,
            type_name(data_type)
        ),
        called_from(),
    ))
}

/// What each `T_*` tag is called in a TypeError, by tag.
const TYPE_NAMES: [&str; 0x17] = [
    "",
    "Object",
    "Class",
    "Module",
    "Float",
    "String",
    "Regexp",
    "Array",
    "Hash",
    "Struct",
    "Integer",
    "File",
    "Data",
    "MatchData",
    "Complex",
    "Rational",
    "",
    "nil",
    "true",
    "false",
    "Symbol",
    "Integer",
    "undef",
];
const T_DATA: i32 = 0x0c;

/// Refuses `object` unless its type tag is `expected`. A typed Data object
/// is refused for T_DATA as well, since its pointer is checked by type.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_check_type(object: Value, expected: i32) {
    let held = to_object(object);
    let typed_data = expected == T_DATA && data_type_of(&held).is_some();
    if !typed_data && super::subclasses::rb_type(object) == expected {
        return;
    }
    let name = usize::try_from(expected)
        .ok()
        .and_then(|tag| TYPE_NAMES.get(tag))
        .filter(|name| !name.is_empty());
    let Some(name) = name else {
        raise(crate::vm::errors::simple_exception(
            "fatal",
            &format!(
                "unknown type 0x{:x} (0x{:x} given)",
                expected,
                super::subclasses::rb_type(object)
            ),
            called_from(),
        ))
    };
    raise(crate::vm::errors::simple_exception(
        "TypeError",
        &format!(
            "wrong argument type {} (expected {})",
            displayed_class(&held),
            name
        ),
        called_from(),
    ))
}

/// Makes the instances of `klass` and its subclasses with `allocator`,
/// which takes the class and answers the new object. A NULL allocator
/// leaves the class with none, so `allocate` refuses it.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_define_alloc_func(klass: Value, allocator: *const ()) {
    let class = super::exports::class_from(klass);
    class.set_class_var(ALLOCATOR_VAR, Object::Int(allocator as i64));
}

/// The address of the allocator C gave `class` or a superclass, 0 for one
/// it took away, or None when C gave none.
pub(super) fn allocator_of(class: &Rc<Class>) -> Option<i64> {
    match class.lookup_class_var(ALLOCATOR_VAR).view() {
        Some(View::Int(address)) => Some(address),
        _ => None,
    }
}

/// The bytes `ObjectSpace.memsize_of` counts for what a typed Data object
/// wraps, through its type's size function.
pub(crate) fn wrapped_size(object: &Object) -> usize {
    let Some(key) = instance_key(object) else {
        return 0;
    };
    let found = WRAPPED.with(|held| {
        held.borrow().get(&key).and_then(|wrapped| {
            wrapped
                .data_type
                .map(|data_type| (data_type, wrapped.slot.data))
        })
    });
    match found {
        // SAFETY: the type C wrapped the pointer with outlives the object.
        Some((data_type, data)) => match unsafe { (*data_type).size } {
            Some(size) => size(data),
            None => 0,
        },
        None => 0,
    }
}

impl VirtualMachine {
    /// Let go of every object handed to C that C no longer reaches, and free
    /// every Data object nothing reaches any more, running each one's free
    /// function. A call into C that has not returned may hold VALUEs in its
    /// locals, so nothing is let go of while one is on any stack.
    pub(crate) fn collect_unreached_data(
        &mut self,
        position: Position,
    ) -> Result<(), MetorexError> {
        if super::c_frames_exist() {
            return Ok(());
        }
        // Letting go of an object can leave a Data object it held with
        // nothing else reaching it, so this runs until nothing more is let
        // go of.
        loop {
            let every = every_collectable();
            let kept = super::enter(self, Caller::at(position), || values_c_reaches(&every))?;
            if super::values::unpin_all_but(&kept) == 0 {
                break;
            }
        }
        let every = every_collectable();
        if every.is_empty() {
            return Ok(());
        }
        let unreached = super::enter(self, Caller::at(position), || {
            let (reached, _) = reached_values(&every);
            let unreached = take_collectables(|found| reached.contains(&found.value));
            for found in &unreached {
                found.free();
            }
            FREEING.with(|being_freed| being_freed.borrow_mut().clear());
            unreached
        })?;
        for found in unreached {
            super::values::unpin(found.value);
        }
        Ok(())
    }

    /// Run the free function of every Data object left, as the program ends.
    pub(crate) fn free_remaining_data(&mut self) {
        let caller = Caller::at(Position::new(0, 0, 0));
        let _ = super::enter(self, caller, || {
            for found in take_collectables(|_| false) {
                found.free();
            }
            FREEING.with(|being_freed| being_freed.borrow_mut().clear());
        });
    }

    /// A new instance of `class` from the allocator C gave it or a
    /// superclass, or None when none has one.
    pub(crate) fn allocate_through_c(
        &mut self,
        class: &Rc<Class>,
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        if super::objects::allocating_without_c() {
            return Ok(None);
        }
        let Some(address) = allocator_of(class) else {
            return Ok(None);
        };
        if address == 0 {
            let message = format!("allocator undefined for {}", class.ruby_name());
            return Err(crate::vm::errors::simple_exception(
                "TypeError",
                &message,
                position,
            ));
        }
        // SAFETY: `rb_define_alloc_func` was handed a function taking the
        // class and answering the object it made.
        let allocator: extern "C-unwind" fn(Value) -> Value =
            unsafe { std::mem::transmute(address as usize as *const ()) };
        let klass = to_value(&Object::Class(Rc::clone(class)));
        let made = super::enter(self, Caller::at(position), || allocator(klass))?;
        Ok(Some(to_object(made)))
    }
}
