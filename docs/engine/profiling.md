# Profiling

Two tools say where a run spends its time. A sampling profiler records which
function each thread is in every millisecond. `METOREX_COUNTERS=1` counts what
the interpreter evaluates, the calls it makes, and the heap allocations they
make.

## A sampling profile

`scripts/profile.sh REPORT [metorex arguments...]` builds the `profiling`
profile, a release build with line tables, runs `target/profiling/metorex` with
the arguments given, and writes the profiler's report to `REPORT`.

- On macOS the profiler is `sample`, which comes with the system. The report
  is the call tree of each thread, then a list headed "Sort by top of stack" of
  the functions samples were taken in, the most frequent first.
- On Linux the profiler is `perf`. The script runs
  `perf record --call-graph dwarf` and writes `perf report --stdio --no-children`
  to `REPORT`, with the recording beside it as `REPORT.data`.

With `PROFILE_FROM` set, the profiler attaches once the program prints a line
holding that text, so the time the program spends before it is not sampled.
`sample` slows the loading of a large library more than it slows the work
after: graphql's benchmark ran 199 seconds under `sample` from the start and 4
seconds with `PROFILE_FROM="itr:   time"`, the header ruby-bench's harness
prints before its first iteration.

Metorex runs the program on a thread of its own. The main thread waits for it
in `__ulock_wait` on macOS, so that entry in the top-of-stack list is time the
program spent, not a function it ran.

## Counters

With `METOREX_COUNTERS` set to anything but `0` or nothing, Metorex prints to
standard error at exit:

- the heap allocations the run made, and their bytes
- the blocks a block literal built. A literal run again in the scope where it
  ran last, while nothing holds the block it made there, hands out that block
  again, so a block written in a loop is built once
- the units the JIT compiled to machine code, the bytes of machine code
  they compiled to, and the runs of machine code that returned to the
  interpreter. An instruction the machine code runs itself, such as an
  Integer operation or a jump, is not counted among the instructions
  executed
- each library parsed from its source, with its name. The core library and
  the libraries a default start loads are parsed when Metorex is built, and
  the binary holds what the parse produced, so a default start lists none
- each kind of instruction executed, with its count
- the calls of methods written in Ruby that took the general entry rather
  than the plain one, counted by the first thing that kept them from it
  (`argument count` for a call leaving an optional parameter to its
  default, `rest parameter`, `no body` for a stub standing
  for a native method, `native method may answer`, and the others), then
  the 100 methods most often entered that way, each with its reason
- the bare names machine code left to the interpreter to read, neither as a
  call its site kept nor as a local the block closed over, then the 100 most
  frequent, each written with the class of the `self` it was read in. A
  local the compiler could not place in a register, a native method, and a
  call on a receiver other than an instance are read this way
- the 100 most frequent call paths, each written `caller -> callee`, with the
  number of calls and the heap allocations made while those calls ran. A
  method of a class or module itself is written `Name.method`, and a method
  answered in Rust ends in `(native)`. The allocations of a call include those
  of the calls it made, so a recursive method counts its inner calls' again.

A process started with `fork` prints its own report when it exits. `exit!`
prints none.

## The fib benchmark

Recorded on 2026-10-15 on arm64, with Metorex
0.1.0 built by rustc 1.96.0. `fib` calls `fib(32)` once per iteration, 7,049,155
calls of a method that holds an `if`, a comparison, two subtractions, and an
addition.

```sh
WARMUP_ITRS=0 MIN_BENCH_ITRS=1 MIN_BENCH_TIME=0 \
  scripts/profile.sh fib.sample \
  -I benchmarks/ruby-bench/harness benchmarks/ruby-bench/benchmarks/fib.rb

cargo build --release
METOREX_COUNTERS=1 WARMUP_ITRS=0 MIN_BENCH_ITRS=1 MIN_BENCH_TIME=0 \
  target/release/metorex \
  -I benchmarks/ruby-bench/harness benchmarks/ruby-bench/benchmarks/fib.rb
```

The iteration took 10.9 seconds under `sample`. CRuby takes 101 ms without
YJIT and 17 ms with it.

