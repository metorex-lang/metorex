# Memory management

## Decision

Objects stay reference counted, and a cycle collector frees the cycles
counting cannot.

- Each heap object counts its references in its header, as each `Rc` does
  now, and is freed when the count reaches zero.
- Every heap object is listed. The cycle collector runs CPython's trial
  deletion over the list: it takes each object's count, subtracts the
  references other listed objects hold to it, and keeps every object left
  above zero and everything those reach. The rest are cycles nothing outside
  them refers to, and they are freed.
- A collection runs once the program has made 2,048 objects, or a
  quarter as many as earlier collections left alive when that is more,
  and when the program calls `GC.start`.
  It looks only at the objects made since the last one, until the objects
  left alive have grown eightfold since a collection last covered them all.

## Why not a tracing collector

A tracing collector frees what it cannot reach from the roots, so it has to
find every root. Metorex's native methods are Rust, and they hold values in
Rust collections a collector cannot see: `Vec<Object>` is written 321 times
in 146 files under `src/`, and 98 more places hold values in a `HashMap` or
an `IndexMap`. Scanning the native stack finds the vector but not what it
points to on the heap, so a collection during a native method would free
values the method still holds. Making every one of those holders visible to
a collector means rewriting the native methods around handles.

Trial deletion needs no roots. A value a Rust `Vec` holds adds one to the
count of the object it refers to, and no listed object accounts for that
one, so the object stays.

## Cycles before the collector

`benchmarks/memory/cycles.rb` makes 200,000 objects that each hold a lambda
referring back to the object, which is how an object that keeps a callback
to itself looks, and keeps none of them. `benchmarks/memory/no_cycles.rb`
makes the same objects with an Integer in place of the lambda. From
`ruby benchmarks/compare.rb --only=cycles,no_cycles` on 2026-10-15:

| Script | CRuby peak memory | Metorex peak memory |
| :-- | --: | --: |
| cycles | 19 MB | 551 MB |
| no_cycles | 19 MB | 49 MB |

## Cycles with the collector

From the same command on 2026-10-17:

| Script | CRuby peak memory | Metorex peak memory |
| :-- | --: | --: |
| cycles | 19 MB | 35 MB |
| no_cycles | 19 MB | 33 MB |

Each `cycles` object and its lambda take about 1.6 KB, since a lambda keeps
its own copy of the file name, the scopes open where it was written, and the
locals it closes over. About 1,500 objects are alive after startup, so the
first collection waits for 2,048 listed objects, which keeps the garbage
between collections under 2 MB. With 4,096 the peak was 40 MB.

## The prototype

`prototypes/values` runs its interpreter over the 8-byte tagged value with
its heap cells managed three ways:

- **Counted**: freed when the count reaches zero, and never when the cells
  form a cycle.
- **Cycle collected**: counted, every cell listed, and trial deletion run
  when the list has doubled.
- **Traced**: nothing counted, every cell listed, and a mark and sweep from
  the interpreter's stack run when the list has doubled. The prototype knows
  every root, which Metorex does not, so this column is what tracing would
  run at if it could.

The `cycles` kernel makes 500,000 objects that each refer to themselves.
Each time is the fastest of five runs, and the cells are the most alive at
once in the last run.

| Kernel | Counted | Counted, cells | Cycle collected | Cycle collected, cells | Collections | Traced | Traced, cells | Collections |
| :-- | --: | --: | --: | --: | --: | --: | --: | --: |
| fib | 52.7 ms | 0 | 50.5 ms | 0 | 0 | 48.8 ms | 0 | 0 |
| getivar | 424.7 ms | 1 | 401.4 ms | 1 | 0 | 256.3 ms | 1 | 0 |
| object_new | 498.9 ms | 2 | 528.2 ms | 2 | 0 | 426.5 ms | 283 | 14327 |
| array_sum | 226.1 ms | 1 | 217.2 ms | 1 | 0 | 134.8 ms | 1 | 0 |
| cycles | 21.2 ms | 500000 | 34.0 ms | 470 | 716 | 20.3 ms | 294 | 716 |

- The cycle collector keeps the `cycles` kernel at a few hundred cells, where
  counting alone keeps every one, at 13 ms more for 500,000 objects.
- Listing every cell costs 6% on `object_new`, which makes and frees 10
  million objects.
- The cycle collected runs take 1.57 times as long as the traced ones on
  `getivar` and 1.61 times on `array_sum`, since tracing copies a value
  without touching its cell. That is the price of keeping what Rust holds
  safe. An instruction that reads a value it does not keep can skip taking a
  reference, which the instruction set decides.

## How each requirement keeps ruby/spec passing

