// Basic Object Tests - creation, type checking, variables, and ObjectHash

use metorex::object::View;
use metorex::object::{BlockStatement, Class, Method, Object, ObjectHash};
use std::collections::HashMap;
use std::rc::Rc;

#[test]
fn test_nil_object() {
    let obj = Object::Nil;
    assert_eq!(obj.type_name(), "Nil");
    assert!(!obj.is_truthy());
    assert_eq!(format!("{}", obj), "nil");
}

#[test]
fn test_bool_object() {
    let obj_true = Object::Bool(true);
    let obj_false = Object::Bool(false);

    assert_eq!(obj_true.type_name(), "Bool");
    assert!(obj_true.is_truthy());
    assert!(!obj_false.is_truthy());
    assert_eq!(format!("{}", obj_true), "true");
    assert_eq!(format!("{}", obj_false), "false");
}

#[test]
fn test_int_object() {
    let obj = Object::Int(42);
    assert_eq!(obj.type_name(), "Int");
    assert!(obj.is_truthy());
    assert_eq!(format!("{}", obj), "42");
}

#[test]
fn test_float_object() {
    let obj = Object::Float(3.14);
    assert_eq!(obj.type_name(), "Float");
    assert!(obj.is_truthy());
    assert_eq!(format!("{}", obj), "3.14");
}

#[test]
fn test_string_object() {
    let obj = Object::string("hello");
    assert_eq!(obj.type_name(), "String");
    assert!(obj.is_truthy());
    assert_eq!(format!("{}", obj), "hello");
}

#[test]
fn test_array_object() {
    let obj = Object::array(vec![Object::Int(1), Object::Int(2), Object::Int(3)]);
    assert_eq!(obj.type_name(), "Array");
    assert!(obj.is_truthy());
    assert_eq!(format!("{}", obj), "[1, 2, 3]");
}

#[test]
fn test_empty_array() {
    let obj = Object::empty_array();
    assert_eq!(obj.type_name(), "Array");
    assert_eq!(format!("{}", obj), "[]");
}

#[test]
fn test_dict_object() {
    let mut map = metorex::object::HashEntries::default();
    map.insert("x".into(), Object::Int(1));
    map.insert("y".into(), Object::Int(2));
    let obj = Object::dict(map);
    assert_eq!(obj.type_name(), "Dict");
    assert!(obj.is_truthy());
    let output = format!("{}", obj);
    // A String key renders as `"x" => 1`, the way Ruby shows one.
    assert!(output.contains("\"x\" => 1") || output.contains("\"y\" => 2"));
}

#[test]
fn test_empty_dict() {
    let obj = Object::empty_dict();
    assert_eq!(obj.type_name(), "Dict");
    assert_eq!(format!("{}", obj), "{}");
}

#[test]
fn test_class_object() {
    let class = Class::new("MyClass", None);
    let obj = Object::Class(class);
    assert_eq!(obj.type_name(), "Class");
    assert_eq!(format!("{}", obj), "MyClass");
}

#[test]
fn test_instance_object() {
    let class = Class::new("MyClass", None);
    let obj = Object::instance(class);
    assert_eq!(obj.type_name(), "Instance");
    let display = format!("{}", obj);
    assert!(
        display.starts_with("#<MyClass:0x") && display.ends_with('>'),
        "unexpected display: {display}"
    );
}

#[test]
fn test_exception_object() {
    let obj = Object::exception("RuntimeError", "Something went wrong");
    assert_eq!(obj.type_name(), "Exception");
    assert_eq!(format!("{}", obj), "RuntimeError: Something went wrong");
}

#[test]
fn test_result_ok() {
    let obj = Object::ok(Object::Int(42));
    assert_eq!(obj.type_name(), "Result");
    assert_eq!(format!("{}", obj), "Ok(42)");
}

#[test]
fn test_result_err() {
    let obj = Object::err(Object::string("error"));
    assert_eq!(obj.type_name(), "Result");
    assert_eq!(format!("{}", obj), "Err(error)");
}

#[test]
fn test_set_object() {
    let obj = Object::empty_set();
    assert_eq!(obj.type_name(), "Set");
    assert_eq!(format!("{}", obj), "Set[]");
}

#[test]
fn test_symbol_type_name() {
    let obj = Object::symbol("hello".to_string());
    assert_eq!(obj.type_name(), "Symbol");
}

#[test]
fn test_native_function_type_name() {
    let obj = Object::NativeFunction("puts".to_string());
    assert_eq!(obj.type_name(), "NativeFunction");
}

