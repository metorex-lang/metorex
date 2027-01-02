# Roadmap

Metorex runs every program by walking its syntax tree (`src/vm/statement`, `src/vm/eval`, and the modules they call). A compiler (`src/compiler`) and a stack machine (`src/bytecode/vm`, the `BytecodeVm` struct) exist, but nothing runs on them: `BytecodeVm` keeps its own globals and frames and has none of `VirtualMachine`'s method tables, native methods, exceptions, threads, fibers, `eval`, bindings, TracePoint, or coverage, and the compiler covers part of the syntax tree.

This roadmap moves execution onto bytecode that `VirtualMachine` itself runs, so the core methods, the C API, Rex, and the libraries keep working as they are. The syntax tree stays: it is what `parse`, `Method#body`, and the parser produce, and it is what gets compiled.

After that, it moves Metorex to Ruby 4.0.10, matches RSpec's own specs, carries the bundled gems, runs the suites of the most downloaded gems, makes Metorex faster than MRI and smaller in memory, builds the features beyond Ruby, and lets programs read and write their syntax tree, with JIT speed last.

Every item keeps `cargo test` and `scripts/run_ruby_spec.sh` passing, on both engines until the tree walker was removed.

## Design decisions

These come first because every instruction, frame, and native method is written against them, and changing one after the compiler is built means rewriting what was built on it. Each decision is made with a prototype measured on the benchmarks below, and the decision, the alternatives, and the numbers are written in `docs/engine/<topic>.md`.

- [x] Benchmarks that decide: the ruby-bench suite's (formerly yjit-bench) benchmarks that run under Metorex today, beside the scripts in `benchmarks/workloads` and the Rex suite, compared against CRuby 4.0.6 with and without `--yjit`. `benchmarks/compare.rb` reports each with startup time and peak memory
  - Acceptance: one command prints the table for all three engines, and the README's speed section shows it
- [x] Profiling: a documented way to profile a run with a sampling profiler on macOS and Linux, and `METOREX_COUNTERS=1` printing per-instruction and per-call-path counts and allocations at exit
  - Acceptance: a profile of one benchmark is recorded in `docs/engine/profiling.md` with the commands that produced it
- [x] Value representation: an 8-byte value with Integers that fit, Floats, Symbols, nil, true, and false held inline and everything else a pointer, against the current `Object` enum. Strings are part of it: a String held as bytes with an encoding, against the current Rust `String` that holds a binary string's bytes 0x80 to 0xFF as two-byte characters, where `setbyte`, `bytesize`, `bytesplice`, and `pack(buffer:)` take time in proportion to the string's length
  - Acceptance: the prototype's numbers on the benchmarks, protoboeuf-encode's under each String layout, and the C API's `VALUE` conversion cost are recorded, and the chosen representation is the one the instruction set uses
- [x] Memory management: reference counting as now, or a tracing collector, chosen with the C API's raw pointers, `ObjectSpace`, `WeakMap`, finalizers, and `GC` behavior in ruby/spec weighed in
  - Acceptance: the decision records how each of those keeps passing ruby/spec under it
- [x] Frames and calls: frames in one contiguous value stack, arguments passed in place with no allocation per call, and fibers holding their own segment of frames, with a native stack only for the native methods running in them
  - Acceptance: a prototype call path measured on `method_calls` and `block_calls`
- [x] Instruction format and dispatch: stack or register machine, operand encoding, and how dispatch is written in Rust, measured on a prototype loop
  - Acceptance: the chosen format is the one the Groundwork instruction set item builds

## Groundwork

- [x] Values in 8 bytes: `Object` becomes the 8-byte value `docs/engine/value-representation.md` describes. Code that matches on a value matches on `view()`, an enum of its parts borrowed from it, and the variants' constructors become functions
  - Acceptance: a test checks `std::mem::size_of::<Object>()` is 8, and `cargo test` and ruby/spec pass
- [x] Strings as bytes: a String holds its bytes and an encoding tag, and every String method reads the bytes through the encoding
  - Acceptance: `cargo test` and ruby/spec pass, a test counts the bytes `getbyte`, `setbyte`, `bytesize`, and `byteslice` read and finds the same count on a 1 KB and a 1 MB binary string
- [x] Cycle collection, as `docs/engine/memory-management.md` describes: every heap object listed, with its counts in its header, and trial deletion run when the list has doubled and on `GC.start`. `ObjectSpace.each_object` and `count_objects` read the list, `WeakMap` and `WeakKeyMap` hold weak references, a finalizer runs after its object is freed, and `GC.count` and `GC.stat` report the collector's numbers
  - Acceptance: `cargo test` and ruby/spec pass, and tests show an object in a cycle freed by `GC.start` with its finalizer run, a `WeakMap` entry gone once its key is freed, and `each_object(String)` finding a String
- [x] C extensions are handed values: a `VALUE` is the value's bits, the handle table in `src/vm/capi/handles.rs` is removed, and an object handed to C is pinned until a collection cannot reach it from the native stack, a `dmark` function, or a registered address
  - Acceptance: every C extension example and ruby/spec's C API specs pass, no file under `src/` names the handle table, and a test shows an object only a C extension's struct holds surviving a `GC.start` and freed by one after the struct lets it go
- [x] Engine switch: `METOREX_ENGINE=tree|bytecode`, read once at startup, with `tree` the default
  - Acceptance: a test runs one example under each value and both print its output, and an unknown value ends the run with a message naming the two allowed
- [x] Compilation unit and fallback: a method body, block body, class or module body, or file top level compiles on its first run and the result is kept on the `Method`, `BlockStatement`, or loaded file. A unit holding a node the compiler does not handle yet records that node type and runs on the tree walker
  - Acceptance: under `METOREX_ENGINE=bytecode` with an empty compiler, `cargo test` and ruby/spec pass, every unit falls back, and the fallback is visible in the report below
- [x] Engine report: `METOREX_ENGINE_REPORT=path` writes, at exit, the count of units run on bytecode and on the tree walker, and the node types that caused each fallback with their counts
  - Acceptance: a test runs a file with one compiled method and one that falls back and checks both counts and the named node type
- [x] Test harness on both engines: `scripts/run_ruby_spec.sh` and the example runners take the engine from the environment, and `test.sh` and the Jenkinsfile run `cargo test` and ruby/spec under `METOREX_ENGINE=bytecode` as a step of their own, with the engine report kept as a build artifact
  - Acceptance: the bytecode step runs in CI and fails the build when a test fails
- [x] Instruction set for `VirtualMachine`: 4-byte register instructions with constant operands, dispatched by `match` in one loop, as `docs/engine/instruction-format.md` describes, over the value representation the design decisions chose. Replace `BytecodeVm`'s opcodes with instructions that call into `VirtualMachine` for method lookup, invocation, constants, instance variables, and exceptions. Each instruction carries a source position in a side table for backtraces, `error_highlight`, and line events. `src/bytecode/vm` and the `BytecodeVm` struct are removed once nothing uses them, and the parts of `src/compiler` and `src/bytecode/disassembler.rs` that fit are kept
  - Acceptance: `tests/bytecode` covers each instruction through `VirtualMachine`, no file under `src/` names `BytecodeVm`, and `METOREX_COUNTERS=1` counts each instruction executed beside the node kinds the tree walker evaluates
- [x] Locals in slots: each unit numbers its locals and keeps their names, so `binding`, `local_variables`, `eval` with a binding, and `Binding#local_variable_get` and `set` read and write the same slots. A block reaches its outer locals through shared cells, as `captured_vars` does now
  - Acceptance: the binding, eval, and closure examples pass with their units compiled, shown by the engine report naming no fallback for them
- [x] Disassembly: `METOREX_DISASM=1` prints each unit's instructions with their source lines as it compiles them, to standard error
  - Acceptance: a test compiles a three-line method and checks the listing

## The language on bytecode

Each item compiles a group of node types. Its acceptance is the same in every case: the node types it names no longer appear in the engine report's fallback list for a full `cargo test` and ruby/spec run under `METOREX_ENGINE=bytecode`, and both pass.