### The C API

CRuby extensions hold `VALUE`s in C locals and C structs without counting
them, and expect what they hold to stay alive. A `VALUE` handed to C is the
value's bits, and the object is pinned: a bit in its header is set and one
reference is added, the first time it is handed over, and the object goes on
a list of pinned objects. A collection unpins every pinned object it cannot
reach from what C holds:

- the native stack, scanned conservatively from where Metorex called into C,
  on each thread and fiber stack that has C frames, which is what keeps
  `RB_GC_GUARD` working
- what each `T_DATA` object's `dmark` function marks
- the addresses given to `rb_gc_register_address` and `rb_global_variable`,
  and the objects given to `rb_gc_register_mark_object`

Unpinning drops the added reference, so an object only C held is freed then.
Handing over an object already pinned tests one bit. `optional/capi/gc_spec.rb`
covers `RB_GC_GUARD`, `rb_gc_register_address`, `rb_global_variable`,
`rb_gc_enable`, and `rb_gc_disable`.

### ObjectSpace

`each_object` walks the list of heap objects, so it reaches every kind of
object, and `count_objects` counts each `T_` kind from the same list. `_id2ref`, which
Ruby 4.0 deprecated, reads a weak table from object ids to objects, filled
when an id is first asked for.

### WeakMap, WeakKeyMap, and WeakRef

A header keeps a weak count beside the strong one, as `Rc` does, and a weak
reference reads the object only while the strong count is above zero.
`ObjectSpace::WeakMap` holds its keys and values through weak references,
keeps each entry by its key's object id, and drops an entry when either is
freed. `WeakKeyMap` holds its keys that way and
drops an entry when its key is freed. `WeakRef` holds a Rust `Weak`. `library/weakref`'s `make_dead_weakref` finds a dead reference on its
first try, since counting frees the object as soon as the last reference
goes.

### Finalizers

A finalizer runs after its object is freed, whether by counting or by a
collection. Defining one adds a weak reference to the object to a list, and
each collection runs the finalizers of the objects on the list that are no
longer alive. A collection runs at the start of a statement or in `GC.start`,
never inside a native method, since a finalizer is Ruby code. The finalizers
of objects still alive when the program ends run at exit, which is what
`core/objectspace/define_finalizer_spec.rb` checks.

### GC

`GC.start` runs a collection. `GC.count` counts collections, and `GC.stat`
reports the objects allocated, freed, and alive from the list. `GC.disable`
stops collections, and counting still frees objects whose count reaches
zero. The specs under `core/gc` check what these methods answer and that
`GC.start` returns nil, which they keep doing.

## In Metorex

- `src/object/live.rs` keeps the list: a weak reference to each String,
  Array, Hash, Set, instance, exception, block, Method, Binding, class, and
  module. An object goes on the list the first time a value is made for it,
  which is when its `Rc` has no weak reference yet.
- `src/object/collector.rs` runs trial deletion. The nodes it counts are the
  listed objects and the parts they share: the cell a pointer value points
  at, which the value's copies share, the locals a block closes over, which
  the methods `define_method` makes from it share with it, and
  each local's cell. Each node reports the references it holds, one per
  reference.
- A node borrowed for writing when the collector reads it is in use, so it
  is kept with everything it reaches. A reference the collector does not
  read only keeps its target alive. It does not read a class's constants,
  methods, or class variables, an instance's singleton methods, or a
  binding's frame, so a cycle through one of those stays.
- When the list has doubled, and holds at least 2,048 objects, the next
  statement to start runs a collection.
  `GC.start` runs one at once.
- An object handed to C is pinned in `src/vm/capi/values.rs`. Metorex
  does not scan the native stack: while a call into C has not returned on
  any thread or fiber stack, a collection unpins nothing, which keeps what
  C locals hold, `RB_GC_GUARD`'s among them. Otherwise it unpins every
  object that no registered address, `rb_gc_register_mark_object` object,
  `dmark` function of a reached Data object, or table the C API keeps for
  an object names. It runs again until nothing more is unpinned, then frees
  the Data objects nothing reaches.

## Where the memory goes

With `METOREX_MEMORY_REPORT` set to anything but `0` or nothing, Metorex
writes a report to standard error at exit, from `src/vm/memory_report.rs`.

- Each heap block carries a 16-byte header naming what allocated it: the
  syntax tree (lexing, parsing, and reading a library's tree from the
  binary), compiled units, the JIT compiling, or everything else. The header
  also says whether startup allocated it, which is loading the core library
  and the libraries a default start loads, or the program did.