### Where the samples were taken

The program's thread was sampled 7,676 times. Of those in the top-of-stack
list:

| Where | Samples | Share |
| :-- | --: | --: |
| The system allocator: `malloc`, `free`, and the zone functions they call | 2,502 | 33% |
| `memmove`, `memcpy`, and `memcmp` | 739 | 10% |
| Dropping and cloning `Object` values and `String`s | 273 | 4% |
| Everything else, spread over the interpreter's functions | 4,129 | 53% |

The interpreter functions sampled most often:

| Function | Samples |
| :-- | --: |
| `VirtualMachine::invoke_method_unguarded` | 289 |
| `Class::find_own_method` | 190 |
| `VirtualMachine::evaluate_expression_inner` | 186 |
| SipHash, hashing a name for `Scope::define` and for a class's set of private method names | 145 |
| `VirtualMachine::evaluate_expression` | 142 |
| `Scope::get` | 134 |
| `IndexMap::get` | 127 |
| `ast::scope_locals::walk_expression` | 124 |
| `VirtualMachine::evaluate_binary_operation` | 121 |
| `VirtualMachine::method_is_restricted` | 94 |
| `VirtualMachine::execute_statement` | 81 |
| `Class::find_method_with_owner` | 74 |
| `Scope::define` | 66 |

### What the counters reported

```
heap allocations: 303961489 (10122752478 bytes)
statements evaluated: 14104637
expressions evaluated: 63481040
calls: 7055138
```

| Count | Kind |
| --: | :-- |
| 17,636,370 | `Identifier` expressions |
| 17,628,775 | `BinaryOp` expressions |
| 14,102,098 | `IntLiteral` expressions |
| 7,050,586 | `If` statements |
| 7,050,314 | `Call` expressions |
| 7,050,205 | `SelfExpr` expressions |
| 7,049,248 | `Return` statements |

Each call of `fib` makes 43 heap allocations, 304 million over the run, and
10 GB were allocated in all. Each call also evaluates 9 expressions and 2
statements, looks `fib` up again by name in `find_own_method`, checks
whether it is private, and defines `n` in a new scope, which is where the
hashing in the table above comes from.

### What this says for the design decisions

- Allocation is the largest single cost. The value representation, frame, and
  call decisions in the roadmap are measured against 43 allocations per call.
  Under CRuby, `GC.stat(:total_allocated_objects)` grows by 1 across
  `fib(25)`, which makes 242,785 calls.
- A call looks its method up by name in a hashed table each time. An inline
  cache at the call site, in the instruction set, removes that.
- `walk_expression` is `run_body_statements` calling `collect_assigned_locals`,
  which walks a method's body on each call to find the locals it assigns.
  Numbering locals into slots when a unit compiles does that once.

## Calls on bytecode

Recorded on 2026-10-17 with the counters, which count the same on any build.
Each figure is the difference between two runs of one program at two sizes,
divided by the extra calls, so startup is left out.

| Program | Heap allocations per call |
| :-- | --: |
| `tests/_examples/cli_flags/fib_calls.rb`, `fib` calling itself | 18 |
| `tests/_examples/cli_flags/calls_in_a_loop.rb`, `identity(value)` | 9 |
| `tests/_examples/cli_flags/calls_in_a_loop.rb`, `bump(by)` writing an instance variable | 13 |

The fib benchmark's 43 per call above came from the tree walker. On
bytecode, what a call still allocates is mostly its scope: a `String` and a
shared cell for each name it binds, `self` and `block_given?` among them,
and a copy of the arguments for a bare `super`. A popped scope nothing holds
is kept for the next call, so its table is not allocated again, and a block
written in a loop is built once rather than on each pass.

```sh
PASSES=1000 METOREX_COUNTERS=1 target/debug/metorex tests/_examples/cli_flags/calls_in_a_loop.rb
PASSES=2000 METOREX_COUNTERS=1 target/debug/metorex tests/_examples/cli_flags/calls_in_a_loop.rb
```

## Startup

Recorded on 2026-10-17 on the machine above with a release build.