- [x] Literals and names: `IntLiteral`, `BigIntLiteral`, `FloatLiteral`, `StringLiteral`, `Symbol`, `BoolLiteral`, `NilLiteral`, `Array`, `Dictionary`, `Range`, `RegexLiteral`, `InterpolatedString`, `Text`, `SelfExpr`, `MagicFile`, `MagicLine`, `MagicDir`, `Identifier`, `InstanceVariable`, `ClassVariable`, `GlobalVariable`, `ScopeResolution`, `TopLevelConstant`, `Grouped`
- [x] Assignment: `Assignment` for each target kind, the operator assignments, `MultipleAssignment` with splats and nesting, `DeclareLocals`, and `Index` reads and writes
- [x] Operators and calls: `BinaryOp`, `UnaryOp`, `Call`, `MethodCall` with positional, splat, keyword, keyword splat, and block arguments (`Splat`, `KeywordSplat`, `BlockArg`), safe navigation, `PatternTest`, and `Defined`
- [x] Branches and loops: `If`, `Unless` as statements and expressions, `Case`, `While`, `DoWhile`, `For`, `Break`, `Continue`, `Redo`, and `&&`, `||`, and `!` short-circuiting
- [x] Blocks and procs: `Lambda`, blocks passed to calls, `Yield`, `Block`, numbered parameters and `it`, and `break`, `next`, and `return` from a block, including a `return` that leaves the method that wrote the block through several yielding methods
- [x] Methods, classes, and modules: `FunctionDef`, `MethodDef` with every parameter kind, `ClassDef`, `ModuleDef`, `SingletonClass`, `Include`, `Extend`, `Alias`, `AttrReader`, `AttrWriter`, `AttrAccessor`, `Super` with and without arguments, and `Return`
- [x] Exceptions: `Begin`, `BeginRescue`, `Raise`, `Retry`, `ensure`, method-level `rescue`, `throw` and `catch`, and the `ControlFlow` exits that pass through an `ensure`
- [x] Pattern matching: `CaseIn` and `Match`, with array, find, hash, alternative, pin, and guard patterns, and `deconstruct` and `deconstruct_keys` caching as MRI does
- [x] `BeginBlock` and `END`, `__END__` and `DATA`, and `-n` and `-p` loops around the main program
- [x] Code compiled at runtime: `eval`, `instance_eval`, `class_eval`, `module_eval` with strings, `define_method` with a block, `Binding#eval`, and `RubyVM::InstructionSequence.compile` and `#eval`
- [x] Fibers and threads: a fiber or thread runs its block's bytecode, and suspending saves the instruction position and value stack so the block resumes where it stopped
- [x] Tracing and coverage from instructions: TracePoint `:line`, `:call`, `:return`, `:b_call`, `:b_return`, `:class`, `:end`, `:raise`, `:c_call`, and `:c_return` events, `set_trace_func`, line and branch coverage for Rex's `--coverage` and the `Coverage` module, and `caller`, `caller_locations`, and backtraces naming the same lines as the tree walker did
  - Acceptance also: Rex's coverage report for `tests/_examples/rex/site/ledger` is unchanged

## Removing the tree walker

- [x] No fallback: the engine report for a full `cargo test` and ruby/spec run under `METOREX_ENGINE=bytecode` lists no tree walker units
- [x] Bytecode is the default engine
  - Acceptance: `cargo test` and ruby/spec pass with `METOREX_ENGINE` unset, and CI runs the tree walker step only as the second engine
- [x] Remove the tree walker: the statement and expression evaluation in `src/vm/statement`, `src/vm/eval`, and the modules only they call, the engine switch, and its CI step. `parse`, `Method#body`, and the other syntax tree readers stay
  - Acceptance: `cargo test`, ruby/spec, clippy, and coverage at its current floor pass, and no code path evaluates a `Statement` or `Expression` directly
- [x] `RubyVM::InstructionSequence#disasm` and `#to_a` list the bytecode instructions, and `RubyVM.stat` counts what the machine keeps
  - Acceptance: the instruction sequence examples show instructions, and the README and metorex.org's architecture and differences pages say Metorex compiles to bytecode

## Speed in the interpreter

These start once the tree walker is removed.

- [x] Inline caches for method lookup at each call site, monomorphic and then polymorphic, invalidated when a method is defined or removed, a module is included or prepended, or a refinement is activated
- [x] Constant caches at each constant reference, invalidated when a constant is set or autoloaded
- [x] Instance variable shapes, so an instance variable read or write is an index into the object's slots
- [x] Specialized instructions for Integer and Float arithmetic and comparison, Array and Hash indexing, and `send` of a literal name, each falling back to a method call when the method is redefined
- [x] Block calls: `yield` and the common Enumerable and Integer iterators run a block without building a Proc
- [x] Allocation: removing the allocations the profiler shows on hot paths
- [x] Startup: the prelude and the libraries loaded at startup are compiled once at build time and loaded from the binary rather than parsed on each start

## Speed with a JIT

- [x] Baseline JIT: hot methods and blocks compiled to machine code for x86-64 and arm64, with the choice between a code generator library and hand-written emitters recorded in `docs/engine/jit.md`
  - Acceptance: `cargo test` and ruby/spec pass with the JIT compiling every unit on its first call
- [x] Deoptimization: JIT code returns to the interpreter at the current instruction when an assumption breaks: a method redefined, a constant set, a shape changed, TracePoint or `set_trace_func` enabled, or `binding` taken
  - Acceptance: a test for each of those causes runs the same output under the interpreter and with the JIT forced on
- [x] Type specialization in JIT code from the types the inline caches observed, with guards that deoptimize
- [x] JIT on by default once it passes ruby/spec

## Benchmarks

Each is run with `ruby benchmarks/compare.rb` on one machine, and the README's speed section records the table.

- [x] Cycle collection: `cycles` with a peak memory within 10% of `no_cycles`
- [x] Bytecode baseline: the table on bytecode beside CRuby 4.0.6 with and without `--yjit`
- [x] Speed in the interpreter: the table after each of its items, against the bytecode baseline, by time and peak memory
- [x] Startup: `empty` starts no slower than CRuby's

## Memory

Metorex's peak memory is above 1.5× CRuby's on 46 of the 50 rows of the README's table: 33 MB against 19 MB for `empty`, 304 MB against 55 MB for `rex_suite`, 604 MB against 117 MB for `30k_ifelse`, and 335 MB against 21 MB for `ruby-json`.

- [x] Where the memory goes: `METOREX_MEMORY_REPORT=1` writes, at exit, the peak bytes held by objects by class, by compiled units and their tables, by the syntax tree, by the JIT's code, and by the libraries loaded at startup, and `docs/engine/memory-management.md` records the report for `empty`, `rex_suite`, `30k_ifelse`, and `ruby-json`
  - Acceptance: the four reports' categories add up to within 10% of each run's peak resident set size
- [x] Startup: `empty` peaks at no more than CRuby's
- [x] Every row of the table peaks at no more than 1.5× CRuby's, with no row's time made more than 5% slower
  - Acceptance: `ruby benchmarks/compare.rb` prints the table, and the README records it

## Ruby 4.0.7

- [x] Vendored libraries come from the release itself: the vendor scripts read the source tree a Ruby release's tarball unpacks to and take each gem at the version that release ships, where they took the newest one installed (prism 1.9.0, pp 0.6.4, irb 1.18.0, and reline 0.7.0, where 4.0.6 ships prism 1.8.1, pp 0.6.3, irb 1.16.0, and reline 0.6.3)
  - Acceptance: running the vendor scripts on the 4.0.6 tree writes the versions 4.0.6 ships, and each header names them
- [x] `scripts/vendor_libraries.rb` copies erb, net-http, net-protocol, optparse, and uri from the release, which were copied by hand. fileutils is metorex's own
  - Acceptance: running it on the 4.0.6 tree a second time leaves those files unchanged
- [x] Metorex is Ruby 4.0.7: the version constants in `src/lib.rs`, the encoding, core method name, native arity, and parser tables, RubyGems, the vendored gems and prism, with the tests and docs that name 4.0.6 updated. The `ruby/spec` submodule already carries the spec 4.0.7 added, the EncodingError for an interpolated Symbol with invalid bytes
  - Acceptance: `metorex -v` reports 4.0.7, every generated file names 4.0.7 in its header, and `cargo test` and `scripts/run_ruby_spec.sh` pass

## Ruby 4.0.10

- [x] Metorex is Ruby 4.0.10: the version constants, prism 1.8.2, json 2.18.3, and the generated tables, with `Enumerator::Lazy#each_with_index` defined on Lazy, and the Sets that `classify`, `divide`, `flatten`, `&`, `^`, and `map!` build from a Set that compares by identity also comparing by identity
  - Acceptance: `metorex -v` reports 4.0.10, every generated file names 4.0.10 in its header, the changed spec files of the 4.0.10 tarball pass, and `cargo test` passes
- [x] The `ruby/spec` submodule carries the specs 4.0.10 added, and the `json` gem suite runs at v2.18.3
  - Acceptance: `scripts/run_ruby_spec.sh` passes and `scripts/run_gem_suites.sh json` matches MRI 4.0.10's counts
- [x] The gem suite lockfiles lock json 2.18.3 and prism 1.8.2, and `scripts/gem_suite_results.tsv` holds MRI 4.0.10's counts
  - Acceptance: `CHECK=1 scripts/run_gem_suites.sh` passes
- [ ] CI and the container run MRI 4.0.10, where `.github/workflows/ci.yml` and `docker/Dockerfile` pinned 4.0.1
  - Acceptance: both name 4.0.10 and the CI run that installs it passes

## Staying current

Metorex carries pinned versions of Ruby, ruby/spec, mspec, and every gem it carries or runs the suite of, and moves them all at once from time to time with `scripts/update_submodules.rb`, staying on them in between. On 2026-11-29, Ruby 4.0.10 was the newest release and Metorex carried it, as it carried the bundled and default gems 4.0.10 ships, and ruby/spec and mspec were at upstream's newest commits. `scripts/check_versions.rb` listed 30 things behind: ruby-bench, RSpec's four parts, diff-lcs 1.6.2 against 2.0.0, and 24 of the gems under `gems/`.

