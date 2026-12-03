use crate::common::EXAMPLES_DIR;
use std::process::Command;

use super::run_example;

/// Run an example that is expected to fail, returning stderr.
fn run_example_expect_error(path: &str) -> String {
    let binary = env!("CARGO_BIN_EXE_metorex");
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let full_path = format!("{}/{}", EXAMPLES_DIR, path);
    let mut cmd = Command::new(binary);
    cmd.current_dir(manifest_dir).arg(&full_path);

    let output = cmd.output().expect("failed to execute example");
    assert!(
        !output.status.success(),
        "expected example {} to fail but it succeeded",
        path,
    );

    String::from_utf8(output.stderr).expect("stderr was not utf8")
}

#[test]
fn test_file_tracking_simple_execution() {
    let output = run_example("file_tracking/simple.rb");
    assert_eq!(output, "File tracking works\n");
}

#[test]
fn test_require_basic_execution() {
    let expected = "from helper\nhelper method called\n";
    let output = run_example("require/basic.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_deduplication_execution() {
    let expected = "counter loaded\n";
    let output = run_example("require/deduplication.rb");
    assert_eq!(output, expected);
}

#[test]
fn a_require_from_a_second_thread_waits_for_the_load_another_thread_is_running() {
    let expected = "[true, true, true]\n1\n[true, true, true]\n1\n[true, true, true]\n";
    let output = run_example("require/concurrent_require.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_nested_execution() {
    let expected = "util_a loaded\nutil_b loaded\nmain file\n";
    let output = run_example("require/nested.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_return_values_execution() {
    let expected = "true\nfalse\n";
    let output = run_example("require/return_values.rb");
    assert_eq!(output, expected);
}

// 9.3.5 — Extension auto-detection tests

#[test]
fn test_require_extension_auto_detect() {
    // require_relative "lib/helper" should find lib/helper.rb
    let expected = "from helper\nhelper method called\n";
    let output = run_example("require/extension/auto_detect.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_extension_explicit() {
    // require_relative "lib/helper.rb" should work with explicit extension
    let expected = "from helper\nhelper method called\n";
    let output = run_example("require/extension/explicit.rb");
    assert_eq!(output, expected);
}

// 9.3.6 — Scope/variable sharing tests

#[test]
fn test_require_scope_sharing() {
    // Constants, methods, and classes defined in a required file are reachable,
    // and its local variables are not.
    let expected = "shared value\nshared function result\nSharedClass instance\nundefined local variable or method 'shared_var' for main\n";
    let output = run_example("require/scope_sharing.rb");
    assert_eq!(output, expected);
}

// 9.3.8 — Circular requires handled gracefully

#[test]
fn test_require_circular() {
    // circular_a requires circular_b, circular_b requires circular_a
    // Should not infinite loop; the second require is a no-op
    let expected =
        "circular_a loading\ncircular_b loading\ncircular_b done\ncircular_a done\nmain done\n";
    let output = run_example("require/circular.rb");
    assert_eq!(output, expected);
}

// 9.3.9 — Diamond dependency (D loads only once)

#[test]
fn test_require_diamond_dependency() {
    // B and C both require D; D should only load once
    let expected = "diamond_d loaded\ndiamond_b loaded\ndiamond_c loaded\nmain done\n";
    let output = run_example("require/diamond.rb");
    assert_eq!(output, expected);
}

// 9.3.10 — Error messages use absolute paths

#[test]
fn test_require_error_shows_absolute_path() {
    let stderr = run_example_expect_error("require/bad_path.rb");
    // Error should contain an absolute path (starts with /)
    assert!(
        stderr.contains("/tests/_examples/require/lib/nonexistent_file_xyz"),
        "Error should contain absolute path, got: {}",
        stderr
    );
}

#[test]
fn test_require_error_names_the_missing_file_with_no_suggestion() {
    let stderr = run_example_expect_error("require/typo_path.rb");
    assert!(
        stderr.contains("cannot load such file -- ")
            && stderr.contains("/tests/_examples/require/lib/helpr (LoadError)"),
        "Error should name the missing file, got: {}",
        stderr
    );
    assert!(
        !stderr.contains("Did you mean"),
        "Error should suggest no other file, got: {}",
        stderr
    );
}

#[test]
fn test_require_error_no_suggestion_for_unrelated_name() {
    let stderr = run_example_expect_error("require/bad_path.rb");
    assert!(
        !stderr.contains("Did you mean"),
        "Error should NOT suggest for totally unrelated name, got: {}",
        stderr
    );
}

#[test]
fn test_require_runtime_error_in_required_file() {
    let stderr = run_example_expect_error("require/main_with_bad_require.rb");
    assert!(
        stderr.contains("intentional error"),
        "Error should mention the error from the required file, got: {}",
        stderr
    );
}

#[test]
fn test_require_autoload_reload_warning_execution() {
    let expected = "false\nfalse\n:loaded\ncopy raises NameError\n";
    let output = run_example("require/autoload_reload_warning.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_autoload_reload_warning_parens_execution() {
    let expected = "false\nfalse\n:loaded\ncopy raises NameError\n";
    let output = run_example("require/autoload_reload_warning_parens.rb");
    assert_eq!(output, expected);
}

/// The expected output of both `require/source_file` variants, which differ
/// only in whether the calls are written with parentheses.
const SOURCE_FILE_OUTPUT: &str = "reporter.rb\nreporter.rb\ncustom.rb\n7\n";

#[test]
fn test_require_source_file_execution() {
    let output = run_example("require/source_file.rb");
    assert_eq!(output, SOURCE_FILE_OUTPUT);
}

#[test]
fn test_require_source_file_no_parens_execution() {
    let output = run_example("require/source_file_no_parens.rb");
    assert_eq!(output, SOURCE_FILE_OUTPUT);
}

/// The expected output of `require/caller_in_required_file`, whose two
/// variants differ only in the file name the outermost frame reports.
fn caller_in_required_file_output(main: &str) -> String {
    format!(
        concat!(
            "[\"caller_sites.rb\", 3, \"Ledger#own_site\"]\n",
            "\"caller_sites.rb:7:in 'Ledger#own_entry'\"\n",
            "[\"caller_sites.rb\", 13, \"Kernel#kernel_site\"]\n",
            "[\"caller_sites.rb\", 13, \"Kernel#kernel_site\"]\n",
            "[\"{}\", 14, \"<main>\"]\n",
        ),
        main
    )
}

#[test]
fn test_require_caller_in_required_file_execution() {
    let output = run_example("require/caller_in_required_file.rb");
    assert_eq!(
        output,
        caller_in_required_file_output("caller_in_required_file.rb")
    );
}

#[test]
fn test_require_caller_in_required_file_no_parens_execution() {
    let output = run_example("require/caller_in_required_file_no_parens.rb");
    assert_eq!(
        output,
        caller_in_required_file_output("caller_in_required_file_no_parens.rb")
    );
}

#[test]
fn test_require_kernel_autoload_execution() {
    let expected = concat!(
        "true\n",
        "true\n",
        "nil\n",
        "true\n",
        "from_autoload\n",
        "nil\n",
        "true\n",
        "true\n",
    );
    let output = run_example("require/kernel_autoload.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_kernel_autoload_parens_execution() {
    let expected = concat!(
        "true\n",
        "true\n",
        "nil\n",
        "true\n",
        "from_autoload\n",
        "nil\n",
        "true\n",
        "true\n",
    );
    let output = run_example("require/kernel_autoload_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_load_top_level_def_execution() {
    let expected = "[]\ntop_level\n";
    let output = run_example("require/load_top_level_def.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_load_top_level_def_parens_execution() {
    let expected = "[]\ntop_level\n";
    let output = run_example("require/load_top_level_def_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_load_semantics_execution() {
    let expected = concat!(
        "2\n",
        "false\n",
        "3\n",
        "3\n",
        "4\n",
        "cannot load such file -- ./does_not_exist_here.rb\n",
        "no implicit conversion of Integer into String\n",
        "/\n",
        "true\n",
        "true\n",
        "false\n",
        "wrapped\n",
        "false\n",
        "true\n"
    );
    let output = run_example("require/load_semantics.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_load_semantics_parens_execution() {
    let expected = concat!(
        "2\n",
        "false\n",
        "3\n",
        "3\n",
        "4\n",
        "cannot load such file -- ./does_not_exist_here.rb\n",
        "no implicit conversion of Integer into String\n",
        "/\n",
        "true\n",
        "true\n",
        "false\n",
        "wrapped\n",
        "false\n",
        "true\n"
    );
    let output = run_example("require/load_semantics_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_relative_keeps_exception_class_execution() {
    let expected = "ArgumentError\nloaded file said no\n";
    let output = run_example("require/exception_class.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_require_relative_keeps_exception_class_parens_execution() {
    let expected = "ArgumentError\nloaded file said no\n";
    let output = run_example("require/exception_class_parens.rb");
    assert_eq!(output, expected);
}

/// The expected output of both `require/autoload_in_a_module` variants, which
/// differ only in whether the calls are written with parentheses.
const AUTOLOAD_IN_A_MODULE_OUTPUT: &str = "true\ntrue\nnil\ntrue\nnil\nfrom_a_module_method\n";

#[test]
fn test_require_autoload_in_a_module_execution() {
    let output = run_example("require/autoload_in_a_module.rb");
    assert_eq!(output, AUTOLOAD_IN_A_MODULE_OUTPUT);
}

#[test]
fn test_require_autoload_in_a_module_parens_execution() {
    let output = run_example("require/autoload_in_a_module_parens.rb");
    assert_eq!(output, AUTOLOAD_IN_A_MODULE_OUTPUT);
}

/// The expected output of both `file_loader/own_top_level_locals` variants, which differ only
/// in whether the calls are written with parentheses.
const OWN_TOP_LEVEL_LOCALS_OUTPUT: &str = "\"shared\"\n\"shared method\"\n\"undefined local variable or method 'loaded_local' for main\"\n[:refused]\n";

#[test]
fn test_file_loader_own_top_level_locals_execution() {
    let output = run_example("file_loader/own_top_level_locals.rb");
    assert_eq!(output, OWN_TOP_LEVEL_LOCALS_OUTPUT);
}

#[test]
fn test_file_loader_own_top_level_locals_no_parens_execution() {
    let output = run_example("file_loader/own_top_level_locals_no_parens.rb");
    assert_eq!(output, OWN_TOP_LEVEL_LOCALS_OUTPUT);
}

/// The expected output of both `file_loader/wrapped_load` variants, which differ only in
/// whether the calls are written with parentheses.
const WRAPPED_LOAD_OUTPUT: &str =
    "String\ntrue\n\"main\"\nfalse\ntrue\ntrue\ntrue\n:wrapped_top_method\n";

#[test]
fn test_file_loader_wrapped_load_execution() {
    let output = run_example("file_loader/wrapped_load.rb");
    assert_eq!(output, WRAPPED_LOAD_OUTPUT);
}

#[test]
fn test_file_loader_wrapped_load_no_parens_execution() {
    let output = run_example("file_loader/wrapped_load_no_parens.rb");
    assert_eq!(output, WRAPPED_LOAD_OUTPUT);
}

/// The expected output of both `file_loader/required_as_ruby` variants, which differ only in
/// whether the calls are written with parentheses.
const REQUIRED_AS_RUBY_OUTPUT: &str = concat!(
    "true\nfalse\ntrue\ntrue\n",
    "\"no implicit conversion of Integer into String\"\n",
    "true\nfalse\n"
);

#[test]
fn test_file_loader_required_as_ruby_execution() {
    let output = run_example("file_loader/required_as_ruby.rb");
    assert_eq!(output, REQUIRED_AS_RUBY_OUTPUT);
}

#[test]
fn test_file_loader_required_as_ruby_no_parens_execution() {
    let output = run_example("file_loader/required_as_ruby_no_parens.rb");
    assert_eq!(output, REQUIRED_AS_RUBY_OUTPUT);
}

/// The expected output of both `file_loader/required_by_name` variants, which differ only in
/// whether the calls are written with parentheses.
const REQUIRED_BY_NAME_OUTPUT: &str = concat!(
    "true\nfalse\n1\n",
    "\"./not_beside_the_working_directory\"\n",
    "false\nfalse\n"
);

#[test]
fn test_file_loader_required_by_name_execution() {
    let output = run_example("file_loader/required_by_name.rb");
    assert_eq!(output, REQUIRED_BY_NAME_OUTPUT);
}

#[test]
fn test_file_loader_required_by_name_no_parens_execution() {
    let output = run_example("file_loader/required_by_name_no_parens.rb");
    assert_eq!(output, REQUIRED_BY_NAME_OUTPUT);
}

/// Run an example with GEM_HOME and GEM_PATH naming the fixture gem tree
/// under `require/gem_home`.
fn copy_directory(source: &std::path::Path, destination: &std::path::Path) {
    std::fs::create_dir_all(destination).expect("the temporary directory is writable");
    for entry in std::fs::read_dir(source).expect("the directory is readable") {
        let entry = entry.expect("the directory entry is readable");
        let target = destination.join(entry.file_name());
        if entry.file_type().expect("the entry has a type").is_dir() {
            copy_directory(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("the file copies");
        }
    }
}

fn run_example_with_installed_gems(path: &str) -> String {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let installed = format!(
        "{manifest_dir}/{}/require/gem_home",
        crate::common::EXAMPLES_DIR
    );
    // A gem's C extension is built beside the installed gem, so each run
    // gets a fresh copy of the gem directory and a fresh home, and the build
    // is part of what the example does.
    let home = std::env::temp_dir().join(format!(
        "metorex_gem_home_{}_{}",
        std::process::id(),
        path.replace('/', "_")
    ));
    std::fs::create_dir_all(&home).expect("the temporary directory is writable");
    let home = std::fs::canonicalize(&home).expect("the temporary directory resolves");
    let gem_home = home.join("gem_home");
    copy_directory(std::path::Path::new(&installed), &gem_home);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_metorex"))
        .current_dir(manifest_dir)
        .arg(format!("{}/{}", crate::common::EXAMPLES_DIR, path))
        .env("GEM_HOME", &gem_home)
        .env("GEM_PATH", &gem_home)
        .env("HOME", &home)
        .output()
        .expect("failed to execute example");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("stdout was not utf8")
}

/// The expected output of both `require/installed_gems_newest` variants.
const INSTALLED_GEMS_NEWEST: &str = concat!(
    "true\n",
    "true\n",
    "[\"shipping_rates-1.2.0\", \"shipping_rates-1.0.0\"]\n",
    "\"1.2.0\"\n",
    "15\n",
    "[\"north\", \"south\"]\n",
    "[\"shipping_rates\", \"tariff_table\"]\n",
    "true\n",
    "false\n",
);

/// The expected output of both `require/bundler_setup` variants.
const BUNDLER_SETUP: &str = concat!(
    "\"1.0.0\"\n",
    "[\"bundler-4.0.20\", \"shipping_rates-1.0.0\"]\n",
    "[\"shipping_rates-1.0.0/lib\"]\n",
    "can't activate shipping_rates (= 1.2.0), already activated shipping_rates-1.0.0. \
Make sure all dependencies are added to Gemfile.\n",
);

#[test]
fn test_require_bundler_setup_execution() {
    let output = run_example_with_installed_gems("require/bundler_setup.rb");
    assert_eq!(output, BUNDLER_SETUP);
}

#[test]
fn test_require_bundler_setup_no_parens_execution() {
    let output = run_example_with_installed_gems("require/bundler_setup_no_parens.rb");
    assert_eq!(output, BUNDLER_SETUP);
}

#[test]
fn test_require_installed_gems_newest_execution() {
    let output = run_example_with_installed_gems("require/installed_gems_newest.rb");
    assert_eq!(output, INSTALLED_GEMS_NEWEST);
}

#[test]
fn test_require_installed_gems_newest_no_parens_execution() {
    let output = run_example_with_installed_gems("require/installed_gems_newest_no_parens.rb");
    assert_eq!(output, INSTALLED_GEMS_NEWEST);
}

/// The expected output of both `require/installed_gems_versions` variants.
const INSTALLED_GEMS_VERSIONS: &str = concat!(
    "true\n",
    "false\n",
    "\"1.0.0\"\n",
    "\"shipping_rates-1.0.0\"\n",
    "[Gem::LoadError, \"can't activate shipping_rates-1.2.0, already activated shipping_rates-1.0.0\"]\n",
    "[Gem::MissingSpecVersionError, \"Could not find 'tariff_table' (> 9) - did find: [tariff_table-2.0.0]\"]\n",
    "[Gem::MissingSpecError, \"Could not find 'parcel_labels' (>= 0) among N total gem(s)\"]\n",
    "false\n",
    "true\n",
);

#[test]
fn test_require_installed_gems_versions_execution() {
    let output = run_example_with_installed_gems("require/installed_gems_versions.rb");
    assert_eq!(output, INSTALLED_GEMS_VERSIONS);
}

#[test]
fn test_require_installed_gems_versions_no_parens_execution() {
    let output = run_example_with_installed_gems("require/installed_gems_versions_no_parens.rb");
    assert_eq!(output, INSTALLED_GEMS_VERSIONS);
}

/// The expected output of both `require/installed_gems_extensions` variants.
const INSTALLED_GEMS_EXTENSIONS: &str = concat!(
    "\"1.0.0\"\n",
    "[10, 15]\n",
    "true\n",
    "\"pallet\"\n",
    ":freight\n",
    "[\"freight_meter\", \"tariff_table\"]\n",
    "1\n",
);

#[test]
fn test_require_installed_gems_extensions_execution() {
    let output = run_example_with_installed_gems("require/installed_gems_extensions.rb");
    assert_eq!(output, INSTALLED_GEMS_EXTENSIONS);
}

#[test]
fn test_require_installed_gems_extensions_no_parens_execution() {
    let output = run_example_with_installed_gems("require/installed_gems_extensions_no_parens.rb");
    assert_eq!(output, INSTALLED_GEMS_EXTENSIONS);
}

#[test]
fn an_installed_json_of_another_version_than_the_carried_one_or_an_installed_fiddle_is_built_and_loaded()
 {
    let output = run_example_with_installed_gems("require/installed_json_versions.rb");
    assert_eq!(
        output,
        concat!(
            "[\"2.7.1\", false, true]\n",
            "[\"2.18.3\", true, false]\n",
            "[\"2.18.3\", true, false]\n",
            "[\"1.1.8\", true]\n",
        )
    );
}

/// The expected output of both `require/autoload_and_require` variants.
const AUTOLOAD_AND_REQUIRE_OUTPUT: &str = "nil\n:north\nnil\n12.35\nnil\nnil\n";

#[test]
fn test_require_autoload_and_require_execution() {
    let output = run_example("require/autoload_and_require.rb");
    assert_eq!(output, AUTOLOAD_AND_REQUIRE_OUTPUT);
}

#[test]
fn test_require_autoload_and_require_no_parens_execution() {
    let output = run_example("require/autoload_and_require_no_parens.rb");
    assert_eq!(output, AUTOLOAD_AND_REQUIRE_OUTPUT);
}

/// The expected output of both `require/kernel_autoload_receiver` variants.
const KERNEL_AUTOLOAD_RECEIVER_OUTPUT: &str = "true\ntrue\nfalse\n";

#[test]
fn test_require_kernel_autoload_receiver_execution() {
    let output = run_example("require/kernel_autoload_receiver.rb");
    assert_eq!(output, KERNEL_AUTOLOAD_RECEIVER_OUTPUT);
}

#[test]
fn test_require_kernel_autoload_receiver_no_parens_execution() {
    let output = run_example("require/kernel_autoload_receiver_no_parens.rb");
    assert_eq!(output, KERNEL_AUTOLOAD_RECEIVER_OUTPUT);
}

#[test]
fn test_a_carried_library_is_listed_in_loaded_features() {
    let output = run_example("loading/carried_library_features.rb");
    assert_eq!(output, "true\nfalse\n[\"nkf\", \"nkf\", \"json\"]\ntrue\n");
}

#[test]
fn extend_at_the_top_of_a_required_file_extends_main_wherever_the_require_was_written() {
    let output = run_example("require/extend_in_a_required_file.rb");
    assert_eq!(output, "hello from main\nfalse\nagain\n");
}

#[test]
fn a_top_level_autoload_in_a_library_required_from_a_method_lands_on_object() {
    let output = run_example("require/autoload_in_a_library_required_from_a_method.rb");
    assert_eq!(output, "\"socket\"\nnil\n");
}

#[test]
fn a_def_run_from_a_required_block_names_the_file_it_is_written_in() {
    let output = run_example("require/def_in_a_required_block.rb");
    assert_eq!(output, "builder.rb\n4\nbuilder.rb:4:in 'record'\n");
}

#[test]
fn a_class_body_extend_loads_the_module_an_enclosing_module_autoloads() {
    let output = run_example("require/autoload_reached_from_a_file_a_method_requires.rb");
    assert_eq!(output, "terminal\n");
}

#[test]
fn a_carried_library_that_raised_while_loading_runs_again_when_required_again() {
    let output = run_example("loading/carried_library_raising_on_load.rb");
    assert_eq!(output, "TypeError\ntrue\n3\n");
}

#[test]
fn a_carried_library_is_not_loaded_again_from_the_load_path() {
    let output = run_example("require/carried_library_loaded_once.rb");
    assert_eq!(output, "false\n1\n");
}

#[test]
fn a_disk_file_a_carried_library_requires_names_itself() {
    let output = run_example("require/disk_file_required_by_carried_library.rb");
    assert_eq!(output, "\"power_assert.rb\"\n2\n");
}

#[test]
fn test_require_autoload_included_from_a_block_execution() {
    let output = run_example("require/autoload_included_from_a_block/main.rb");
    assert_eq!(
        output,
        "Ledger::Scoping::Default included in Account\ntrue\ntrue\n"
    );
}

#[test]
fn test_require_autoloaded_superclass_named_like_a_core_class_execution() {
    let output = run_example("require/autoloaded_superclass_named_like_a_core_class/main.rb");
    assert_eq!(output, "Generators::Array\n:generator_array\n");
}

#[test]
fn test_loading_autoload_registered_on_a_superclass_execution() {
    let output = run_example("loading/autoload_registered_on_a_superclass.rb");
    assert_eq!(output, "Source::Gemspec\nSource::Path\n[]\n");
}

#[test]
fn test_loading_autoload_waits_for_another_thread_loading_execution() {
    let output = run_example("loading/autoload_waits_for_another_thread_loading.rb");
    assert_eq!(output, "[:framed, :framed, :framed]\nnil\n");
}

#[test]
fn test_loading_late_frozen_string_literal_comment_execution() {
    let output = run_example("loading/late_frozen_string_literal_comment.rb");
    assert_eq!(
        output,
        concat!(
            "after_code.rb:2: warning: 'frozen_string_literal' is ignored after any tokens\n",
            "emacs_style.rb:2: warning: 'frozen_string_literal' is ignored after any tokens\n",
            "evaluated.rb:11: warning: 'frozen_string_literal' is ignored after any tokens\n",
        )
    );
}

#[test]
fn test_bare_autoload_registers_on_the_module_running_the_method() {
    let output = run_example("loading/autoload_from_extended_method/main.rb");
    assert_eq!(output, "true\nnil\nnil\n");
}

#[test]
fn test_undef_in_a_file_required_from_a_module_body_names_object() {
    let output = run_example("loading/undef_in_required_file/main.rb");
    assert_eq!(output, "main\n[]\n\"root/x\"\nfalse\n");
}

#[test]
fn test_bundled_gem_left_out_of_the_bundle_cannot_be_required() {
    let output = run_example("loading/bundled_gem_outside_the_bundle.rb");
    assert_eq!(output, "cannot load such file -- rake\n[1]\n");
}

#[test]
fn test_a_required_file_is_listed_after_the_files_it_required() {
    let output = run_example("loading/loaded_features_after_nested_require/main.rb");
    assert_eq!(
        output,
        concat!("[\"inner.rb\", \"outer.rb\"]\n", "false\n",)
    );
}

#[test]
fn test_an_autoload_whose_file_defines_another_constant() {
    let output = run_example("loading/autoload_of_a_file_that_defines_another_constant/main.rb");
    assert_eq!(
        output,
        concat!(
            "[true, true, true]\n",
            "[NameError, :Missing]\n",
            "[false, false, nil]\n",
            "true\n",
            "nil\n",
            "nil\n",
            "[NameError, :Missing]\n",
            "1\n",
            "nil\n",
            "[:const_get, :Missing]\n",
            "[:remove_const, \"constant Object::Missing not defined\"]\n",
            "1\n",
            "[true, true, true]\n",
            "[NameError, :Checked]\n",
            "[true, true, true]\n",
            "true\n",
            "2\n",
        )
    );
}

#[test]
fn test_an_autoload_by_feature_name_ends_when_the_feature_is_required() {
    let output = run_example("loading/autoload_by_feature_name_then_required/main.rb");
    assert_eq!(
        output,
        concat!(
            "\"feature_template\"\n",
            "true\n",
            "[nil, nil, true]\n",
            "\"FeatureTemplate\"\n",
            "\"feature_template\"\n",
            "true\n",
            "[nil, nil, true]\n",
            "\"FeatureTemplate\"\n",
        )
    );
}

#[test]
fn test_an_autoload_satisfied_by_a_require_stays_satisfied_after_its_directory_leaves_the_load_path()
 {
    let output =
        run_example("loading/autoload_satisfied_by_a_require_from_a_removed_directory/main.rb");
    assert_eq!(
        output,
        "true\nnil\nnil\n[RemovedDirectoryTemplate, RemovedDirectoryHelpers]\n"
    );
}

#[test]
fn a_gem_with_extensions_and_no_compiled_library_in_lib_lists_lib_first() {
    let output = run_example("require/gem_with_extensions_lists_lib_first.rb");
    assert_eq!(output, "2\ntrue\ntrue\n");
}

#[test]
fn a_gem_whose_rakefile_extension_leaves_its_library_in_place_loads_it() {
    let output = run_example("require/gem_with_rakefile_extension.rb");
    assert_eq!(output, "true\n:c\n5\n");
}

#[test]
fn a_file_run_by_load_runs_again_when_it_requires_itself() {
    let output = run_example("loading/load_of_a_file_that_requires_itself/main.rb");
    assert_eq!(output, "false\ntrue\ntrue\n[:ran, :ran]\n1\n");
}

#[test]
fn a_load_path_symlink_is_read_where_it_pointed_until_the_load_path_changes() {
    let output = run_example("require/load_path_symlink_pointed_elsewhere.rb");
    assert_eq!(
        output,
        concat!(
            "loaded from first\n",
            "cannot load such file -- lib_in_second\n",
            "loaded from second\n",
            "[\"first\", \"second\"]\n",
        )
    );
}

#[test]
fn a_missing_require_relative_file_is_named_with_no_other_suggested() {
    let output = run_example("require/require_relative_missing_file_message.rb");
    assert_eq!(
        output,
        "cannot load such file -- DIR/require_relative_missing_file_messag\ntrue\n"
    );
}

#[test]
fn test_require_dotted_feature_names_execution() {
    let output = run_example("require/dotted_feature_names.rb");
    assert_eq!(
        output,
        "[:rb, \"cool.io_ext.rb\"]\nloaded cool.io_ext.rb\nloaded settings.v2.rb\nfalse\n[:rb, \"cool.io_ext.rb\"]\n"
    );
}

#[test]
fn a_gem_library_found_ahead_of_its_metorex_build_loads_the_metorex_build() {
    let output = run_example("require/gem_library_found_ahead_of_its_metorex_build.rb");
    assert_eq!(output, "the build for metorex\n");
}

#[test]
fn bundled_gems_warns_once_of_a_library_leaving_the_default_gems() {
    let output = run_example("loading/bundled_gems_warns_of_a_library_leaving_the_default_gems.rb");
    assert_eq!(
        output,
        "bundled_gems_warns_of_a_library_leaving_the_default_gems.rb:7: warning: tsort was loaded from the standard library, but will no longer be part of the default gems starting from Ruby 4.1.0 Install tsort from RubyGems.\n"
    );
}