- Every 256 KB allocated, the allocator reads the resident set size. When
  it is the largest yet, it keeps the bytes of the heap blocks in use on
  each row, and measures what else is resident: malloc's resident pages that
  hold no block in use, the JIT's machine code, the pages that map files,
  and the stack. On macOS malloc's pages are the resident pages of the
  regions it tagged, and on Linux they are glibc's arenas and the blocks it
  mapped on their own.
- When that resident set is a tenth more than at the last walk, the next
  object listed starts a walk of the list. It adds up each object's size
  and the capacities of what it holds, by class.

The headers take memory of their own, so a run with the report peaks
higher: `ruby-json` peaked at 333 MB without it and 414 MB with it.

The core library and the libraries a default start loads are held in the
binary as they were parsed when it was built, with each method, block,
class, and module body encoded after the statements around it. A body is
decoded the first time something reads it, so a method that never runs
keeps no syntax tree and leaves its bytes in the binary unread. The bodies
of methods are written after the bodies that run as a library loads, so a
start reads 255 KB of the 1.8 MB. The libraries' sources sit in a section of
the binary of their own, apart from the table of their names a `require`
reads.

The macOS linker places the functions an empty start runs at the front of
the binary, as `build/startup.order` lists them, and the standard library's
after them. `scripts/startup_order.rb` writes the file from a build with
coverage counters. The names in it hold hashes of the compiler's version and
the package's, so the script is run again after either changes, and a
release build warns until it is.

A method definition and a class fit the malloc size classes of 320 and 512
bytes, which tests check, with the parts few classes are given kept in a
box made when one is first written. The fields most methods leave unset, the
parameters past the plain positional ones and what an alias,
`define_method`, `Method#to_proc`, or a C extension records, are kept in two
boxes made when one of them is first written. An instance and its cell fit
the 80-byte size class, with its singleton class, its singleton methods and
the lists of the variables it hides or shows kept in a box made when one is
first written. A String fits the 80-byte size class too, with its encoding
named by its place in a table of names and its flags in one byte. A class's
method cache is keyed by names every class's cache shares, records the
method state once for the whole cache, and counts the walks a name took in
its own entry. A block holds the cells it closes over in a list of shared
names and cells, and shares what it was written as and where with the other
blocks its literal made in the same place. The methods defined with one body
share what it compiles to. A Hash keeps a key of up to 15 bytes in the entry
itself, and a Symbol key's slot is made once, which every Hash keyed by it
shares.

A program's syntax tree stays alive as long as its methods do, since each
method keeps its body. A position is 16 bytes, a token 56, an expression 88,
and a statement 120, which tests check. The expression variants larger than
a method call keep their rarer lists in boxes, and the larger statement
variants keep their expressions in boxes. A list of statements grows by half
its length from one, where a `Vec` of elements that size starts with room
for four, so a body of one statement holds one. A compiled unit gives back
the room its tables grew into once it is compiled, by moving each into a
block of its own length, since macOS keeps a block where it is, at more
than the size asked for, when `realloc` asks for less. A unit records an error spot for each run of
instructions that share one, with the names the spots hold kept once in the
unit, and each instruction's position in 12 bytes, with the prelude flag in
the offset's top bit. A Symbol's name is kept once in the table of ids,
which a lookup reads without copying the name. The main script's methods,
and those of a library carried as source, such as Rex, are encoded as the
parser reads each one, the way the libraries held parsed in the binary are.
A method's body and a class or module body are decoded only to compile or
run them and their trees are freed after, so an encoded body keeps no tree.
A body records its statement count and whether the program rather than the
prelude wrote its first statement, which the calls that ask answer without
decoding it. The encoded bytes last the whole run, which is why only code
read once, the main script and a carried library, is kept this way. The parser reads the
main script's tokens from the lexer as it reaches them, in chunks of 4,096,
and frees the chunks before the top-level statement it is reading, so the
900,013 tokens of `30k_ifelse` are never held at once. The main script is
checked against prism before the VM starts. During the check prism's
blocks come from mapped chunks that are unmapped when it ends, where
blocks freed one by one left 62 MB of `30k_ifelse` resident in pages the
rest of the run did not reuse. A parameter is 56 bytes, with its default
value in a box, and a parameter list starts with room for one.

The reports on macOS, of 2026-10-25 for `empty` and 2026-10-24 for the
rest, with the ruby-bench rows run for one warmup iteration and two more,
and `rex_suite` run with `metorex spec`, in MB. Where a row has two numbers,
the first is startup's and the second the program's.