- [x] `scripts/check_versions.rb` prints what is behind: the newest Ruby release from `cache.ruby-lang.org` against the version `metorex -v` reports, the newest commit of ruby/spec, ruby/mspec, and ruby-bench against the submodules' commits, and for each submodule under `gems/` and diff-lcs, which `scripts/rspec_suite/Gemfile.lock` pins, the newest release on rubygems.org against the version carried. The bundled and default gems are compared with the version the newest Ruby release ships, as the vendor scripts take them. It exits 0 whatever it lists
  - Acceptance: run today, it lists the five RSpec and diff-lcs versions above, and a `tests/_examples` file runs it against a recorded rubygems.org answer
- [x] RSpec's parts and diff-lcs at their newest releases: the `gems/rspec` submodule at the newest tags, `scripts/vendor_rspec.rb` rerun, and `scripts/rspec_suite_results.tsv` rerecorded under MRI 4.0.10
  - Acceptance: `scripts/run_rspec_suite.sh` shows every file's counts matching MRI's
- [x] ruby-bench at upstream's newest commit, with the benchmarks that changed rerun in the README's table
  - Acceptance: `scripts/check_versions.rb` lists no ruby-bench line
- [x] Every submodule under `gems/` at its newest release tag, with `scripts/gem_suite_results.tsv` rerecorded under MRI for each gem that moved
  - Acceptance: `scripts/check_versions.rb` lists no gem under `gems/`
- [x] ruby/spec and ruby/mspec at upstream's newest commits
  - Acceptance: `scripts/check_versions.rb` lists neither, and `scripts/run_ruby_spec.sh` passes
- [ ] Each later Ruby release is taken as 4.0.10 was: the vendor scripts rerun on its source tree, the version constants and generated tables updated, its changed spec files passing, and CI, the container, `.ruby-version`, and the results files moved to it
  - Acceptance: `scripts/check_versions.rb` lists no Ruby line

## RSpec parity

Rex runs RSpec's own specs, at the rspec-core 3.13.7 release, with `scripts/run_rspec_suite.sh`. Parity is the same examples passing and pending under Metorex as under MRI 4.0.10, the version `.ruby-version` names, file by file.

- [x] RSpec vendored: the rspec repository at `rspec-core-v3.13.6` is the `gems/rspec` submodule, as `ruby/spec` is, and `scripts/run_rspec_suite.sh` reads it instead of downloading a tarball
  - Acceptance: the script runs with no network access
- [x] Results by file: the script writes each file's example, failure, and pending counts under Metorex and under MRI to a checked-in file, and prints the files whose counts differ
  - Acceptance: the file lists every spec file the script runs, and the README's table is built from it
- [x] rspec-expectations: every file's counts match MRI's (2438 pass under Metorex and under MRI, of 2455)
- [x] rspec-mocks: every file's counts match MRI's (1794 pass under Metorex and under MRI, of 1806)
- [x] rspec-core: every file's counts match MRI's (2239 pass under Metorex and under MRI, of 2258)
- [x] CI fails when any file's counts differ from MRI's
- [x] shoulda-matchers carried in the binary, as RSpec's libraries are: `require "shoulda-matchers"` loads it with no gems installed, and `Shoulda::Matchers.configure` wires it into Rex. It comes from the `gems/shoulda-matchers` submodule at v8.0.1, with the files of ActiveSupport it loads from the `gems/rails` submodule at v8.1.4.1
  - Acceptance: a fixture under `tests/_examples/rex` that uses its independent matchers (`delegate_method`) prints what RSpec with shoulda-matchers prints under MRI 4.0.10
- [x] shoulda-matchers' own suite: every file's counts match MRI's. Its spec helpers build a Rails application and load rspec-rails and pry, even for the independent matchers' specs, so this follows the Rails item under Popular gems, and its ActiveModel, ActiveRecord, and ActionController matchers with it
  - Acceptance: a script like `scripts/run_rspec_suite.sh` runs the suite under Metorex and MRI 4.0.10 and the counts match file by file

## Standard library

Ruby 4.0.10's bundled gems that do not load under Metorex today without MRI's gem directory: minitest, test-unit, power_assert, rake, rexml, rss, net-imap, net-pop, net-smtp, rdoc, rbs, typeprof, repl_type_completor, and debug. Bundler and readline do not load at all.

- [x] Each of those bundled gems is carried in the binary, as csv and logger are, and loads with no gem directory set
  - Acceptance: a `tests/_examples/stdlib` file requires each and uses one of its methods
- [x] The bundled gems' own test suites pass under Metorex: minitest, test-unit, power_assert, rake, rexml, rss, and the net-imap, net-pop, and net-smtp suites that need no network
  - Acceptance: a script like `scripts/run_rspec_suite.sh` runs each suite under Metorex and MRI and the counts match
- [x] readline loads and answers as reline, as it does in MRI 4.0.10
- [x] Bundler: `bundle install` and `bundle exec` run under Metorex and install and run a Gemfile's gems
  - Acceptance: a fixture Gemfile with a pure Ruby gem installs from a local gem server and `bundle exec` runs a script that requires it

## Popular gems

The 100 most downloaded gems on rubygems.org (`rubygems.org/stats`, read on 2026-10-20). Each gem's source repository is a submodule under `gems/`, pinned to its latest release tag, since a packaged `.gem` usually leaves its specs out. A gem's suite passes when every file's example, failure, and pending counts match MRI 4.0.10's, as RSpec's do. Bundler, rake, minitest, rexml, rspec and its four parts, and diff-lcs are covered above. `rubygems-update` is RubyGems itself, which Metorex carries.

- [x] Gem suite runner: `scripts/run_gem_suites.sh` runs each submodule's suite with the command a table in the script names for it (`rspec`, `rake test`, or a test file list), under Metorex and MRI, and writes each file's counts to a checked-in results file. Each gem's test dependencies come from a lockfile checked in beside the table, installed by Bundler into a directory under `target/`
  - Acceptance: the script runs one gem's suite under both and the results file lists its files
- [ ] A `gems` stage in the Jenkinsfile, after `rspec-suites`, on a release build in a pod of its own, with one parallel branch per group below so a failing group shows by name. Each branch runs `scripts/run_gem_suites.sh` for its group under Metorex and compares the counts with the results file, whose MRI counts are recorded once per gem version rather than run on each build. A file whose Metorex counts fall below the recorded ones fails the branch, and one that rises prints the line to update. GitHub CI does not run the gem suites
  - Acceptance: a Jenkins run shows the `gems` stage with a branch per group, and a branch fails when a recorded count is raised by hand above what the run produces
- [x] The gems in the list that ship with Ruby and that Metorex carries: json, racc, base64, and bigdecimal
- [x] Rack and HTTP: rack, rack-test, rack-protection, faraday, faraday-net_http, multipart-post, excon, httpclient, http-cookie, domain_name, connection_pool, and websocket-extensions
- [x] Text, data, and time: i18n, tzinfo, multi_json, multi_xml, builder, mime-types, mime-types-data, mini_mime, mail, addressable, public_suffix, jwt, dotenv, netrc, and rubyzip
- [x] Command line and developer tools: thor, rainbow, ruby-progressbar, unicode-display_width, parallel, method_source, coderay, pry, simplecov, docile, and mini_portile2
- [x] Ruby parsing and linting: ast, parser, regexp_parser, rubocop-ast, and rubocop
- [x] Templates, loading, and concurrency: tilt, erubi, zeitwerk, sprockets, concurrent-ruby, and thread_safe
- [x] Cloud clients: the aws-sdk-ruby repository's aws-sdk-core, aws-sigv4, aws-partitions, aws-eventstream, aws-sdk-s3, and aws-sdk-kms, with jmespath, googleauth, and signet
- [ ] redis, against a `redis-server` the suite starts on a port of its own, run in the Jenkins branch's pod as a second container beside the build
- [x] Native extensions: nokogiri, ffi, nio4r, puma, websocket-driver, msgpack, unf_ext, and rb-fsevent build against Metorex's C API, and their suites and those of the pure Ruby gems that need them (loofah, crass, unf) pass
  - [x] websocket-driver
  - [x] msgpack
  - [x] unf_ext and unf
  - [x] rb-fsevent
  - [x] nio4r
  - [x] puma
  - [x] ffi
  - [x] nokogiri, with crass and loofah
- [x] Rails: the rails repository's activesupport, activemodel, activerecord on SQLite, actionpack, actionview, actionmailer, activejob, actioncable, activestorage, railties, and rails, with globalid, rails-dom-testing, rails-html-sanitizer, and sprockets-rails
  - [x] activesupport
  - [x] activemodel: `scripts/gem_suite_results.tsv` holds MRI's counts for its 58 files and no Metorex counts
    - Acceptance: `scripts/run_gem_suites.sh rails/activemodel` records Metorex counts for every file, and each matches MRI's
  - [x] activerecord on SQLite: `scripts/gem_suite_results.tsv` holds MRI's counts for its 339 files and no Metorex counts
    - Acceptance: `scripts/run_gem_suites.sh rails/activerecord` records Metorex counts for every file, and each matches MRI's
  - [x] actionpack, with rails-dom-testing and rails-html-sanitizer
  - [x] actionview
  - [x] actionmailer
  - [x] activejob, with globalid
  - [x] actioncable
  - [x] activestorage
  - [x] railties and rails, with sprockets-rails