#[test]
fn test_method_type_name() {
    let method = Method::new("foo".to_string(), vec![], vec![]);
    let obj = Object::Method(Rc::new(method));
    assert_eq!(obj.type_name(), "Method");
}

#[test]
fn test_block_type_name() {
    let block = BlockStatement::new(vec![], vec![], Default::default());
    let obj = Object::Block(Rc::new(block));
    assert_eq!(obj.type_name(), "Block");
}

#[test]
fn test_module_type_name() {
    let module_class = Class::new("MyModule", None);
    let obj = Object::Module(module_class);
    assert_eq!(obj.type_name(), "Module");
}

#[test]
fn test_binding_type_name() {
    use metorex::object::Binding;
    let binding = Binding::new(HashMap::new());
    let obj = Object::Binding(Rc::new(binding));
    assert_eq!(obj.type_name(), "Binding");
}

#[test]
fn test_instance_variables() {
    let class = Class::new("Person", None);
    let obj = Object::instance(Rc::clone(&class));

    if let View::Instance(inst) = obj.view() {
        let mut instance = inst.borrow_mut();
        instance.set_var("name".to_string(), Object::string("Alice"));
        instance.set_var("age".to_string(), Object::Int(30));

        assert_eq!(instance.get_var("name"), Some(&Object::string("Alice")));
        assert_eq!(instance.get_var("age"), Some(&Object::Int(30)));
        assert_eq!(instance.get_var("nonexistent"), None);
    } else {
        panic!("Expected Instance object");
    }
}

#[test]
fn test_class_methods() {
    let class = Class::new("Calculator", None);
    let method = Rc::new(Method::new(
        "add".to_string(),
        vec!["x".to_string(), "y".to_string()],
        vec![],
    ));
    class.define_method("add", method);

    assert!(class.find_method("add").is_some());
    assert!(class.find_method("nonexistent").is_none());
}

#[test]
fn test_class_variables() {
    let class = Class::new("Counter", None);
    class.set_class_var("count", Object::Int(0));

    assert_eq!(class.get_class_var("count"), Some(Object::Int(0)));
    assert_eq!(class.get_class_var("nonexistent"), None);
}

#[test]
fn test_object_hash() {
    let hash1 = ObjectHash::from_object(&Object::Int(42));
    let hash2 = ObjectHash::from_object(&Object::Int(42));
    assert_eq!(hash1, hash2);

    let hash3 = ObjectHash::from_object(&Object::string("hello"));
    assert_ne!(hash1, hash3);

    // An Array is an element too, told apart by what it holds.
    let hash4 = ObjectHash::from_object(&Object::empty_array());
    assert!(hash4.is_some());

    // A Proc has no stable rendering to be told apart by.
    let hash5 = ObjectHash::from_object(&Object::NativeFunction("puts".to_string()));
    assert!(hash5.is_none());
}

#[test]
fn test_object_hash_nil() {
    let hash = ObjectHash::from_object(&Object::Nil);
    assert!(hash.is_some());
    let hash2 = ObjectHash::from_object(&Object::Nil);
    assert_eq!(hash, hash2);
}

#[test]
fn test_object_hash_bool() {
    let hash_true = ObjectHash::from_object(&Object::Bool(true));
    let hash_false = ObjectHash::from_object(&Object::Bool(false));
    assert!(hash_true.is_some());
    assert!(hash_false.is_some());
    assert_ne!(hash_true, hash_false);
}

#[test]
fn test_object_hash_float() {
    let hash = ObjectHash::from_object(&Object::Float(3.14));
    assert!(hash.is_some());
    let hash2 = ObjectHash::from_object(&Object::Float(3.14));
    assert_eq!(hash, hash2);
}

#[test]
fn test_object_hash_symbol() {
    let hash = ObjectHash::from_object(&Object::symbol("foo".to_string()));
    assert!(hash.is_some());
    let str_hash = ObjectHash::from_object(&Object::string("foo"));
    assert_ne!(hash, str_hash);
}

// ── is_falsy, exceptions, heap, error (from additional_tests) ───────────────

#[test]
fn test_is_falsy() {
    assert!(Object::Nil.is_falsy());
    assert!(Object::Bool(false).is_falsy());
    assert!(!Object::Bool(true).is_falsy());
    assert!(!Object::Int(0).is_falsy());
}

#[test]
fn test_exception_with_cause() {
    let cause = Object::exception("RuntimeError", "original error");
    let exc = Object::exception_with_cause("RuntimeError", "wrapper error", cause);
    if let View::Exception(exc_ref) = exc.view() {
        let exc_inner = exc_ref.borrow();
        assert_eq!(exc_inner.message, "wrapper error");
        assert!(exc_inner.cause.is_some());
    } else {
        panic!("Expected exception object");
    }
}