| Row | Peak resident | Syntax tree | Compiled units | JIT compiling | Other heap blocks | Headers | malloc's other pages | Machine code | Files | Stack | Accounted for |
| :-- | --: | --: | --: | --: | --: | --: | --: | --: | --: | --: | --: |
| empty | 19.7 | 0.7, 0.0 | 1.1, 0.0 | 0.0 | 4.2, 0.0 | 1.0 | 3.0 | 0.0 | 8.5 | 0.2 | 94% |
| rex_suite | 279.1 | 0.6, 13.1 | 1.0, 14.5 | 0.7 | 7.9, 117.5 | 23.4 | 85.9 | 0.4 | 12.2 | 0.4 | 99% |
| 30k_ifelse | 631.6 | 0.6, 297.7 | 1.0, 67.6 | 9.5 | 7.7, 130.7 | 38.6 | 59.8 | 5.8 | 10.9 | 0.4 | 100% |
| ruby-json | 413.9 | 0.6, 2.6 | 1.0, 2.5 | 0.0 | 5.1, 216.7 | 51.1 | 121.8 | 0.0 | 11.0 | 0.2 | 100% |

The objects the last walk found:

| Row | Objects' bytes | Largest classes |
| :-- | --: | :-- |
| empty | 0.6 | 445 classes and modules, 0.4 MB, and 724 Strings, 0.1 MB |
| rex_suite | 44.7 | 37,244 Strings, 12.2 MB, 12,847 Hashes, 9.8 MB, and 12,907 Procs, 5.3 MB |
| 30k_ifelse | 19.3 | 30,200 method definitions, 18.4 MB |
| ruby-json | 1.8 | 2,343 Strings, 0.8 MB |

- In `empty` the binary's pages and the system libraries' are 8.5 MB, the
  largest part. Most of them are the code a start runs. Without the report
  `empty` peaks at 19.4 MB, where CRuby 4.0.7 peaks at 19.8 MB.
- In `30k_ifelse` the program's syntax tree is 297.7 MB, and it stays after
  its units are compiled.
- In `ruby-json` 216.7 MB of the program's heap blocks are in neither the
  syntax tree nor the compiled units, and the objects alive hold 1.8 MB of
  them.
- In the three rows that run a program, malloc keeps 60 to 122 MB resident
  in pages that hold no block in use.

### The 10 rows with the highest peak against CRuby

The reports of 2026-12-07 on arm64 macOS, with Metorex built with rustc
1.99.1, for the 10 rows whose peak is the largest multiple of CRuby's. Each
row ran as `benchmarks/compare.rb` runs it, from the ruby-bench directory
with the benchmark's bundle, for one warmup iteration and two more:

```
cd benchmarks/ruby-bench
WARMUP_ITRS=1 MIN_BENCH_ITRS=2 MIN_BENCH_TIME=0 RUBOCOP_TARGET_RUBY_VERSION=2.7 \
  BUNDLE_GEMFILE=benchmarks/graphql/Gemfile \
  BUNDLE_PATH=../../target/benchmark_bundles BUNDLE_FROZEN=true \
  METOREX_MEMORY_REPORT=1 ../../target/release/metorex benchmarks/graphql/benchmark.rb
```

The CRuby column is the README's CRuby peak, and the README's Metorex peak
is the one without the report. In MB, with startup's number first where a
row has two:

| Row | CRuby peak | Metorex peak in the README | Peak resident | Syntax tree | Compiled units | JIT compiling | Other heap blocks | Headers | malloc's other pages | Machine code | Files | Stack | Accounted for |
| :-- | --: | --: | --: | --: | --: | --: | --: | --: | --: | --: | --: | --: | --: |
| graphql-native | 35 | 1033 | 1121.8 | 0.4, 4.7 | 0.9, 3.8 | 0.1 | 30.9, 495.8 | 120.3 | 450.2 | 0.1 | 13.1 | 0.5 | 100% |
| hexapdf | 507 | 4967 | 3478.5 | 0.4, 7.2 | 0.9, 7.0 | 0.8 | 10.8, 157.2 | 36.1 | 3270.8 | 0.8 | 12.9 | 0.6 | 101% |
| activerecord | 73 | 489 | 573.0 | 0.4, 23.2 | 0.9, 11.9 | 1.0 | 15.8, 302.4 | 75.8 | 123.1 | 0.8 | 15.1 | 0.8 | 100% |
| liquid-c | 45 | 183 | 234.7 | 0.4, 4.8 | 0.9, 5.3 | 0.4 | 6.6, 155.4 | 20.1 | 24.4 | 0.5 | 13.9 | 0.7 | 100% |
| sequel | 41 | 159 | 192.4 | 0.4, 8.8 | 0.9, 6.2 | 0.5 | 7.7, 91.8 | 27.7 | 31.5 | 0.5 | 14.3 | 0.5 | 99% |
| shipit | 153 | 601 | 725.2 | 0.4, 60.0 | 0.9, 34.2 | 3.5 | 13.4, 377.6 | 78.6 | 129.6 | 3.0 | 19.6 | 1.8 | 100% |
| graphql | 35 | 103 | 119.1 | 0.4, 4.7 | 0.9, 4.2 | 0.1 | 5.7, 57.5 | 14.7 | 15.7 | 0.4 | 12.9 | 0.5 | 99% |
| railsbench | 136 | 352 | 417.3 | 0.4, 50.2 | 0.9, 22.9 | 2.2 | 8.2, 205.8 | 49.4 | 55.1 | 1.9 | 17.3 | 1.4 | 100% |
| rubocop | 87 | 224 | 226.9 | 0.4, 37.0 | 0.9, 20.0 | 1.6 | 5.3, 88.1 | 24.7 | 24.0 | 6.8 | 15.4 | 1.4 | 99% |
| lobsters | 347 | 754 | 882.3 | 0.4, 81.3 | 0.9, 35.5 | 3.9 | 13.9, 442.6 | 96.5 | 182.0 | 3.3 | 18.5 | 1.7 | 100% |