- [x] The files whose Metorex counts pass more than MRI's: `mail/spec/mail/fields/content_type_field_spec.rb` (2 failures under MRI, none under Metorex), `nio4r/spec/nio/selectables/ssl_socket_spec.rb` (1 pending under MRI, none under Metorex), and `pry/spec/syntax_checking_spec.rb` (1 failure under MRI, none under Metorex). Each is traced to what MRI does there, and Metorex is changed to do the same
  - Acceptance: the three rows match MRI's counts
- [x] Every gem suite matches MRI
  - Acceptance: `ruby scripts/suite_results.rb differences` prints nothing and exits 0
- [x] The ruby-bench benchmarks that need gems run under `benchmarks/compare.rb`
  - Acceptance: the table has a row for each, with output matching CRuby's
  - [x] optcarrot and rubykon, which carry Gemfiles for their own development and load none
  - [x] Each benchmark's lockfile installs under `target/` with a script, and `benchmarks/compare.rb` runs the benchmarks that load a Gemfile with those gems
  - [x] The pure Ruby gems: addressable's nine, chunky-png, erubi, hexapdf, lee, liquid-compile, liquid-il, liquid-render, mail, rack, grape, graphql, tinygql, rubyboy, rubocop, and ruby-lsp
  - [x] The gems with C extensions: psych-load, liquid-c, graphql-native, fluentd, sequel, and activerecord
  - [x] The Rails applications: erubi-rails, railsbench, lobsters, and shipit
    - [x] erubi-rails and shipit
    - [x] stackprof, which railsbench's and lobsters' bundles hold, builds against Metorex's C API and samples a running program: postponed jobs run at a safe point, `rb_profile_frames` reads the frames, and the allocation event fires for its object mode
    - [x] railsbench and lobsters

## Core methods

Of the 2,337 methods ruby/spec's `core/` describes, these are the ones MRI 4.0.10 finds with `instance_method` or `method` and Metorex does not. Every other described method Metorex finds, or MRI 4.0.10 lacks too, as with `Kernel#taint`, `File.exists?`, and the methods specs guard for Ruby 4.1.

- [x] `UnboundMethod.instance_method(:bind)`, `UnboundMethod.instance_method(:bind_call)`, and `GC.instance_method(:garbage_collect)` return the method, as MRI's do. Calling all three already works, from `src/vm/native_methods/method_object_methods.rs` and the `GC` native methods
  - Acceptance: a `tests/_examples` file prints the `parameters` of each, and its output matches MRI 4.0.10's

## Faster and smaller than MRI

Work here starts once `scripts/run_ruby_spec.sh` passes and `ruby scripts/suite_results.rb differences` exits 0, so every ruby/spec file and every file of the popular gems' suites matches MRI.

The README's table has 86 rows. Metorex is slower than CRuby on 85 of them, with the median row at 17.5× CRuby's time and liquid-c at 1385.7×, and peaks above CRuby's memory on 69, with graphql-native at 874 MB against 35 MB. Each item is measured with `ruby benchmarks/compare.rb` on one machine, and the README's table is rerun after each. No item makes another row slower or larger than it was.

- [x] Where the time goes: a profile from `scripts/profile.sh` and the `METOREX_COUNTERS` report of each of the 15 slowest rows against CRuby (liquid-c, protoboeuf-encode, ruby-json, keyword_args, erubi-rails, railsbench, hexapdf, send_bmethod, activerecord, tinygql, graphql, send_rubyfunc_block, sequel, respond_to, and 30k_variables), with the functions taking the most samples named
  - Acceptance: `docs/engine/profiling.md` records each profile and the commands that produced it
- [x] Where the memory goes: the `METOREX_MEMORY_REPORT` report of each of the 10 rows with the highest peak against CRuby's (graphql-native, hexapdf, activerecord, liquid-c, sequel, shipit, graphql, railsbench, rubocop, and lobsters)
  - Acceptance: `docs/engine/memory-management.md` records each report, with its categories adding up to within 10% of the run's peak resident set size
