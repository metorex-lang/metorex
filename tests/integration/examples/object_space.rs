use super::run_example;

/// The expected output of both `object_space/finalizers` variants. The
/// report of the finalizer that raised goes to stderr.
const FINALIZERS_OUTPUT: &str = concat!(
    "true\n",
    "true\n",
    "\"cannot define finalizer for Symbol\"\n",
    "\"wrong type argument Object (should be callable)\"\n",
    "first finalized\n",
    "second finalized\n",
    "third finalized\n",
);

#[test]
fn test_object_space_finalizers_execution() {
    let output = run_example("object_space/finalizers.rb");
    assert_eq!(output, FINALIZERS_OUTPUT);
}

#[test]
fn test_object_space_finalizers_no_parens_execution() {
    let output = run_example("object_space/finalizers_no_parens.rb");
    assert_eq!(output, FINALIZERS_OUTPUT);
}

/// The expected output of both `object_space/each_object` variants.
const EACH_OBJECT_OUTPUT: &str = concat!(
    "2\n",
    "[:in_a_hash, :in_an_array]\n",
    "Enumerator\n",
    "[:in_a_hash, :in_an_array]\n",
    "3\n",
    "true\n",
    "\"class or module required\"\n",
    "[1, 1, false]\n",
);

#[test]
fn test_object_space_each_object_execution() {
    let output = run_example("object_space/each_object.rb");
    assert_eq!(output, EACH_OBJECT_OUTPUT);
}

#[test]
fn test_object_space_each_object_no_parens_execution() {
    let output = run_example("object_space/each_object_no_parens.rb");
    assert_eq!(output, EACH_OBJECT_OUTPUT);
}

/// The expected output of both `object_space/gc_latest_info` variants.
const GC_LATEST_INFO_OUTPUT: &str = concat!(
    "[:major_by, :need_major_by, :gc_by, :have_finalizer, :immediate_sweep, :state, :weak_references_count]\n",
    "{major_by: :force, need_major_by: nil, gc_by: :method, have_finalizer: false, immediate_sweep: true, state: :none, weak_references_count: 0}\n",
    "true\n",
    "8\n",
    "[:method, :none]\n",
    "unknown key: unknown\n",
    "non-hash or symbol given\n",
);

#[test]
fn test_object_space_gc_latest_info_execution() {
    let output = run_example("object_space/gc_latest_info.rb");
    assert_eq!(output, GC_LATEST_INFO_OUTPUT);
}

#[test]
fn test_object_space_gc_latest_info_no_parens_execution() {
    let output = run_example("object_space/gc_latest_info_no_parens.rb");
    assert_eq!(output, GC_LATEST_INFO_OUTPUT);
}

/// The expected output of both `object_space/gc_answers_object_methods`
/// variants.
const GC_ANSWERS_OBJECT_METHODS_OUTPUT: &str =
    "\"answered for GC\"\n\"answered for ObjectSpace\"\ntrue\n";

#[test]
fn test_object_space_gc_answers_object_methods_execution() {
    let output = run_example("object_space/gc_answers_object_methods.rb");
    assert_eq!(output, GC_ANSWERS_OBJECT_METHODS_OUTPUT);
}

#[test]
fn test_object_space_gc_answers_object_methods_no_parens_execution() {
    let output = run_example("object_space/gc_answers_object_methods_no_parens.rb");
    assert_eq!(output, GC_ANSWERS_OBJECT_METHODS_OUTPUT);
}

/// The expected output of both `object_space/cycles` variants.
const CYCLES_OUTPUT: &str = concat!(
    "before\n",
    "pair finalized\n",
    "holder finalized\n",
    "after\n",
    "true\n",
    "2\n",
    "1\n",
    "kept value\n",
    "true\n",
    "true\n",
    "true\n",
);

#[test]
fn test_object_space_cycles_execution() {
    let output = run_example("object_space/cycles.rb");
    assert_eq!(output, CYCLES_OUTPUT);
}

#[test]
fn test_object_space_cycles_no_parens_execution() {
    let output = run_example("object_space/cycles_no_parens.rb");
    assert_eq!(output, CYCLES_OUTPUT);
}

#[test]
fn cycles_are_freed_by_routine_collections_and_survivors_by_gc_start() {
    let output = run_example("object_space/generations.rb");
    assert_eq!(output, "true\n2\n0\n0\n");
}

/// The expected output of both `object_space/cycle_shapes` variants.
const CYCLE_SHAPES_OUTPUT: &str = "first finalized\n0\n0\n0\n0\n";

#[test]
fn test_object_space_cycle_shapes_execution() {
    let output = run_example("object_space/cycle_shapes.rb");
    assert_eq!(output, CYCLE_SHAPES_OUTPUT);
}

#[test]
fn test_object_space_cycle_shapes_no_parens_execution() {
    let output = run_example("object_space/cycle_shapes_no_parens.rb");
    assert_eq!(output, CYCLE_SHAPES_OUTPUT);
}

#[test]
fn an_object_with_a_singleton_class_is_collected_once_nothing_holds_it() {
    let output = run_example("object_space/objects_with_singleton_classes_are_collected.rb");
    assert_eq!(output, "1\n0\ntrue\n");
}

#[test]
fn freeing_a_method_object_leaves_the_variables_its_method_closes_over() {
    let output = run_example("object_space/methods_sharing_a_blocks_variables.rb");
    assert_eq!(output, "\"kept name\"\n");
}

#[test]
fn a_weak_key_map_asks_only_the_key_looked_up_for_its_hash() {
    let output = run_example("object_space/weak_key_map_lookups.rb");
    assert_eq!(output, "300\n1\ntrue\n14\nfalse\n6\nfalse\n");
}

#[test]
fn test_object_space_weak_map_entries_execution() {
    let output = run_example("object_space/weak_map_entries.rb");
    assert_eq!(
        output,
        "500\nvalue 0\nvalue 499\nnil\ntrue\nreplaced\n500\n10\nvalue 20\nnil\nObject\n499\nnil\nreplaced\n"
    );
}