`build.rs` parses the core library (`src/vm/prelude`) and the libraries a
default start loads with the crate's own lexer and parser, and the binary
holds the statements and the symbol names each parse recorded. A default
start then parses only the program. The class and module bodies the core
library runs still compile to instructions when they first run, which takes
1.8 ms of a start. A unit shares the bodies of the methods, blocks, classes,
and modules written in it rather than copying them, which took that from
7.8 ms.

| `metorex -e 1` | Wall time | Heap allocations |
| :-- | --: | --: |
| Parsing the core library and RubyGems at each start | 60 ms | 770,859 |
| Reading them parsed from the binary | 20 ms | 303,474 |

`ruby benchmarks/compare.rb --only=empty` times an empty script at 25.8 ms
under Metorex, 27.3 ms under CRuby 4.0.6, and 27.2 ms under CRuby with
`--yjit`.

## The 15 slowest rows against CRuby

Recorded on 2026-12-07 on arm64, with Metorex 0.1.0 built by rustc 1.99.1.
These are the 15 rows of the README's table with the largest Metorex ÷ CRuby
ratio. Each was profiled over one warmup iteration and one timed one, with
sampling from the harness's header, and counted over one timed iteration
with no warmup, so the counts include loading. sequel's iterations take under
a second, so it was profiled over ten timed iterations. A benchmark that loads
its Gemfile ran with the gems `scripts/install_benchmark_gems.sh` installed.

```sh
cd benchmarks/ruby-bench
BUNDLE_GEMFILE=benchmarks/graphql/Gemfile BUNDLE_PATH=../../target/benchmark_bundles BUNDLE_FROZEN=true \
  WARMUP_ITRS=1 MIN_BENCH_ITRS=1 MIN_BENCH_TIME=0 PROFILE_FROM="itr:   time" \
  ../../scripts/profile.sh graphql.sample benchmarks/graphql/benchmark.rb

BUNDLE_GEMFILE=benchmarks/graphql/Gemfile BUNDLE_PATH=../../target/benchmark_bundles BUNDLE_FROZEN=true \
  METOREX_COUNTERS=1 WARMUP_ITRS=0 MIN_BENCH_ITRS=1 MIN_BENCH_TIME=0 \
  ../../target/release/metorex benchmarks/graphql/benchmark.rb
```

A benchmark without a Gemfile runs the same commands without the three
`BUNDLE_` settings, and with its own file. The samples count the program's
thread. The allocator share is the samples in `libsystem_malloc` and the
stubs that call it, and the copy share is `memcmp`, `memmove`, and `memcpy`
together.

| Row | CRuby | Metorex iteration | Samples | Allocator | Copies and compares | Heap allocations | Calls |
| :-- | --: | --: | --: | --: | --: | --: | --: |
| liquid-c | 21.6 ms | 39.71 s | 32,232 | 0.5% | 84.8% | 18,120,349 | 1,429,476 |
| protoboeuf-encode | 61.3 ms | 1.39 s | 795 | 6.9% | 65.0% | 92,874,334 | 7,127,504 |
| ruby-json | 102.5 ms | 8.25 s | 10,605 | 11.4% | 7.0% | 156,940,197 | 13,950,704 |
| keyword_args | 84.8 ms | 6.18 s | 8,146 | 28.9% | 8.1% | 146,550,004 | 5,012,119 |
| erubi-rails | 452.5 ms | 52.17 s | 62,480 | 13.1% | 18.5% | 655,666,416 | 37,447,260 |
| railsbench | 773.9 ms | 59.58 s | 67,591 | 39.8% | 11.9% | 1,797,369,597 | 19,662,575 |
| hexapdf | 871.1 ms | 39.85 s | 58,051 | 15.5% | 9.0% | 676,956,114 | 50,052,984 |
| send_bmethod | 93.5 ms | 3.10 s | 3,925 | 2.3% | 3.4% | 64,550,121 | 9,012,129 |
| activerecord | 103.6 ms | 5.22 s | 5,234 | 12.8% | 6.3% | 340,716,067 | 15,994,960 |
| tinygql | 256.5 ms | 14.52 s | 17,313 | 6.4% | 4.8% | 210,303,460 | 25,001,742 |
| graphql | 27.3 ms | 1.38 s | 664 | 9.2% | 8.7% | 25,187,008 | 2,481,654 |
| send_rubyfunc_block | 59.7 ms | 2.22 s | 2,420 | 15.5% | 4.8% | 54,550,184 | 4,512,122 |
| sequel | 21.3 ms | 0.92 s | 5,029 | 17.0% | 8.9% | 301,770,529 | 23,705,579 |
| respond_to | 94.2 ms | 2.42 s | 2,786 | 11.9% | 12.9% | 30,550,429 | 12,126 |
| 30k_variables | 416.3 ms | 6.26 s | 3,601 | 10.2% | 1.3% | 29,624,530 | 612,121 |