- [ ] Calls: keyword_args, send_bmethod, send_rubyfunc_block, and respond_to take no more than CRuby's time
  - [x] Locals are read and written by their slot in the frame rather than by name
    - Acceptance: `Scope::get_here` and `NameHasher::get_index_of` are absent from send_bmethod's profile
  - [x] A call's frame is made without a heap allocation
    - Acceptance: `METOREX_COUNTERS` reports 0 heap allocations per call of send_bmethod's `Object#zero`
  - [x] Keyword arguments are matched to the callee's parameters once per call site, with no Hash built
    - Acceptance: `METOREX_COUNTERS` reports 0 heap allocations per call of keyword_args's `Object#add`
  - [x] A block literal is not built again on each call of the method holding it
    - Acceptance: `METOREX_COUNTERS` reports no more heap allocations per call of send_rubyfunc_block's `C#ruby_func` than the block's captured cells
  - [x] `respond_to?` is answered from the class's method cache by symbol id
    - Acceptance: `memcmp` and `Class::find_method` are absent from respond_to's profile
  - [x] A call of a method whose cached facts rule out refinements, native answers, stubs, trace events, and coverage enters the body without the checks for them, and records the method, its arguments, its frame, and its owner in one entry pushed per call rather than four stacks
    - Acceptance: `with_call_frame` and `answered_natively_first` take under 0.1% of the samples below the benchmark's block in send_rubyfunc_block's and keyword_args's profiles
  - [x] A method body runs without a `Scope` of its own: `self`, the block, and the locals live in the run's frame, and a `Scope` is made only when `binding`, `eval`, a block literal, or `local_variables` asks for one
    - Acceptance: `push_isolated_scope`, `pop_scope`, and `define_named` are absent from send_rubyfunc_block's, keyword_args's, and send_bmethod's profiles
    - [x] A plain method's scope is entered with `self`, the block, and its frame's places bound in one step
      - Acceptance: `hand_block` and `hold_method_frame` are absent from send_rubyfunc_block's profile, and `define_named` appears there only under block execution
    - [x] A method body that never asks for its scope runs with `self`, the block, and its locals held in the run, and a `Scope` is made when `binding`, `eval`, a block literal, `local_variables`, or a caller's binding asks for one
      - Acceptance: below the calls of `add` in keyword_args's profile, `push_isolated_scope`, `make_method_scope`, and `Scope::enter_method` are absent
    - [x] A block's body runs its parameters in the run as a method's body does, with no `Scope` of its own until something asks for one
      - Acceptance: `define_named` and `bind_block_params` are absent from send_rubyfunc_block's and send_bmethod's profiles, and `push_isolated_scope` is absent from keyword_args's
  - [x] A block literal handed to a call becomes a `Block` object only when the callee takes it as one, through `&block`, `proc`, or `Proc.new`
    - Acceptance: `evaluate_block_literal` is absent from send_rubyfunc_block's profile
    - [x] A call whose site has cached a method body hands the body the literal and the frame the call was made from, rather than a `Block`, and the `Block` is made from them the first time the body reads its block other than through `block_given?`
      - Acceptance: `evaluate_block_literal` is absent from send_rubyfunc_block's profile
      - [x] A block literal's `Block` can be made after the call it is written on has entered its callee, reading the caller's `self`, constant nesting, file, refinements, and `return` target from where the call recorded them rather than from the tops of the stacks
        - Acceptance: a `tests/_examples` file whose callee yields to a literal made after entry prints the caller's `self`, a constant resolved in the caller's nesting, `__FILE__`, and the value of a `return` from the literal, matching CRuby's output
      - [x] A call entered without the general checks hands a body that reads its block only through `yield` and `block_given?` the literal unmade, and `yield` makes the `Block` from the recorded caller
        - Acceptance: `evaluate_block_literal` is absent from send_rubyfunc_block's profile
    - [x] `yield` to a literal a body holds unmade runs the literal's body in the cells of the frame it was written in, with no `Block` made
      - Acceptance: a `tests/_examples` file yielding 1,000 times to a literal written on a call reports `blocks built: 0` under `METOREX_COUNTERS`
      - [x] A call whose site has cached nothing yet hands a body that reads its block only through `yield` and `block_given?` the literal unmade, looking the method up and compiling its body to decide
        - Acceptance: a `tests/_examples` file making one call with a literal to such a method reports `block literals handed unmade: 1` under `METOREX_COUNTERS`
      - [x] `METOREX_COUNTERS` counts the blocks the program builds, not the ones built while metorex starts up before the program runs
        - Acceptance: an empty `tests/_examples` file reports `blocks built: 0` under `METOREX_COUNTERS`, with gems loaded and with `--disable-gems`
      - [x] `yield` runs a literal handed unmade from a block statement the running method holds by value, made into a `Block` object only when `binding` asks for it
        - Acceptance: a `tests/_examples` file yielding 1,000 times to a literal written on a call reports `blocks built: 0` under `METOREX_COUNTERS`
  - [x] Machine code calls a method its call site has cached by entering the callee's run directly, and reads a constant from its site's cache without calling into the interpreter
    - Acceptance: `call_from_unit`, `call_with_block_through`, and `read_constant_through` are absent below the block handed to `times` in send_rubyfunc_block's profile
    - [x] Machine code reads a constant its `GetConstant` site has cached from that cache, without `step`
      - Acceptance: `read_constant_through` is absent below the block handed to `times` in send_rubyfunc_block's profile
    - [x] Machine code makes a call carrying a literal handed unmade by entering the callee its site has cached, without `step_instruction` or `call_from_unit`
      - Acceptance: `call_from_unit` is absent below the block handed to `times` in send_rubyfunc_block's profile
  - [ ] The four rows take no more than CRuby's time
    - Acceptance: the Metorex ÷ CRuby column reads 1.00× or less on keyword_args, send_bmethod, send_rubyfunc_block, and respond_to
    - [x] Machine code calling a method its site has cached, passing positional arguments, enters the callee's compiled unit in a frame of registers alone
      - Acceptance: `invoke_method_passing` and `run_compiled_method_body` are absent below the block handed to `times` in send_rubyfunc_block's profile
      - [x] Machine code enters a plain method its site has cached through an entry of its own
        - Acceptance: `invoke_method_passing` is absent below the block handed to `times` in send_rubyfunc_block's profile
      - [x] The callee's machine code runs from that entry directly
        - Acceptance: `run_compiled_method_body` and `run_unit_flow` are absent below the block handed to `times` in send_rubyfunc_block's profile
      - [x] A callee whose unit holds every local in registers runs without an environment method frame
        - Acceptance: `enter_method_frame` and `leave_frame` are absent below the block handed to `times` in send_rubyfunc_block's profile
        - [x] A method unit with no block literal and nothing reading a name through the environment (`binding`, `eval`, `local_variables`, `defined?`, a bare name the unit does not assign, a pattern or `rescue =>` binding) holds its parameters and locals in registers: the arguments are written into them on entry, and `GetLocal`/`SetLocal` compile to moves
          - Acceptance: `bind_params` and `frame_cell` are absent below the block handed to `times` in the profile of `tests/_examples/jit/locals_in_registers.rb`, a two-parameter method assigning a local, called from a `times` block as many times as the example's argument says, run with 10000000
        - [x] Such a callee making no call by name has its `self` and block read from a frame the environment holds unpushed while execution stands in its body, and the call pushes no environment frame for it
          - Acceptance: `enter_method_frame` and `leave_frame` are absent below the block handed to `times` in send_rubyfunc_block's profile
      - [x] The callee's `CallFrame` is built only when a backtrace, `caller`, or `binding` reads the stack
        - Acceptance: `frame_names_for` and `close_method_frame` are absent below the block handed to `times` in send_rubyfunc_block's profile
    - [x] Machine code calling a method its site has cached, passing keywords written as pairs, writes their values into the callee's parameter slots and enters it the same way
      - Acceptance: `bind_passed_keywords` and `resolve_bare_call` are absent below the block handed to `times` in keyword_args's profile
    - [x] Machine code calling a method `define_method` made enters its body the same way
      - Acceptance: `bind_params` and `closing_over` are absent below the block handed to `times` in send_bmethod's profile
    - [x] Machine code reads a local its block closes over from that local's cell
      - Acceptance: `read_bare_name` and `read_closed_over` are absent from respond_to's profile
    - [x] The four rows are measured again, with a child added here for what each profile shows is left
      - Acceptance: every function holding over 5% of a row's samples below its `times` block in a fresh profile is named by a child
    - [x] Machine code making a bare call on `self` that its site has cached enters the callee through the site's own entry, as a call written with a receiver does, without deciding the route again
      - Acceptance: `call_resolved`, `decide_route`, `step_call_resolved_reaching`, and `invoke_method_passing` are absent below the block handed to `times` in keyword_args's and send_bmethod's profiles
    - [ ] Entering and leaving a plain method pushes and pops only the call-stack entry a backtrace reads, not also a running-method, constant-nesting, class-variable, running-code and parked `$~` entry on every call
      - Acceptance: `enter_plain_method` and `around_unit_call` each hold under 5% of the samples below the block handed to `times` in keyword_args's, send_bmethod's, and send_rubyfunc_block's profiles
      - [x] A plain method whose body only moves values, loads literals, does arithmetic and comparisons, branches and returns enters without its running-method, constant-nesting and class-variable entries
        - Acceptance: `tests/_examples/jit/bodies_without_method_records.rb` prints what CRuby prints, interpreted and compiled, and the drop of a `RunningMethod` is absent below the block handed to `times` in keyword_args's and send_bmethod's profiles
      - [x] A plain method whose body reads constants and yields enters without its running-method and class-variable entries, reading constants from its own nesting and the block from its frame
        - Acceptance: an example reading constants, yielding, and calling `block_given?` from such a body prints what CRuby prints, interpreted and compiled, and the drop of a `RunningMethod` is absent below the block handed to `times` in send_rubyfunc_block's profile
      - [x] A plain method whose body cannot set `$~` or `$_` enters without parking them, and with no trace or coverage running it enters without a running-code record
        - Acceptance: `park_last_match_and_line` and `enter_running_code` are absent below the block handed to `times` in the three profiles
      - [x] A plain call's call-stack entry takes the file, owner path and caller's scope the method and caller already hold, without working them out on each call
        - Acceptance: `frames_file`, `BodyFacts::owner_path` and `CallFrame::entered_from` are absent below the block handed to `times` in the three profiles
      - [x] Re-measure the three rows against the parent's acceptance
        - Measured: `around_unit_call` holds 4.0% in send_rubyfunc_block and less in the other two. `enter_plain_method` holds 15.2%, 17.4% and 16.8%, nearly all of it work inlined into it and spread over a dozen steps of 1-2% each: the compiled-body lookups, building and dropping the `CallFrame`, the environment's unpushed frame, the frame id, the running file, the def scope, class-variable home and refinement scopes, and the trace checks
      - [x] A plain call looks up its method's compiled body once, borrowed from the method rather than shared
        - Acceptance: `enter_plain_method`, `run_plain_body` and `run_plain_method_body` call neither `compiled_method` nor `method_frame_layout`
      - [x] A method frame entered unpushed is one frame the environment keeps idle between calls, given `self` and the block on entry and cleared on leaving, and a plain call drops its call-stack entry and its handed block literal where they lie rather than moving them out first
        - Acceptance: `enter_unpushed_method_frame` builds no `BodyFrame` and `leave_unpushed_method_frame` releases none
        - Measured: send_rubyfunc_block runs in 818ms, from 843ms, and `enter_plain_method` holds 16.2% of the samples below the block handed to `times`, the rest spread over steps of about 1% each
      - [x] A body that reads no class variable and makes no block runs without a frame id or class-variable home of its own, a call-stack entry derives its label from its method and holds its counts in fewer bytes, and a call with no handed literal copies none out
        - Acceptance: `tests/_examples/jit/bodies_without_frame_ids.rb` prints what CRuby prints, interpreted and compiled, and a `CallFrame` is 184 bytes, from 224
        - Measured: keyword_args, send_bmethod and send_rubyfunc_block run in 862ms, 1296ms and 746ms, from 895ms, 1349ms and 785ms, and `enter_plain_method` holds 11.6%, 12.6% and 14.9% of the samples below the block handed to `times`. What is left is reference counting for the call-stack entry and nesting, the move of a handed literal, and reading the body's entry flags through the compiled unit
      - [x] A plain call reads its body's entry flags from its method rather than its compiled unit, reads its receiver for a trace only when a trace is on, and a block literal handed unmade carries its caller's stack counts in 32 fewer bytes
        - Acceptance: `enter_plain_method` reads no `local_registers` and clones no receiver, and the full suite passes
        - Measured: send_rubyfunc_block runs in 760ms and `enter_plain_method` holds 13.4% of the samples below the block handed to `times`, from 14.9%. Caching the frame layout and holding it by pointer moved the samples to the next step without lowering them, and were reverted. What is left is about 30 steps of 1-2% each across the call-stack entry, the environment frame and the nesting, which a single record per call would replace
      - [x] A plain call of a body that holds its locals in registers, makes no call by name, and reads neither the running-method nor the class-variable entry runs through an entry of its own, which pushes the call-stack entry, hands the environment `self` and the block, and switches the running file only when the method was written in another, without the frame id, def scope, class-variable home, refinement scopes, parked `$~`, or the trace checks a body that reads them needs, and a call-stack entry keeps where a block was written in a record of its own
        - Acceptance: `tests/_examples/jit/lean_entries.rb` prints what CRuby prints, interpreted and compiled, and a `CallFrame` is 136 bytes, from 184
        - Measured: keyword_args, send_bmethod and send_rubyfunc_block run in 829-901ms, 1245-1296ms and 726-752ms across two profiled runs, from 872ms, 1334ms and 751ms, and the lean entry holds 5.0-6.4%, 6.6-7.7% and 8.4-8.8% of the samples below the block handed to `times`, from 12.3%, 12.4% and 14.3% in `enter_plain_method`. The environment frame's enter and leave are now out of line and hold 3.0% between them in send_bmethod. Most of what is left in the entry sits on its first lines, the prologue and the first reads of the virtual machine and the method
      - [ ] The lean entry holds under 5% of the samples below the block handed to `times` in the three profiles, on a build with nothing forced out of line
        - Acceptance: the lean entry and `enter_plain_method` each hold under 5% of the samples below the block handed to `times` in keyword_args's, send_bmethod's and send_rubyfunc_block's profiles
    - [ ] Machine code runs a plain callee's compiled code without `run_plain_method_body` and `run_unit_in` finding the code and starting a unit run on each call
      - Acceptance: `run_plain_method_body` and `run_unit_in` each hold under 5% of the samples below the block handed to `times` in keyword_args's, send_bmethod's, and send_rubyfunc_block's profiles
    - [ ] A plain method whose locals live in registers is left without `BodyFrame::release` taking apart a table of locals
      - Acceptance: `BodyFrame::release` is absent below the block handed to `times` in keyword_args's, send_bmethod's, and send_rubyfunc_block's profiles
    - [ ] A cached constant read and a call's nesting check read the virtual machine's own fields, not thread-locals
      - Acceptance: `_tlv_get_addr` and `ConstantCache::find` each hold under 5% of the samples below the block handed to `times` in send_rubyfunc_block's profile
    - [ ] Machine code answers a `respond_to?` site from the answer it kept for the receiver's class without leaving machine code
      - Acceptance: `make_call`, `call`, `kept_respond_to_at`, and `respond_to_answer` are absent, and `run_unit_in` holds under 5% of the samples, below the block handed to `times` in respond_to's profile
    - [ ] Machine code reads a closed-over local from the cell it found when the block was entered, without asking the environment for the block's captures on each read
      - Acceptance: `read_closed_over_local` and `Environment::read_captured` are absent below the block handed to `times` in respond_to's profile
    - [x] A call site knows once whether its name is a Kernel function auto-invoked when named bare, and opening a method frame keeps its definee without searching the entries of the frames below it
      - Acceptance: `bare_call_on_self` compares no names, and `open_method_frame` keeps its definee through `FrameEntries::insert_new`, which pushes without a search
      - Measured: fib runs in 1.47s, from 1.53s, and grape in 7.84-7.88s, from 8.07s
    - [x] Reading `self` at the top level takes `main` from the virtual machine rather than from `TOPLEVEL_BINDING` in the globals, a call site keeps a name no scope holds as unbound until a scope holds a name it had not held before, and a plain-object check compares `Object` by pointer before by name
      - Acceptance: `eval_self` and `undefined_self_error` are gone, `step_bare_call`, `bare_call_on_self` and `resolve_bare_call` skip the scope chain through `never_bound_noting`, and the full suite passes
      - Measured: send_bmethod runs in 1.01s and keyword_args in 722ms, grape in 7.66s from 7.84-7.88s, and fib in 1.45s from 1.47s
    - [x] `METOREX_COUNTERS` counts the calls of methods written in Ruby that take the general entry by what kept each from the plain one, a reader of one instance variable answers without the general entry once the native methods are known to answer nothing for it, and a method keeps the native misses of four classes rather than one
      - Acceptance: `tests/_examples/cli_flags/general_entries.rb` reports each reason it reaches in the counters tests, and grape's calls taking the general entry fall to 4.0 million from 5.3 million
      - Measured: grape runs at 24.9-25.4× CRuby, from 25.3×, so moving those calls to the plain entry did not shorten it
    - [x] A call of a stub `alias_method` cut from a native method dispatches under the name the stub holds without copying it
      - Acceptance: `tests/_examples/calls/native_alias_calls.rb` makes fewer than seven heap allocations a call, from ten
    - [x] A native method called on a core value goes to its owner's table without the checks for instances, classes, and callables, a Symbol answers its character methods without asking Object's first or reading the table of core names, a call filling every optional parameter and a call of a method the program wrote on a Hash, Array, or String subclass take the plain entry, a `super` reaching a core class's native methods is kept, and `Hash#[]` answers a key it found without looking it up again
      - Acceptance: `tests/_examples/calls/optional_parameter_calls.rb` and `tests/_examples/calls/symbol_character_calls.rb` print what CRuby prints, and the counters report for `tests/_examples/cli_flags/general_entries.rb` names neither `Account#quote`, called with its optional parameter, nor `Ledger#total`, written on a Hash subclass
      - Measured: `benchmarks/workloads/general_entry_calls.rb` runs 10 million calls of a method with an optional parameter in 4.71s, from 7.48s, of one with only required ones in 4.70s, from 6.07s, and 3 million reads through a Hash subclass's `[]` calling `super` in 2.64s, from about 3.1s. grape runs at 23.8× CRuby, from 24.1×
    - [x] A method reached by `super` or found on a module or superclass keeps the native methods' miss under its receiver's class, a call on a class or module takes the plain entry once the miss it keeps is recorded and names its frame with a dot, and a method declaring a block parameter takes the plain entry with the block, or nil, bound to it
      - Acceptance: `tests/_examples/calls/block_parameter_calls.rb` and `tests/_examples/jit/lean_entries.rb` print what CRuby prints, and the counters report for `tests/_examples/cli_flags/general_entries.rb` names neither `Stamped#stamp`, reached by `super`, nor `Account.open`
      - Measured: activerecord enters 5.9 million calls without the plain entry, from 16.7 million, and runs at 21.5× CRuby, from 23.3×, and grape at 22.2×, from 23.8×
    - [x] Machine code calls a bare name on the `self` a block closed over, rather than counting the read as one it cannot make, and `METOREX_COUNTERS` reports the bare names machine code left to the interpreter
      - Acceptance: `tests/_examples/jit/bare_calls_in_blocks.rb` prints what CRuby prints, interpreted and compiled, and its counters report names no `Endpoint` read among the bare names left to the interpreter
      - Measured: grape leaves 13 bare-name reads a request to the interpreter, from 27, and runs in 6.78s, from 7.13s