The objects the last walk found:

| Row | Objects' bytes | Largest classes |
| :-- | --: | :-- |
| graphql-native | 491.5 | 759,600 `GraphQL::Language::Nodes::Field`, 249.2 MB, 899,749 Strings, 106.2 MB, and 861,793 Arrays, 75.4 MB |
| hexapdf | 138.2 | 280,399 Arrays, 44.1 MB, 133,727 `HexaPDF::Layout::TextFragment`, 31.6 MB, and 133,522 `HexaPDF::Layout::TextLayouter::Box`, 31.6 MB |
| activerecord | 275.7 | 327,560 Hashes, 89.7 MB, 410,848 Strings, 55.2 MB, and 62,000 `Comment`, 27.9 MB |
| liquid-c | 70.3 | 203,195 Strings, 54.8 MB, 25,926 Hashes, 7.0 MB, and 24,587 Arrays, 2.4 MB |
| sequel | 61.7 | 287,347 Strings, 34.3 MB, 55,723 Arrays, 9.4 MB, and 11,367 Hashes, 8.3 MB |
| shipit | 226.0 | 158,112 Hashes, 105.3 MB, 74,176 `TZInfo::TimezoneTransition`, 17.5 MB, and 118,559 Strings, 17.5 MB |
| graphql | 44.4 | 71,137 `GraphQL::Language::Nodes::Field`, 23.3 MB, 90,542 Strings, 10.9 MB, and 22,043 Arrays, 2.7 MB |
| railsbench | 111.7 | 108,379 Hashes, 41.8 MB, 125,747 Strings, 20.4 MB, and 74,176 `TZInfo::TimezoneTransition`, 17.5 MB |
| rubocop | 19.7 | 6,608 Hashes, 4.2 MB, 26,190 Strings, 3.7 MB, and 19,172 Arrays, 3.7 MB |
| lobsters | 295.1 | 219,500 Hashes, 136.9 MB, 279,705 Strings, 44.8 MB, and 129,204 Arrays, 26.3 MB |

- In hexapdf, malloc keeps 3,270.8 MB resident in pages that hold no block
  in use, 94% of the peak. The heap blocks in use are 220.4 MB, headers
  included.
- In graphql-native, the program's heap blocks outside the syntax tree and
  the compiled units are 495.8 MB, and malloc's other pages are 450.2 MB.
  The objects alive hold 491.5 MB, half of it in 759,600
  `GraphQL::Language::Nodes::Field` objects, where graphql keeps 71,137.
- In activerecord, shipit, railsbench, and lobsters, Hashes hold the most
  bytes of any class, 41.8 to 136.9 MB.
- shipit and railsbench each keep 74,176 `TZInfo::TimezoneTransition`
  objects, 17.5 MB.
- In the Rails rows and rubocop, the program's syntax tree and compiled
  units are 35 to 117 MB together.
- The report's headers are 9% to 14% of each row's peak, apart from
  hexapdf's 1%.

## Threads

Counts are not atomic, as `Rc`'s are not now. Metorex runs Ruby threads and
fibers on stacks it switches between, with `corosensei`, on one operating
system thread. The operating system threads it starts run a C function
handed to `rb_thread_call_without_gvl` and the blocking work in
`src/vm/fibers/waiting.rs`. The first touches no Ruby object, as the GVL's
rule for C extensions requires, and the second is a closure Rust only lets
cross to another thread when it holds nothing reference counted. So no two
threads change a count at once.
