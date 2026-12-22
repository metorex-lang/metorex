# Instruction format and dispatch

## Decision

- Metorex runs a register machine. A unit's registers are its locals
  followed by its temporaries, and they are the frame's part of the value
  stack segment that `docs/engine/frames-and-calls.md` describes. A call's
  arguments are written to the caller's highest registers, which become the
  callee's first registers, so arguments are still passed in place.
- Each instruction is 4 bytes: an opcode byte and either three 8-bit
  operands or one 8-bit and one 16-bit operand. In Rust each instruction is
  a variant of an enum with `u8` and `u16` fields, which is 4 bytes with no
  packing done by hand.
- An operand of an arithmetic or comparison instruction below 128 names a
  register, and one at 128 or above names the unit's constant at the
  operand less 128. Other operands name registers or, as the 16-bit operand,
  a constant, a jump target, or an entry in a side table.
- A method call names its call site with the 16-bit operand: an entry in
  the unit's side table holding the method name, the argument count, the
  keyword names, the block's unit, and the inline cache. A source position
  for each instruction is kept in a side table as well.
- An operand that does not fit, a register past 255, a constant past 127 in
  arithmetic or past 65,535 elsewhere, or a jump target past 65,535, is
  given by an `Extend` instruction before it, whose operands supply the
  high bits, as CPython's `EXTENDED_ARG` does.
- Dispatch is a `match` on the instruction in one loop.

## Rust has no guaranteed tail call