- [ ] C extensions: liquid-c, graphql-native, psych-load, sequel, and fluentd take no more than CRuby's time, and graphql-native, liquid-c, and sequel peak at no more than CRuby's
  - [x] A return from Ruby code to C compares only the strings handed to C that changed while Ruby code ran, rather than every buffer handed out over the run
    - Acceptance: a C function keeping a string's pointer across a block that changes the string reads the change, in `tests/_examples/c_extensions/c_strings.rb`, and `carry_changes_in` no longer walks every buffer
    - Measured: liquid-c runs in 1.15s, from 38.31s, and erubi-rails in 19.94s, from 38.52s
  - [x] Leaving C carries back what C wrote only into the Array buffers handed to the calls into C still running, rather than every buffer handed out over the run
    - Acceptance: `tests/_examples/c_extensions/c_arrays.rb` prints what it printed, and `carry_element_writes_back` no longer walks every buffer
    - Measured: liquid-c runs in 659.8ms, from 1.15s
  - [x] `strftime` fills in a template of plain numeric directives in Rust, in the template's encoding, and refuses a template that ends inside a directive, and `Date._parse` reads `YYYY-MM-DD HH:MM:SS` with a fraction and an offset in one match
    - Acceptance: `tests/_examples/dates/plain_strftime_templates.rb` and `tests/_examples/dates/date_parse_plain_written.rb` print what CRuby prints
    - Measured: sequel runs in 471.0ms, from 694.3ms