Iteration times under `sample` run longer than the README's, which come from
a run with no profiler attached.

### liquid-c

| Function | Share |
| :-- | --: |
| `memcmp`, called from `capi::strings::carry_changes_in` | 84.6% |
| `capi::values::to_object` | 5.2% |
| `capi::strings::carry_changes_in` | 3.9% |
| `capi::strings::held_string` | 1.8% |

Each time Ruby code returns to C after any string changed,
`carry_changes_in` compares every string buffer C was handed with its
string's bytes, so the cost of one return grows with the number of buffers
handed out over the run. The most frequent call path is
`Liquid::For#render_segment -> Hash#key? (native)`, 39,760 calls.

`carry_changes_in` has since been changed to compare only the strings
handed to C whose bytes changed while Ruby code ran, which each such string
logs when it changes. liquid-c then ran in 1.15s and erubi-rails in 19.94s.

### protoboeuf-encode

| Function | Share |
| :-- | --: |
| `memmove`, 287 of 483 samples from `Array#pack`'s `pack_into_buffer` and 128 from `realloc` | 60.8% |
| `jit::make_call` | 4.2% |
| `memcmp` | 4.2% |
| `jit::run_through` | 3.3% |

The run allocated 87.9 GB in 92.9 million allocations. `pack_into_buffer`
copies the buffer it packs into, and `String#<<` grows the string it appends
to with `realloc`. The most frequent call path is
`ProtoBoeuf::TrunkItem#_encode -> String#<< (native)`, 1,262,620 calls.

### ruby-json

| Function | Share |
| :-- | --: |
| `memcmp` | 4.7% |
| `invoke_method_unguarded` | 3.7% |
| `free` and `malloc` | 7.2% |
| `execute_instruction` | 3.6% |
| `run_unit_flow` | 3.0% |

No function stands out. The most frequent call paths are
`StringScanner#attempt -> Regexp#__scan_spans__ (native)` and
`StringScanner#attempt -> StringScanner#as_pattern`, 1,237,000 calls each,
which made 18,981,427 and 9,632,591 heap allocations: the pure Ruby
StringScanner allocates 23 times for each scan.

### keyword_args

| Function | Share |
| :-- | --: |
| `free` and `malloc` | 18.2% |
| `memcmp` | 3.9% |
| `String::from` | 3.4% |
| `invoke_method_unguarded` | 3.3% |
| SipHash `Hasher::write` | 3.1% |

`<main> -> Object#add` makes 5,000,000 calls and 50,000,097 heap
allocations: 10 per call of `add(left:, right:)`. The keywords travel in a
Hash: `dict_slot_in` makes a key from a `String` for each keyword, which is
where `String::from` is called, and the key is hashed with SipHash.

### erubi-rails

| Function | Share |
| :-- | --: |
| `memcmp`, 8,243 of 9,706 samples from `capi::strings::carry_changes_in` | 15.5% |
| `capi::values::to_object` | 10.8% |
| `capi::strings::carry_changes_in` | 9.2% |
| `capi::strings::held_string` | 5.7% |
| `free` and `malloc` | 7.8% |

The same comparison of every handed-out string buffer as in liquid-c takes
about 40% of the samples. The most frequent call paths were `Date#strftime ->
String#length (native)`, 2,820,000 calls, and `Date#directive_width ->
Array#include? (native)`, 1,500,000 calls with 30,180,000 heap allocations.
`DateTime#strftime` made 404 million of the run's 491 million heap
allocations. `Date#strftime` now hands plain templates, the ISO 8601 ones
`DateTime#iso8601` writes among them, to the same Rust formatter as
`Time#strftime`, and erubi-rails runs in 9.64s, from 19.24s.