A threaded interpreter in C or with LLVM's `musttail` ends each
instruction's handler with a jump to the next one. In Rust that is the
`become` expression, the `explicit_tail_calls` feature, which is unstable
in rustc 1.96.0 (tracking issue #112788). Without it, a handler per
instruction is a function called from a loop, the function pointers column
below, and it is 1.11 to 1.41 times the time of `match`, which rustc
compiles to one jump table.

## The prototype

`prototypes/values/src/dispatch.rs` runs the six kernels of
`docs/engine/value-representation.md` over the 8-byte tagged value in five
forms:

- **Stack, byte stream**: an opcode byte followed by its operand bytes, a
  wide operand big-endian, as `src/bytecode` lays out instructions now.
- **Stack**: the same instructions, 4 bytes each.
- **Register**: register instructions, 4 bytes each, with each literal
  loaded into a register where it is used.
- **Register, constant operands**: the decision above.
- **Register, function pointers**: the register instructions decoded once
  into a function pointer and operands each, 16 bytes, and run by calling
  the pointer.

Each loop is compiled as a compiler without an optimizer would compile it:
`i += 1` is a load of `i`, a load of `1`, an add, and a store on the stack
machine, and one add on the register machine with constant operands.

```sh
cargo run --release --manifest-path prototypes/values/Cargo.toml
```

Recorded on 2026-10-15 on arm64, with rustc
1.96.0. Each time is the fastest of five runs.

| Kernel | Stack, byte stream | Stack | Register | Register, constant operands | Register, function pointers | Stack ÷ register, constant operands |
| :-- | --: | --: | --: | --: | --: | --: |
| fib | 52.9 ms | 53.5 ms | 55.0 ms | 48.9 ms | 77.4 ms | 1.09× |
| while_loop | 1014.2 ms | 954.6 ms | 830.8 ms | 709.1 ms | 1037.8 ms | 1.35× |
| getivar | 452.3 ms | 433.5 ms | 359.8 ms | 317.1 ms | 472.1 ms | 1.37× |
| object_new | 515.9 ms | 505.9 ms | 428.9 ms | 397.2 ms | 475.7 ms | 1.27× |
| float_arithmetic | 574.2 ms | 543.0 ms | 521.9 ms | 426.0 ms | 679.7 ms | 1.27× |
| array_sum | 229.6 ms | 221.1 ms | 169.3 ms | 145.8 ms | 234.6 ms | 1.52× |

| Kernel | Stack, instructions run | Register | Register, constant operands |
| :-- | --: | --: | --: |
| fib | 26925369 | 20194027 | 14808954 |
| while_loop | 650000010 | 350000006 | 250000005 |
| getivar | 280000024 | 160000015 | 120000014 |
| object_new | 170000008 | 90000005 | 70000004 |
| float_arithmetic | 300000010 | 200000006 | 120000005 |
| array_sum | 135000021 | 75000014 | 55000012 |

The register machine with constant operands runs 38 to 55% as many
instructions as the stack machine. Each register instruction does more,
reading two operands and writing a third, so the time falls by less: it is
1.09 to 1.52 times faster. Without constant operands, fib is 3% slower on
registers than on the stack, since its literals each take an instruction.

## Alternatives

- **A stack machine**, as YARV and `src/bytecode` are: 1.09 to 1.52 times
  the time of the decision on these kernels.
- **A byte stream** with operands of their own sizes: 0.99 to 1.06 times
  the time of 4-byte instructions on the stack machine, and an instruction
  cannot be read without decoding the ones before it.
- **Register operands only**, with literals loaded by an instruction of
  their own: 1.08 to 1.23 times the time of constant operands.
- **A function pointer per instruction**: 1.11 to 1.41 times the time of
  `match`, as above.

## In Metorex

- `src/bytecode/instruction.rs` defines `Instruction`, the enum of the
  decision, 4 bytes each. `src/bytecode/unit.rs` defines `Unit`: the
  instructions, a source position for each, the statement each starts, the
  spot `error_highlight` points at for an error each raises, and the side
  tables of constants, names, locals, call sites, and rescue handlers.
- `src/bytecode/compiler.rs` compiles a body to a unit: literals of every
  kind, including Arrays, Hashes, Ranges, Regexps, and interpolated
  Strings, `__FILE__`, `__LINE__`, and `__dir__`, locals, instance, class,
  and global variables, constants, `defined?`, every binary and unary
  operator, `&&` and `||`, subscripts, assignment to every kind of target,
  the operator assignments, multiple assignment, block and lambda
  literals, pattern tests, calls with or without a receiver, with any
  arguments, a block, and `&.`, `if`, `unless`, `while`, `until`, `for`,
  `case` written as an expression, flip-flops, `break`, `next`, `redo`,
  `return`, `yield`, `super`, definitions, `begin` with its clauses,
  pattern matching, and `BEGIN`. A body needing more registers than an
  instruction can name is refused with the type name of the node that ran
  out, and raises SystemStackError when it would run.
- A long list does not hold a register per element. A call with more than
  64 arguments gathers them in an argument list, an interpolated String
  with more than 32 holes is joined 32 holes at a time, and Array and Hash
  literals are built 64 elements or pairs at a time. A left-nested chain
  such as `a + b + c` or `a.b.c` computes each left operand or receiver in
  the register its answer goes to. What still needs a register per level is
  nesting to the right, such as `a ** b ** c` or `a + (b + (c))`, which
  runs out past 256 levels, or past 128 for the operators with arithmetic
  and comparison instructions of their own.
- Each `BEGIN` body is compiled ahead of the unit's first statement, in the
  order they were written. `BeginBlockOnce` answers whether the body has
  run before, so a program `-n` or `-p` runs once per line runs it once.
- Code handed over as a String, to `eval`, `instance_eval`, `class_eval`,
  `module_eval`, `Binding#eval`, `RubyVM::InstructionSequence#eval`, or a
  `trace_var` hook, is compiled to a unit each time it runs. A `return` in
  code handed to `eval` leaves the method the `eval` was written in.
- A unit's registers and the index of the instruction it is running are
  locals of the Rust function running it. A fiber, and the fiber each
  thread runs on, has a stack of its own, so a suspend in the middle of a
  unit keeps both, and the resume returns into the instruction that
  suspended.
- A method, class, or module definition, `alias`, `include`, and
  `extend` is a `Define` instruction. What the statement needs evaluated,
  such as the namespace of `class A::B` or the target of `class << target`,
  is compiled into registers first, and `run_definition` makes the
  definition from the statement, since a method's body runs only when it is
  called.
- A class or module body compiles by the rules its statements follow there:
  a bare `private` changes the visibility the next `def` takes, `@name =
  value` sets the class's own instance variable, `attr_*` and `include` call
  a method the program wrote under that name when there is one, and a bare
  name answering a method calls it. Each such statement is compiled into
  `BodyStatement` and the other `Body` instructions, which call
  `class_body_statement` and `module_body_statement`.
- `super` evaluates its arguments before looking for the parent's method,
  as CRuby does, and `CallSuper` calls `super_with`.
- A call without a receiver, `name(arguments)`, decides how it is made
  before its arguments are evaluated, from what the scope binds `name` to
  and what `self` answers: `ResolveCall` calls `resolve_bare_call`, and
  `CallResolved` calls `run_call_route`. In machine code, a `ResolveCall`
  whose call splats no keywords, names no Kernel function auto-invoked
  when named bare, and finds no local of its name in scope, or only the
  `Method` a `def` of that name bound, decides a call on `self` without
  `resolve_bare_call`. In either engine such a call reaches the method
  `self` answers, and raises `NoMethodError` once `remove_method` or
  `undef` has taken it away.
- Arguments with `*`, `**`, or `&` among them are gathered in an argument
  list, `StartArguments` and one instruction per argument, which add to an
  `ArgumentList`.
- `case`/`when` and `case`/`in` test each arm with an instruction that
  calls `match_pattern`, and the arms' bodies and an `in` clause's guard
  compile. The value a `case`/`in` matches is asked for its
  elements once for the whole `case`, and is let go of however the `case` is
  left.
- `defined?`, patterns, and a `when` clause's guard call `eval_defined`,
  `match_pattern`, and guard evaluation. An expression inside them, such
  as a pinned expression or a receiver `defined?` asks about, is compiled
  alone the first time it runs there and kept by its node. So is a
  parameter's default and a statement a class body hands back to
  `execute_statement`.
- Branches and loops are jumps inside the unit. A `break`, `next`, or
  `redo` inside a loop of the unit jumps, after dropping any argument list,
  call route, or `case` scope it leaves open. One outside every loop ends
  the unit with that control flow, which the method, block, or top level
  the unit is the body of takes as Ruby does: a block's `next` answers its value, its `break` returns from
  the call the block was attached to, its `redo` runs it again, and its
  `return` returns from the method the block was written in, or from the
  block when it is a lambda.
- `for` compiles to a call of `each`.
- No temporary register lives from one statement to the next, so the runner
  clears them as each statement starts, and a value only a temporary held
  can be freed.
- An assignment through a setter, `[]=`, or `Ns::Name =` evaluates the
  receiver, subscripts, or namespace into registers, and names them in the
  unit's table of targets. `StoreTarget` and `ReadTarget` turn the entry
  into a prepared target and write or read through it.
- A Hash literal's keys and values are all evaluated before any key's
  `hash` is called, as in CRuby. Each hole of an
  interpolated String is converted to text before the next is evaluated.
- An Array or Hash literal longer than 64 elements or pairs is built 64 at
  a time, `NewArray` or `NewHash` for the first and `AppendArray` or
  `AddToHash` for each after, so its registers stay under 256.
- `VirtualMachine::run_unit`, in `src/vm/bytecode_runner.rs`, dispatches
  each instruction by `match` in one loop over a register file the unit's
  size. Registers are a `Vec` per run for now, not the frame's part of a
  shared value stack.
- An instruction that needs the interpreter calls a function of
  `VirtualMachine`: `operate_on_values` for an operator, `call_evaluated_method`
  for a call, `read_identifier` for a constant or a name the unit does not
  assign, `eval_instance_var_read` for an instance variable,
  `read_global_variable` for a global, and `assign_value` for a write.
- A unit numbers the locals its body assigns and keeps their names. Each
  local is held in the cell the scope holds it in, the same cell a block
  closing over it, `binding`, `local_variables`, `eval`, and
  `Binding#local_variable_get` and `local_variable_set` read and write. The
  first `SetLocal` of a run writes through the scope and keeps the cell in
  the local's slot, and later reads and writes of the run go to the cell.
  Until then `GetLocal` reads the scope by name.
- A method body written with `def` whose instructions read a local only
  by its slot is compiled a second time to hold its locals in registers
  after its temporaries, and a plain call runs that form.
  It has no block literal, `rescue`, `ensure`, pattern, `defined?`, bare
  name the body does not assign, or `super`, and calls none of `binding`,
  `local_variables`, `eval`, `instance_eval`, `class_eval`, `module_eval`,
  `send`, `__send__`, `public_send`, `method`, `public_method`, `callcc`,
  `set_trace_func`, or `trace_var`. `GetLocal` and `SetLocal` compile to
  `Move`, and `Unhoist` to a move of a register onto itself. The call
  writes the positional arguments into their registers. Keywords that
  give every keyword parameter its value are written into the registers
  after them, in the order the method declares its keyword parameters.
  When a keyword parameter takes its default, the keywords are bound in
  the method's frame and read from it. A statement
  start empties only the temporaries. While the body runs, its frame knows
  where the registers are, and taking the frame's scope, as a binding of
  it does, writes them to the frame's locals first. When a trace is on as
  the body ends, the registers are written to the frame, where `binding`
  on the `return` event reads them. `METOREX_DISASM=1` writes the second
  form after the first. A body with no locals is compiled once and is its
  own form holding them.
- When such a body has no `Call`, `ResolveCall`, `ResolveScopedCall`, or
  `CallResolved` and the call passes no keywords or passes them into
  registers, the call does not push
  the method's frame among the environment's entries. The environment
  holds it unpushed and answers `self` and the block from it. Pushing a
  scope or frame, writing a name, setting entries aside, or recording
  where execution stands for a call frame pushes the unpushed frame first.
  A yield, an operator answered by a method written in Ruby, and
  `const_missing` reach it that way. No block takes such a body as its
  home and no `def` runs in it, so its method frame id is not added to
  the live frames or given a definee.
- When every instruction of such a body is a `Move`, a literal load, an
  arithmetic or comparison operator, a jump, a `CoverBranch`, or a
  `Return`, a plain call pushes no running-method, constant-nesting, or
  class-variable entry for it. A method an operator calls reads its own
  entries. `rb_profile_frames` takes the line of such a method's `def`
  from its call-stack entry.
- A body whose other instructions are only `GetConstant`, `FindBlock`,
  or `CallBlock` gets the method's constant nesting but no running-method
  or class-variable entry. A block
  it yields to reads its own entries.
- A body of either of those two kinds sets neither `$~` nor `$_` and
  makes no block, so a plain call leaves the caller's `$~` and `$_` in
  force and pushes no running-code record for it. Its call-stack entry
  keeps the record's line, the number of records below it, and the count
  of native calls running. A trace switched on while the body runs, from
  a block it yields to, inserts the record there, so the `return` event
  names the line it returned from. Until then, a `return` in the body
  marks no record.
- A block literal handed to a method unmade marks the method's body
  frame, and the environment holds it on a stack of its own, which a
  fiber switch takes along. `yield` and `block_given?` read it there,
  the first `yield` leaves the block statement it made in its place, and
  releasing a marked frame pops it.
- A body `define_method` was handed as a block is compiled to hold its
  locals in registers only when its parameters are all its locals, since
  any other local may be one the block closed over. A plain call enters
  it when that form exists, takes no keywords, and runs unpushed with no
  `Define`, `SetConstant`, `FindBlock`, `CallSuper`, or `ExitRedo`. The
  frame holds no block, the call stack entry carries the block's label,
  `block in <main>`, and constants resolve through the modules the block
  was written in.
- A plain call's entry on the call stack holds the method and the class
  it was found on. Its name, `Counter#bump`, and the names `__method__`
  and `__callee__` read are made the first time a backtrace, `caller`, or
  anything else reads them.
- An instruction that starts a statement runs `begin_statement`: the line
  event, signals, a due collection, the thread's turn, and coverage.
- `begin` with its `rescue`, `else`, and `ensure` clauses compiles to
  handlers over ranges of instructions. A rescue handler takes an error a
  `rescue` can catch, puts the exception in its register, keeps the error,
  and jumps to the clauses, each of which asks `rescue_clause_takes` whether
  it takes the exception. When none does, the kept error is raised again. An
  ensure handler takes any error, runs the `ensure` statements, and raises
  the error again. A handler over a rescue body gives an exception raised
  there the handled one as its cause and puts `$!` back. Before a handler's
  target runs, the run closes the argument lists, call routes, scopes, and
  loops opened in its range.
- A `break`, `next`, `redo`, `retry`, or `return` that leaves an `ensure`
  clause's region, or a rescue body, runs that clause's statements, or puts
  `$!` back, on the way out, the innermost first. A `retry` jumps back to
  the start of the `begin` whose rescue body it is in.
- `METOREX_COUNTERS=1` counts each instruction run, by name.
- `METOREX_DISASM=1` writes each unit to standard error as it is compiled,
  one instruction a line under the source line it came from, with what a
  side table operand names. Units of the libraries Metorex carries are left
  out.