- [ ] Bytes and parsing: protoboeuf-encode, ruby-json, tinygql, graphql, and hexapdf take no more than CRuby's time, and hexapdf and graphql peak at no more than CRuby's
  - [x] A StringScanner match keeps its groups' spans in one flat array and makes the object that reads them only when a group is read, and asks for its groups' names only for a named group
    - Acceptance: the StringScanner specs in `ruby/spec/library/stringscanner` pass, and `StringScanner#skip` makes no `MatchSpans`
    - Measured: ruby-json runs in 4.63s, from 6.19s, tinygql in 7.31s, from 9.39s, and graphql in 760.5ms, from 998.9ms
  - [x] A call made while a refinement is in force looks for a refined method only when a refinement in force defines the name
    - Acceptance: the refinement specs pass, and `find_refinement` makes no key strings for a name no refinement in force defines
    - Measured: hexapdf runs in 27.02s, from 37.30s
  - [x] Array#sum adds in Rust, Floats with Kahan-Babuska compensation as CRuby does, and a Hash looks for a Symbol key only in that Symbol's slot
    - Acceptance: `tests/_examples/enumerable/float_sum_compensation.rb` and `tests/_examples/hashes/symbol_keys_from_strings.rb` print what CRuby prints, and the `METOREX_COUNTERS` report for hexapdf has no `GlyphList#load_file -> Symbol#eql?` path
    - Measured: hexapdf runs in 20.92s, from 27.44s
  - [x] `Regexp#match?` borrows the subject's text, finds a compiled pattern without making a key, reads the pattern's encoding as a held name, and matches without reading offsets or building captures
    - Acceptance: `tests/_examples/calls/match_predicate_calls.rb` prints what CRuby prints, and its native `match?` calls make fewer than three heap allocations each, from 15
    - Measured: hexapdf makes 300.0M heap allocations, from 308.9M
  - [x] A method written under `using`, or called while a refinement is in force, takes the plain entry with its own refinements put in place, the refined class names an entry holds are shared rather than copied, and the operator, `[]`, `===` and interpolation fast paths stay on unless a refinement in force defines the name they stand for
    - Acceptance: `tests/_examples/calls/refined_method_calls.rb` prints what CRuby prints with `Ruler#width` taking the plain entry, and the refinement specs in `ruby/spec/core/module` and `ruby/spec/core/refinement` pass
    - Measured: `benchmarks/workloads/refined_calls.rb` runs in 1.17s, from 1.70s, and hexapdf enters 4.3M calls without the plain entry, from 11.4M, and makes 264.4M heap allocations, from 300.0M
  - [x] A Hash read keyed by an instance whose class has had Kernel answer `#hash` under the current method state hashes the object id without sending `#hash`, a hashed slot's name is held in the slot itself, and a located slot is handed back without being copied into a String
    - Acceptance: `tests/_examples/calls/instance_key_lookups.rb` prints what CRuby prints, and its `Spacing#glue_for` calls make fewer than two heap allocations each, from 7.4
    - Measured: hexapdf runs in 17.11s at 20.3× CRuby, from 20.34s at 23.1×, and makes 250.9M heap allocations, from 264.4M
  - [x] The collector, the object ids, and the record of frozen collections place an object's address with the address hasher, which spreads aligned addresses over every bucket, rather than with the name hasher or SipHash
    - Acceptance: the collector and `object_id` tests pass
    - Measured: hexapdf spends 2.02s in its 35 collections, from 2.59s
  - [x] A range slice of an Array, as `items[start..-1]`, shares the source's elements until either array is written, so hexapdf's text layouter does not copy the items left after each page
    - Acceptance: `tests/_examples/array_methods/shared_slices.rb` prints what CRuby prints, and `tests/_examples/array_methods/shared_slice_bytes.rb`, slicing a 100,000-element array 1,000 times, allocates under 50 MB in all
    - [x] An Array holds its elements in an `ArrayItems` of its own rather than a bare `Vec`
      - Acceptance: the full suite passes
    - [x] `ArrayItems` reads as a slice and changes its elements only through methods of its own
      - Acceptance: the full suite passes, and no code outside `ArrayItems` takes its `Vec` by `&mut`
    - [x] A range slice holds the source's elements with its start and end, either array copies its own range before its first write, and the collector walks shared elements once
      - Acceptance: the parent's acceptance
    - Measured: hexapdf runs in 14.75s at 17.8× CRuby, from 17.82s at 20.5×, and peaks at 863 MB, from about 5 GB
  - [x] A block called once per element makes no heap allocation per call, and reads its parameters and the locals it closed over without looking their names up, and `first(n)` and `last(n)` copy only the elements they answer
    - Acceptance: `tests/_examples/array_methods/walks_without_copying.rb`, which calls a block that adds to a closed-over local 600,000 times and takes `first(2)` and `last(2)` of a 100,000-element array 300 times each, prints what CRuby prints and makes under 1,000,000 heap allocations and under 50 MB in all
    - [x] `first(n)` and `last(n)` read the array after coercing the count and copy only the elements they answer
      - Acceptance: `first(2)` and `last(2)` of a 100,000-element array 300 times each allocate under 50 MB in all
    - [x] A block call keeps its frame's scope fields without a box of their own, and `each`, `map`, and `select` hand the block its element without a list per call
      - Acceptance: the full suite passes, and a block call from `each` makes no heap allocation
    - [x] A block body holds its parameters and the closed-over locals it assigns by place, with the cell of each closed-over local found once per block rather than by name on each call
      - Acceptance: the parent's acceptance, and `Captures::get_index_of` and `Environment::get` are absent below the block in the example's profile
    - Measured: a block adding to a closed-over local runs 30 million calls in 5.4s, from 6.9s, with no heap allocation per call, from two. hexapdf runs at 16.7× CRuby, from 17.8×, and grape at 24.1×, from about 25×
- [ ] Rails: activerecord, erubi-rails, railsbench, lobsters, and shipit take no more than CRuby's time and peak at no more than CRuby's
  - [x] With a profiler's job registered, a statement writes for `rb_profile_frames` only the frames that changed since the last one, and the line of each, without making a name, a path, or a definition line for a frame written before, and a call-stack entry reads its call line without parsing it
    - Acceptance: `tests/_examples/c_extensions/c_profiling.rb` prints what it printed, and `write_running_frame` makes no frame names, paths, or definition lines for depths below the first changed one
    - Measured: railsbench, which loads stackprof, runs in 18.80s, from 41.94s
  - [x] A `super` from an instance with no singleton class reuses the method it reached before while no method table or mixin chain changed, a string literal carries its chill notice as a mark, and comparing two strings borrows their bytes
    - Acceptance: the full suite passes, `Notes::default` is absent below `evaluate_string_literal` in erubi-rails's profile, and `super_ancestors` holds under a fifth of the samples it held there
    - Measured: erubi-rails's program thread takes 34,650 samples, from 39,674
  - [x] Statements write the running frames for `rb_profile_frames` only while an interval timer is armed, and otherwise before a triggered job runs and when C asks for them
    - Acceptance: `tests/_examples/c_extensions/c_profiling.rb` reads the frames from a profiling timer's signal handler, and `run_profiling_work` is absent from the top of railsbench's profile
    - Measured: railsbench runs in 14.66s, from 18.80s, and lobsters in 5.90s, from 6.31s
  - [x] `Time.new` reads a whole date and time written in UTC, as a database stores one, in Rust, `Time.at` of a Time copies its seconds rather than going through a Rational, and C asking for an encoding's index looks it up once
    - Acceptance: `tests/_examples/dates/times_from_written_utc.rb` prints what CRuby prints, and the `METOREX_COUNTERS` report for activerecord has no `#bind_params -> Module#name` path
    - Measured: activerecord runs in 2.39s, from 3.61s, and `benchmarks/workloads/time_parsing.rb` in 402.3ms, from 1.59s
  - [x] `Date#strftime` fills plain templates, the ISO 8601 ones included, in Rust, and `CGI.escapeHTML` escapes in Rust
    - Acceptance: `tests/_examples/dates/date_plain_strftime.rb` and `tests/_examples/stdlib/cgi_escape_html_bytes.rb` print what CRuby prints, and the `METOREX_COUNTERS` report for erubi-rails has no `Date#format_directive` path
    - Measured: erubi-rails runs in 9.64s, from 19.24s
  - [x] `ObjectSpace::WeakMap` keeps its entries by each key's object id, so a lookup reads one entry rather than rebuilding the list of live ones
    - Acceptance: `tests/_examples/object_space/weak_map_entries.rb` prints what CRuby prints, and the `METOREX_COUNTERS` report for activerecord has no `ObjectSpace::WeakMap#pairs -> Array#push` path
    - Measured: activerecord runs in 2.42s, from 2.45s, and makes 112 million heap allocations, from 270 million
- [ ] Every row takes no more than CRuby's time
  - Acceptance: the Metorex ÷ CRuby column reads 1.00× or less on every row
- [ ] Every row peaks at no more than CRuby's memory
  - Acceptance: the Metorex peak column is at or below the CRuby peak column on every row
- [ ] Every row is faster than CRuby and peaks lower
  - Acceptance: the Metorex ÷ CRuby column reads below 1.00× on every row, and the Metorex peak column is below the CRuby peak column on every row

## Beyond Ruby

Work here starts once every item above is checked, apart from the ones waiting on a CI or Jenkins run.

The features the README lists that Metorex does not have yet. Each starts with a design recorded in `docs/language/<feature>.md`: the syntax or API, how it sits beside the Ruby it extends, and what ruby/spec and RSpec parity require of it.

- [ ] Traits
- [ ] Optional static typing and type inference
- [ ] Channels, async and await, and atomics
- [ ] `Deque`, `PriorityQueue`, and `TreeMap`
- [ ] MessagePack serialization
- [ ] A language server
- [ ] A debugger
- [ ] A linter and formatter

## Code as objects

A Metorex program can read its own code today. `Method#body`, `Proc#statements`, and `parse` return syntax tree nodes as hashes built by `src/vm/native_methods/ast_methods.rs`. It cannot write code back, and the hashes leave out much of the tree:

- The serializer handles 22 of the 41 expression types and 10 of the 30 statement types. The rest come out as `{"type" => "Unknown"}`.
- `InterpolatedString` leaves out its parts, `MethodDef` leaves out its body, `MethodCall` leaves out its trailing block, and lambda and method parameters keep only their names.
- No node carries its source position.

This section gives programs node objects in place of hashes. Each object wraps the parser's own `Expression`, `Statement`, or nested structure, so nothing is copied into a second format and nothing can be left out. Nodes are immutable. A program reads them, builds new ones with typed constructors or `copy`, walks and rewrites trees, runs them, and installs them as methods. Code built from nodes behaves the same as the code would if it had been written in a file.

Every Ruby method keeps its Ruby behavior. The new operations get Metorex-only names, as `get_source` and `parse` have.

### Design decisions

These come first because every class, reader, and constructor is written against them.