### railsbench

| Function | Share |
| :-- | --: |
| `free` and `malloc` | 25.2% |
| `capi::profiling::run_profiling_work` | 11.6% |
| `memmove` | 7.2% |
| `memcmp` | 3.6% |

The Gemfile loads stackprof, whose extension registers a postponed job when
it loads. That turned profiling on for the rest of the run, so each statement
wrote the running frame for `rb_profile_frames`, though the benchmark never
starts a profile. The run made 1.8 billion heap allocations, 222 GB.

Statements now write the running frames only while an interval timer is
armed, which is asked as each call into C returns, since stackprof on Ruby 3
and later reads them in its timer's signal handler. With no timer armed they
are written before a triggered job runs and when C asks for them.

### hexapdf

| Function | Share |
| :-- | --: |
| `object::collector::collect` | 5.5% |
| `memcmp` | 4.2% |
| `malloc` and `free` | 6.7% |
| `memmove` | 3.4% |
| SipHash `Hasher::write` | 2.9% |
| `invoke_method_unguarded` | 2.4% |

Collections take 7.4% of the samples, 4,163 of their 4,291 in
collections a statement started on finding one due. The most frequent call path is
`HexaPDF::Font::Encoding::GlyphList#load_file -> Symbol#eql? (native)`,
7,831,228 calls with one heap allocation each. `load_file` reads its file in
binary, so each name becomes a US-ASCII Symbol, and a Hash looked for such a
key by asking every key it held. It now looks only in the Symbol's own slot.
`Enumerable#sum`, written in Ruby, made 140 million of the 442 million heap
allocations in one run through `TextFragment#width`. Array#sum is now native,
and hexapdf runs in 20.92s, from 27.44s.

### send_bmethod

| Function | Share |
| :-- | --: |
| `invoke_method_unguarded` | 11.4% |
| `run_unit_flow` | 7.8% |
| `NameHasher::get_index_of` | 6.9% |
| `Scope::get_here` | 4.4% |
| `execute_method_body_in_frame` | 4.3% |

The time is in the call machinery itself, with a local looked up by name in
the scope's table on each access. `Object#zero` makes one heap allocation per
call, 4,500,000 in all.

Since then a `define_method` body reads the variables its block closed over
through the block's cells, without copying each into its scope by name on
each call, and a bare call at the top level runs on `main`. The profile now
has neither `NameHasher::get_index_of` nor `Scope::get_here`:

| Function | Share |
| :-- | --: |
| `invoke_method_unguarded` | 11.3% |
| `run_unit_flow` | 10.2% |
| `execute_method_body_in_frame` | 7.3% |
| `with_call_frame` | 5.3% |
| `step_call_resolved_reaching` | 3.0% |

### activerecord

| Function | Share |
| :-- | --: |
| `super_expr::walk_ancestors` | 7.6% |
| `invoke_method_unguarded` | 4.8% |
| `super_from_running_method` | 3.8% |
| `memcmp` | 3.7% |
| `free` and `malloc` | 6.7% |

`super` walks the receiver's ancestors to find the next method each time it
runs. The most frequent call paths were `ObjectSpace::WeakMap#pairs ->
Array#push (native)`, 1,963,836 calls, and `#bind_params -> Module#name`,
466,439 calls with 5,597,276 heap allocations. The second came from
sqlite3's `bind_param` asking for encoding indexes, each found by reading
the name of every encoding in `Encoding.list`. An index is now looked up
once per encoding. Reading a datetime column went through `Time.new` with
the written text, parsed in Ruby with 782 heap allocations each. A whole
date and time in UTC is now read in Rust, and activerecord runs in 2.39s,
from 3.61s. The `WeakMap#pairs` path came from every lookup in a WeakMap
rebuilding the list of its live entries. A WeakMap now keeps its entries by
each key's object id, which takes activerecord from 270 million heap
allocations to 112 million, with no change in its time.