#[test]
fn test_heap_allocate() {
    use metorex::vm::Heap;
    let mut heap = Heap::default();
    assert_eq!(heap.allocation_count(), 0);
    heap.allocate(Object::Int(1));
    assert_eq!(heap.allocation_count(), 1);
    heap.allocate(Object::string("hello"));
    assert_eq!(heap.allocation_count(), 2);
}

#[test]
fn test_metorex_error_from_io_error() {
    use metorex::error::MetorexError;
    let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
    let metorex_err: MetorexError = io_err.into();
    let msg = metorex_err.to_string();
    assert!(msg.contains("file not found"));
}

#[test]
fn an_object_is_eight_bytes() {
    assert_eq!(std::mem::size_of::<Object>(), 8);
}

#[test]
fn a_string_fits_the_80_byte_malloc_size_class() {
    let counts = 2 * std::mem::size_of::<usize>();
    assert!(std::mem::size_of::<metorex::object::StringValue>() + counts <= 80);
}

#[test]
fn integers_read_back_on_both_sides_of_the_inline_range() {
    for number in [
        0,
        -1,
        (1 << 62) - 1,
        -(1 << 62),
        1 << 62,
        -(1 << 62) - 1,
        i64::MAX,
        i64::MIN,
    ] {
        assert_eq!(Object::Int(number).view(), View::Int(number));
    }
}

#[test]
fn floats_read_back_inside_and_outside_the_inline_range() {
    for number in [
        0.0,
        -0.0,
        1.0,
        0.1,
        -2.5,
        1e300,
        -1e-300,
        f64::MAX,
        f64::MIN_POSITIVE,
        5e-324,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        let View::Float(read) = Object::Float(number).view() else {
            panic!("{number} did not read back as a Float");
        };
        assert_eq!(read.to_bits(), number.to_bits());
    }
}

#[test]
fn a_float_that_is_not_a_number_reads_back_as_not_a_number() {
    let View::Float(read) = Object::Float(f64::NAN).view() else {
        panic!("NaN did not read back as a Float");
    };
    assert!(read.is_nan());
}

#[test]
fn nil_true_and_false_hold_the_bits_c_extensions_test() {
    assert_eq!(
        (
            Object::Bool(false).bits(),
            Object::Nil.bits(),
            Object::Bool(true).bits()
        ),
        (0x00, 0x08, 0x14)
    );
}

#[test]
fn a_copy_of_a_heap_value_shares_its_parts() {
    let array = Object::array(vec![Object::Int(1)]);
    let copy = array.clone();
    let (View::Array(held), View::Array(copied)) = (array.view(), copy.view()) else {
        panic!("an Array did not read back as one");
    };
    assert!(Rc::ptr_eq(held, copied));
}

#[test]
fn a_symbol_is_held_inline_and_reads_back_its_name() {
    let symbol = Object::symbol("maintenance_window");
    let View::Symbol(name) = symbol.view() else {
        panic!("a Symbol did not read back as one");
    };
    assert_eq!(
        (symbol.bits() & 0xff, name.as_str().to_string()),
        (0x0c, "maintenance_window".to_string())
    );
}

#[test]
fn two_symbols_with_one_name_hold_the_same_bits() {
    assert_eq!(
        Object::symbol("retry_after").bits(),
        Object::symbol("retry_after").bits()
    );
}

#[test]
fn an_instance_and_its_cell_fit_the_80_byte_size_class() {
    let counts = 2 * std::mem::size_of::<usize>();
    let borrow_flag = std::mem::size_of::<usize>();
    assert!(std::mem::size_of::<metorex::object::Instance>() + counts + borrow_flag <= 80);
}

#[test]
fn a_block_shows_what_it_closed_over_and_the_locals_listed_where_it_was_written() {
    let block = Object::Block(Rc::new(BlockStatement::new(
        vec![],
        vec![],
        Default::default(),
    )));
    let shown = format!("{block:?}");
    assert!(shown.contains("captured_vars: Captures"), "{shown}");
    assert!(shown.contains("reserved_names: []"), "{shown}");
}

#[test]
fn a_block_and_its_counts_fit_the_80_byte_size_class() {
    let counts = 2 * std::mem::size_of::<usize>();
    assert!(std::mem::size_of::<BlockStatement>() + counts <= 80);
}

#[test]
fn a_class_and_its_counts_fit_the_512_byte_size_class() {
    let counts = 2 * std::mem::size_of::<usize>();
    assert!(std::mem::size_of::<Class>() + counts <= 512);
}