- [ ] Class layout: the namespace (`Metorex::AST` or another), one class per node type and per nested structure (`Parameter`, each `MatchPattern` variant, `HashPatternRest`, `MatchCase`, `ExprMatchCase`, `RescueClause`, `ElsifBranch`, `InterpolationPart`), the parent classes (`Node`, `Expression`, `Statement`, `Pattern`), and reader names taken from the Rust field names. Where an expression and a statement share a name (`If`, `Unless`), the decision records how the two classes are told apart
  - Acceptance: `docs/meta/classes.md` lists every class with its parent, readers, and the Rust type it wraps
- [ ] Field values: what a reader returns for each Rust field type. Operators are Symbols (`:+`, `:<=>`), names are Symbols or Strings, lists are frozen Arrays, an absent optional field is `nil`, and a position is an `AST::Position` with `line`, `column`, and `offset`
  - Acceptance: the mapping for every Rust field type is in `docs/meta/classes.md`
- [ ] Equality and identity: whether `==` compares positions, what `hash` and `eql?` do so nodes work as Hash keys, and whether reading the same child twice returns the same object
  - Acceptance: recorded in `docs/meta/classes.md` with the reason for each choice
- [ ] Positions of built nodes: what a node built by a constructor reports in a backtrace, `__LINE__`, `__FILE__`, `Method#source_location`, TracePoint events, and coverage
  - Acceptance: `docs/meta/positions.md` records the file name and line each of those shows for a built node, with the reason for the choice

### Groundwork

- [ ] Node values: a heap value kind that holds an `Rc` of a parser node or nested structure, with its class looked up from the node's variant. Child readers wrap the child when it is read, with no copy of the Rust node
  - Acceptance: a test parses a method, reads its body through the wrapper, and checks the wrapped `Rc` points at the method's own body. `ObjectSpace.each_object` and `GC.start` handle the new kind
- [ ] One table for every node type: the classes, readers, and constructors come from a single list of variants and fields, generated or derived from the syntax tree types, so a node type or field added to the parser does not compile until it has a class and a reader
  - Acceptance: a compile-fail test shows the build failing when the parser has a variant or field the table lacks
- [ ] Constructors check their arguments: `AST::BinaryOp.new(op: :+, left: a, right: b)` raises `TypeError` naming the class, the keyword, and the expected type when an argument is wrong, and `ArgumentError` for a missing or unknown keyword
  - Acceptance: tests pass a wrong type, a missing keyword, and an unknown keyword to one class of each parent, and check each message
- [ ] `copy`: `node.copy(**fields)` returns a new node with those fields replaced, checked as a constructor checks them
  - Acceptance: tests check `node.copy` with no arguments equals `node`, and a replaced field reads back as the new value

### Node classes

Each item adds the classes, readers, and constructors for its node types. The acceptance for each is a test that parses `tests/_examples/meta/nodes_<group>.rb`, a file that uses every node type in the group, rebuilds every node through its constructor from the values its readers return, and compares the rebuilt node with the parser's node, positions included. The example prints one node of each type.

- [ ] Literals, variables, and names: `IntLiteral`, `FloatLiteral`, `BigIntLiteral`, `StringLiteral`, `InterpolatedString` with its parts, `RegexLiteral`, `BoolLiteral`, `NilLiteral`, `Symbol`, `Identifier`, `InstanceVariable`, `ClassVariable`, `GlobalVariable`, `MagicFile`, `MagicLine`, `MagicDir`, `SelfExpr`, `TopLevelConstant`, `ScopeResolution`
- [ ] Calls, operators, and collections: `Call`, `MethodCall` with its trailing block, `Super`, `Yield`, `Splat`, `KeywordSplat`, `BlockArg`, `Lambda` with its parameters, `BinaryOp`, `UnaryOp`, `Index`, `Array`, `Dictionary`, `Range`, `Grouped`, `Defined`, and `Parameter`
- [ ] Control flow: the `If`, `Unless`, `Case`, `BeginRescue`, and `PatternTest` expressions, and the `If`, `Unless`, `While`, `DoWhile`, `For`, `Return`, `Break`, `Continue`, `Redo`, `Retry`, `Raise`, `Begin`, `BeginBlock`, and `Block` statements, with `ElsifBranch` and `RescueClause`
- [ ] Pattern matching: `Match` and `CaseIn`, with `MatchCase`, `ExprMatchCase`, every `MatchPattern` variant, and `HashPatternRest`
- [ ] Definitions and assignment: `FunctionDef` and `MethodDef` with body and parameters, `ClassDef`, `ModuleDef`, `SingletonClass`, `Include`, `Extend`, `Alias`, `AttrReader`, `AttrWriter`, `AttrAccessor`, `Assignment`, `MultipleAssignment`, `DeclareLocals`, and the `Expression` statement
- [ ] Every file: the rebuild test passes on every `.rb` file under `tests/_examples`

### Getting nodes

- [ ] `AST.parse(source)` returns an array of statement nodes, and raises `SyntaxError` with the parser's message and position for invalid source
  - Acceptance: `tests/_examples/meta/parse.rb` parses a method definition and prints its name and parameters, and parses invalid source and prints the error
- [ ] `Method#ast` and `Proc#ast` return the `MethodDef` node of a method and the `Lambda` node of a Proc, wrapping the bodies they run
  - Acceptance: `tests/_examples/meta/method_ast.rb` prints `Invoice#total`'s operator, parameters, and position, and does the same for a block
- [ ] `quote { ... }` returns the statements of the block as nodes without running it
  - Acceptance: `tests/_examples/meta/quote.rb` quotes `a + b` with neither `a` nor `b` defined and prints the node
- [ ] `node.source` returns the source text the node was parsed from, or `nil` for a built node
  - Acceptance: `tests/_examples/meta/source.rb` prints the source of a method body and of one argument of a call in it

### Walking and rewriting

- [ ] `children` returns a node's child nodes in source order, and `each_node` yields the node and every node below it, depth first
  - Acceptance: `tests/_examples/meta/walk.rb` counts the `MethodCall` nodes in a parsed file and prints their method names
- [ ] `AST::Visitor`: a subclass defines `visit_binary_op` and the rest, one method per node class, and the default for each visits the children
  - Acceptance: `tests/_examples/meta/visitor.rb` collects every local variable a method reads
- [ ] `transform { |node| ... }` rebuilds the tree bottom up, using the block's return value in place of each node, and returns the new tree
  - Acceptance: `tests/_examples/meta/transform.rb` replaces every `IntLiteral` 5 with 10 in a method body and prints both trees' source
- [ ] Pattern matching: `deconstruct_keys` and `deconstruct` on every node class, so `case node in AST::BinaryOp[op: :+, right: AST::IntLiteral[value: 5]]` matches
  - Acceptance: `tests/_examples/meta/match.rb` finds every `x + 5` in a method body with a `case`/`in`

### Running and installing

- [ ] `node.evaluate(binding = caller's binding)` runs a statement node or an array of them and returns the last value, compiled through `compile_body` as `eval` is. Locals the nodes assign are visible to later code in the same binding
  - Acceptance: `tests/_examples/meta/evaluate.rb` builds a `BinaryOp` tree with constructors and prints its value, evaluates a `Lambda` node and calls the Proc, evaluates a `ClassDef` node and calls a method on the class, and shows the backtrace of a built `Raise` node with the position `docs/meta/positions.md` records
- [ ] `Module#define_method_from(method_def_node)` installs the method through the path `def` uses, so the method caches, compiled units, and JIT code for the old body are dropped with it
  - Acceptance: `tests/_examples/meta/install.rb` reads `Invoice#total`'s tree, changes `+ 5` to `+ 10`, installs it, and prints the new total. A test calls a method in a loop until its body is compiled to machine code, installs a new body, and checks the next call returns the new body's value
- [ ] `node.to_source` prints a tree as Ruby source, for display
  - Acceptance: for every `.rb` file under `tests/_examples`, `AST.parse(tree.to_source)` equals the tree with positions left out of the comparison

### Compatibility

- [ ] `node.to_h` returns the node as a hash with every field, and `Method#body`, `Proc#statements`, and `parse` return `to_h` hashes, so the keys programs read today (`"type"`, `"op"`, `"left"`, `"right"`, `"name"`, `"value"`, and the rest) keep their meaning. The hand-written serializer in `ast_methods.rs` is removed
  - Acceptance: `tests/_examples/site/meta.rb`, `meta_block.rb`, and `meta_parse.rb` print the same output as before, and `ast_methods.rs` no longer exists

### Documentation

- [ ] metorex.org: the "Code as objects" page documents the node classes, reading, building, walking, rewriting, pattern matching, running, and installing, with a reference page listing every class and its readers. The home page says a program can read and write its syntax tree at runtime. Each sample is a `tests/_examples/site/meta_*.rb` file with its output recorded by the examples runner
  - Acceptance: `blogin build` and `bin/check-links.raku` pass, and each sample on the page matches its recorded output

## JIT speed

Each is run with `ruby benchmarks/compare.rb` on one machine, and the README's speed section records the table.

- [ ] JIT: faster than the interpreter on every benchmark, with the table showing Metorex beside CRuby with `--yjit` on each