### tinygql and graphql

| Function | tinygql | graphql |
| :-- | --: | --: |
| `String#ascii_only?`, in `call_string_byte_method` | 10.2% | 13.7% |
| `invoke_method_unguarded` | 5.0% | 5.1% |
| `execute_method_body_in_frame` | 4.5% | 5.3% |
| `memcmp` | 3.2% | 7.4% |

The pure Ruby StringScanner in `src/vm/stdlib/strscan.rb` calls
`@string.ascii_only?` in `pos`, and `ascii_only?` reads the whole string, so
each `pos` reads the whole document being lexed. `StringScanner#pos ->
String#ascii_only? (native)` is the most frequent call path of both: 1,546,400
calls in tinygql and 154,440 in graphql.

### send_rubyfunc_block

| Function | Share |
| :-- | --: |
| `invoke_method_unguarded` | 7.6% |
| `evaluate_block_literal` | 5.8% |
| `free` and `malloc` | 10.3% |
| `run_unit_flow` | 5.3% |
| `execute_method_body_in_frame` | 5.0% |

The block literal is built again on each of the 4,500,000 calls of
`C#ruby_func`, since a block is reused only within the scope that built it.
Since this profile, a literal whose last block nothing else holds takes the
cells of the pass it runs in, in place, rather than building another block.

### sequel

| Function | Share |
| :-- | --: |
| `free` and `malloc` | 10.3% |
| `memcmp` | 5.4% |
| `invoke_method_unguarded` | 3.4% |
| `run_unit_flow` | 2.4% |
| `jit::make_call` | 2.1% |

No function stands out. The most frequent call path is
`Random::Formatter.alphanumeric -> String#ord (native)`, 1,500,000 calls,
each making one heap allocation. Ranked by heap allocations, `Time#strftime`
and `Date._parse` came first, both written in Ruby: Sequel writes each
timestamp with `strftime` and reads each one back through `Time.parse`. A
template of plain numeric directives is now filled in in Rust, and
`Date._parse` reads `YYYY-MM-DD HH:MM:SS` with a fraction and an offset in
one match. sequel runs in 471.0ms, from 694.3ms.

### respond_to

| Function | Share |
| :-- | --: |
| `memcmp` | 8.7% |
| `method_lookup::core_class_of_instance_defines` | 6.8% |
| `Class::find_method` | 5.8% |
| `Class::find_method_with_owner` | 3.8% |
| `method_tables::is_native_kernel_method` | 3.1% |

`respond_to?` is answered without a call frame, so its calls are not among
the counted paths. The functions sampled most are method lookups by name,
and `memcmp` compares the names.

Since this profile, a class's method cache keeps what `respond_to?` answered
its instances, keyed by the Symbol's id, until a method table, a marking, or
a mixin chain changes. A call site that has reached the native `respond_to?`
reads the kept answer before any other dispatch.

### 30k_variables

| Function | Share |
| :-- | --: |
| `mach_absolute_time`, from `pass_checkpoint` | 15.6% |
| `execute_instruction` | 15.3% |
| `run_unit_flow` | 9.0% |
| `Scope::assign_frame_local` | 5.7% |
| `assign_by_place` | 4.1% |

Each statement here is one assignment, and `pass_checkpoint` reads the clock
every 64 statements to see whether the thread's time slice is up. With
statements this short, the clock reads take 15.6% of the samples.

### What the rows share

- The C API's string buffers: `carry_changes_in`, comparing every buffer
  handed to C with its string at each return to C, and the `memcmp`,
  `to_object`, and `held_string` it calls take 95% of liquid-c's samples and
  about 40% of erubi-rails'.
- Heap allocation: the allocator takes 10% or more of the samples in 11 of
  the 15 rows, and up to 39.8% in railsbench.
- The pure Ruby StringScanner: `ascii_only?` in tinygql and graphql, and 23
  allocations per scan in ruby-json.
- Work done for a feature the run does not use: railsbench writes the running
  frame for a profiler that never starts, and 30k_variables reads the clock
  for a thread switch with one thread running.
