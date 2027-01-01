// Virtual machine core structure for the Metorex AST interpreter.
//
// This module defines the runtime scaffolding (struct, constructor, getters,
// call-stack helpers). The execution loop and expression evaluator live in
// sibling modules:
//   - vm/loading.rs:  file loading, `require`, `execute_file`
//   - vm/program.rs:  `execute_program`, `evaluate_arguments`, `evaluate_expression`
//   - vm/eval/*:      per-variant expression evaluation helpers + dispatch
// Operator/statement/method-call helpers live in their own existing modules.

use crate::object::{OptionView, View};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use super::init::*;
use super::{CallFrame, GlobalRegistry, Heap};

use crate::builtin_classes::BuiltinClasses;
use crate::environment::Environment;
use crate::object::Object;

/// Core virtual machine responsible for executing Metorex programs.
/// The frame top-level code runs in, so a block written there is told apart
/// from one whose home frame was never recorded.
pub(crate) const TOP_LEVEL_FRAME: u64 = 0;

/// A method known by the file, line, and column it was defined at, and its
/// name.
pub(crate) type MethodDefinitionKey = (Option<(String, usize, usize)>, String);

/// The `$LOAD_PATH` entries, the working directory when one of them is
/// relative, and the directories they name with every symlink followed.
pub(crate) type CanonicalLoadPath = (
    Vec<String>,
    Option<std::path::PathBuf>,
    Vec<std::path::PathBuf>,
);

/// Entries kept by method frame. Frames run nested, so the one asked for
/// is almost always the last one entered, which is where a search starts.
pub(crate) struct FrameEntries<V> {
    entries: Vec<(u64, V)>,
}

impl<V> Default for FrameEntries<V> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<V> FrameEntries<V> {
    fn position(&self, frame: u64) -> Option<usize> {
        self.entries.iter().rposition(|(held, _)| *held == frame)
    }

    /// Keep `value` for `frame`, answering what it replaced.
    pub(crate) fn insert(&mut self, frame: u64, value: V) -> Option<V> {
        match self.position(frame) {
            Some(at) => Some(std::mem::replace(&mut self.entries[at].1, value)),
            None => {
                self.entries.push((frame, value));
                None
            }
        }
    }

    /// Keep `value` for `frame`, a frame entered just now, which holds no
    /// entry yet.
    pub(crate) fn insert_new(&mut self, frame: u64, value: V) {
        debug_assert!(self.position(frame).is_none(), "a new frame's entry");
        self.entries.push((frame, value));
    }

    pub(crate) fn get(&self, frame: &u64) -> Option<&V> {
        self.position(*frame).map(|at| &self.entries[at].1)
    }

    pub(crate) fn remove(&mut self, frame: &u64) -> Option<V> {
        self.position(*frame).map(|at| self.entries.remove(at).1)
    }
}

/// Where a `def` written in a running method's body installs.
#[derive(Clone)]
pub(crate) enum Definee {
    /// The class or module the method was defined in.
    Class(Rc<crate::class::Class>),
    /// The singleton class of the object `instance_exec` is running a block
    /// against, made when a `def` first needs it.
    SingletonOf(Object),
}

/// A method whose body is running, as a bare `super` and a block's
/// lookups read it.
#[derive(Clone)]
pub(crate) struct RunningMethod {
    pub(crate) method: Rc<crate::object::Method>,
    /// The arguments as given, which a bare `super` hands on for a method
    /// with a parameter that takes its argument apart, and empty otherwise.
    pub(crate) arguments: Vec<Object>,
    /// The frame the body runs under once it has started, which tells a
    /// block's own method apart from the methods running it.
    pub(crate) frame: Option<u64>,
    /// The module the method was defined in. A `super` starts its walk
    /// from here, which is the only way to place a method defined in an
    /// anonymous module.
    pub(crate) owner: Option<Rc<crate::class::Class>>,
}

impl VirtualMachine {
    /// The module the innermost running method was defined in.
    pub(crate) fn running_owner(&self) -> Option<Rc<crate::class::Class>> {
        self.running_methods
            .last()
            .and_then(|running| running.owner.clone())
    }
}

/// A native method or function running, which a backtrace lists between
/// the frames of the Ruby code around it. `depth` is how many frames the
/// call stack held when it was called.
#[derive(Clone)]
pub(crate) struct NativeFrame {
    pub(crate) receiver: Option<Object>,
    pub(crate) name: Rc<str>,
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) file: Option<Rc<str>>,
    pub(crate) depth: usize,
}

pub struct VirtualMachine {
    pub(crate) environment: Environment,
    /// `main`, the object a program runs against at the top level.
    pub(crate) main_object: Object,
    /// `Object`, the class `main` and `Object.new` instances are made from.
    pub(crate) object_class: Rc<Class>,
    pub(crate) call_stack: Vec<CallFrame>,
    /// The native methods and functions running, innermost last.
    pub(crate) native_frames: Vec<NativeFrame>,
    /// The names native frames have been recorded under, shared so that
    /// recording one copies no name.
    pub(crate) native_frame_names: crate::fast_hash::NameSet<Rc<str>>,
    /// For each name the interpreter sends without a call site of its own,
    /// as C code calling into Ruby does, the methods instances reached.
    pub(crate) send_caches:
        crate::fast_hash::NameMap<String, Rc<crate::bytecode::call_cache::CallCache>>,
    /// Classes found to hold no Struct members, by address, with the method
    /// state they were found under. The weak reference keeps the address
    /// from naming another class.
    pub(crate) classes_without_members:
        crate::fast_hash::AddressMap<usize, (std::rc::Weak<crate::class::Class>, u64)>,
    /// What `lookup_method` found for a class receiver, by the class's
    /// address and the name, under the method state the entries were found
    /// under.
    pub(crate) class_receiver_lookups: RefCell<crate::vm::method_lookup::ClassReceiverLookups>,
    /// The statement lists running, innermost last, each with the statement
    /// it is on, which a continuation called after its `callcc` returned
    /// runs again from.
    pub(crate) statement_marks: Vec<crate::vm::native_functions::StatementMark>,
    pub(crate) next_statement_serial: u64,
    /// The value `callcc` answers when the statement it was written in runs
    /// again, keyed by the list and the statement.
    pub(crate) continuation_resumes: std::collections::HashMap<(u64, usize), Object>,
    /// For each class body running, the method frame a `return` in it goes
    /// back to when the body is a block, as `class_eval` runs one.
    pub(crate) body_block_homes: Vec<Option<Option<u64>>>,
    pub(crate) globals: GlobalRegistry,
    /// The second names globals have been given, each pointing at the one
    /// it stands for. `alias $ERROR_INFO $!` records one here.
    pub(crate) global_aliases: std::collections::HashMap<String, String>,
    /// The globals a C extension defined, read and written through the
    /// functions it gave.
    pub(crate) hooked_globals: std::collections::HashMap<String, crate::vm::capi::HookedGlobal>,
    pub(crate) heap: Rc<RefCell<Heap>>,
    pub(crate) builtins: BuiltinClasses,
    pub(crate) current_file: Option<PathBuf>,

    /// The measurement `Coverage` is running, when one is on.
    pub(crate) coverage: Option<crate::vm::coverage::CoverageRun>,

    /// A line already counted by a statement loop that runs some statements
    /// itself and hands the rest to `execute_statement`, so the one it hands
    /// over is not counted twice.
    pub(crate) coverage_skip_line: Option<usize>,
    /// The class and module bodies running as compiled units, the
    /// innermost last, which their instructions define on.
    pub(crate) body_contexts: Vec<crate::vm::units::BodyContext>,

    /// The last match and the last line read that each suspended fiber left
    /// behind, which it sees again when it is resumed.
    pub(crate) fiber_last_match_and_line: HashMap<usize, (Object, Object)>,
    /// The exception each suspended fiber is handling, with its backtrace,
    /// which `$!` and `$@` read while that fiber runs.
    pub(crate) fiber_errors: HashMap<usize, (Object, Object)>,
    /// The file each suspended fiber was running code from, which `__FILE__`
    /// and backtraces read again when it is resumed.
    pub(crate) fiber_source_files: HashMap<usize, Option<Rc<str>>>,

    /// Where a number variable too big to name a capture has already been
    /// reported, so each place in the source says so once.
    pub(crate) reported_big_number_variables: std::collections::HashSet<(String, u32, u32)>,
    /// The tracepoints switched on, in the order they were. Empty almost
    /// always, which is what keeps the check on each statement cheap.
    pub(crate) tracepoints: Vec<Object>,
    /// Where the method and block bodies running now were written, innermost
    /// last. Each entry holds the places its code was written within, which
    /// is what a trace aimed at one method or block checks an event against.
    pub(crate) running_code: Vec<crate::vm::tracepoint::RunningCode>,
    /// How many native methods are running inside the innermost Ruby body,
    /// whose own calls are Ruby's C code and fire no `c_call` events.
    pub(crate) native_calls_running: u32,
    /// Whether the call a program's instructions made, while a tracepoint
    /// is on, has yet to reach the method it names, which fires `c_call`
    /// when that method is one Ruby writes in C.
    pub(crate) program_call_pending: bool,
    /// Whether the bare name being read was written ahead of the first
    /// assignment to the local of that name, so a method of that name
    /// answers it even once the local holds a value.
    pub(crate) reading_before_assignment: bool,
    /// The name of a traced native call whose `c_call` fired but which the
    /// receiver's own native methods did not answer, so the methods every
    /// object answers fire its `c_return`.
    pub(crate) unanswered_native_call: Option<String>,
    /// The file a library metorex carries is read from while it loads, which
    /// is where a method it defines says it was written.
    pub(crate) loading_embedded_library: Option<String>,
    /// Where a constant or a `class` written in a block run as a class body
    /// lands, paired with the depth of `def_scope_stack` it applies at. Ruby
    /// keeps such a block's constants in the scope the block was written in,
    /// None being the top level, while `def` still defines on the class.
    pub(crate) constant_homes: Vec<(usize, Option<Rc<crate::class::Class>>)>,
    /// The line a `:line` event was last fired for, so one statement does not
    /// fire twice and a multi-line expression fires once.
    pub(crate) traced_line: Option<(String, usize)>,
    /// Whether a tracepoint handler is running. Ruby does not call a handler
    /// from inside its own.
    pub(crate) tracing: bool,
    /// The id the next object to be asked for one takes.
    pub(crate) next_object_id: u64,
    /// The id each object asked for one was given, by its address, with a
    /// weak hold on it that keeps the address from going to another object.
    pub(crate) object_ids:
        crate::fast_hash::AddressMap<usize, (super::object_ids::HeldWeakly, u64)>,
    /// How many ids the table holds before it next drops those of objects
    /// that are gone.
    pub(crate) object_ids_prune_at: usize,
    /// Pairs of hashes a comparison is part-way through, so a hash holding
    /// itself is answered by the structure around it rather than followed
    /// forever.
    pub(crate) hash_comparisons: Vec<(usize, usize)>,
    /// Collections a hash walk is part-way through, and whether the walk
    /// reached one of them again. Ruby answers a collection that holds itself
    /// from its length alone, so the whole walk collapses once that happens.
    pub(crate) hash_walk: Vec<usize>,
    pub(crate) hash_walk_looped: bool,
    /// Every fiber the program has made, named by its place here. A `Fiber`
    /// object carries that number rather than the coroutine itself.
    pub(crate) fibers: Vec<crate::vm::fibers::FiberState>,
    /// The fibers holding the interpreter, innermost last. A fiber suspends
    /// through the handle the innermost frame carries.
    pub(crate) fiber_frames: Vec<crate::vm::fibers::FiberFrame>,
    /// For each fiber whose stack is running a chain of fibers, the fiber the
    /// chain was entered at and how. A fiber that ran out after being reached
    /// by a transfer goes back along the resumes these record.
    pub(crate) fiber_chains: std::collections::HashMap<usize, (usize, crate::vm::fibers::Handoff)>,
    /// The fiber the program starts on, which every other one is resumed
    /// from. It is made the first time something asks for it.
    pub(crate) root_fiber: Option<Object>,
    /// The names the fiber a program starts on keeps for itself.
    pub(crate) root_storage: Option<Object>,
    /// The main script's canonical path paired with the path it was named by,
    /// which is what `__FILE__` reports while it is the file running.
    pub(crate) script_path: Option<(PathBuf, PathBuf)>,
    /// Blocks registered by `at_exit`, run in reverse order once the program
    /// is over. One registered while they run goes to the end, so it runs
    /// right after the handler that registered it.
    pub(crate) at_exit_handlers: Vec<Object>,
    /// The places a `BEGIN` block was written, so one reached again while a
    /// program reads its input line by line runs only the first time.
    pub(crate) opened_blocks: std::collections::HashSet<(String, u32, u32)>,
    /// How many frames under the top one a report writes out, or -1 when it
    /// writes every one of them. `--backtrace-limit` settles it.
    pub(crate) backtrace_limit: i64,
    /// Where a class variable written inside `instance_exec` or
    /// `instance_eval` belongs: the class or module the block was written in,
    /// rather than the object it runs against.
    pub(crate) class_var_home: Vec<Rc<crate::class::Class>>,

    /// The class or module a class variable belongs to, one entry per method
    /// body or block body being run. A block written where no class or
    /// module is open records None, which is what makes `@@x` there a read
    /// from the top level.
    pub(crate) class_var_cref_stack: Vec<Option<Rc<crate::class::Class>>>,
    /// The frozen strings `dedup` and `-@` share, keyed by the text and the
    /// encoding it is written in. Two equal strings deduplicate to one object.
    pub(crate) deduped_strings: HashMap<(String, String), Rc<crate::object::StringValue>>,
    /// The frozen copies a hash made of the String keys it was handed, by
    /// text and encoding, shared by every hash given an equal key. They are
    /// held weakly, so a key no hash keeps any more is let go.
    pub(crate) hash_key_strings:
        HashMap<(String, String), std::rc::Weak<crate::object::StringValue>>,
    /// The size of `hash_key_strings` past which it is next swept of the
    /// copies let go.
    pub(crate) hash_key_strings_sweep_at: usize,
    /// How many times the program has built an instance of each class, which
    /// is what the object space reports in place of walking a heap.
    pub(crate) allocation_counts: HashMap<usize, i64>,
    /// The listeners and connections a program holds open.
    pub(crate) open_sockets: crate::vm::native_methods::OpenSockets,
    /// The file descriptors an IO object of this program stands over.
    pub(crate) open_streams: crate::vm::native_methods::OpenStreams,
    /// The file whose code is running right now, which differs from
    /// `current_file` inside a method defined in another file.
    pub(crate) current_source_file: Option<Rc<str>>,
    /// The bare names handed to `method_missing`, with the depth of the
    /// call stack each was handed over at. A `super` from that
    /// `method_missing` raises NameError for one of these, as MRI does for a
    /// name written without a receiver or arguments.
    pub(crate) bare_names_missing: Vec<(String, usize)>,
    /// The names a call refused for their visibility handed to
    /// `method_missing`, with the depth of the call stack each was handed
    /// over at and the visibility that refused it, which a `super` from that
    /// `method_missing` names in its NoMethodError.
    pub(crate) refused_names_missing: Vec<(String, usize, &'static str)>,
    /// The file names `eval` was handed for the code it ran, which name
    /// code that has no file of its own to read back.
    pub(crate) eval_named_files: std::collections::HashSet<String>,
    /// The encoding the source running now is written in, which is what
    /// `__ENCODING__` answers. A file names it in a magic comment, and an
    /// eval takes it from the string it was handed.
    pub(crate) current_source_encoding: Option<String>,
    /// The encoding each loaded file names in its magic comment, against the
    /// spelling the file was named by. A method's body is written in the file
    /// it was defined in, whatever file is calling it.
    pub(crate) file_encodings: crate::fast_hash::NameMap<String, String>,
    /// The code an `eval` or `class_eval` ran lately under each file name it
    /// was given, with the line it was counted from, which is what a
    /// backtrace location in that code is read back against.
    pub(crate) evaluated_sources: crate::fast_hash::NameMap<String, (Rc<str>, i64)>,
    /// The files code was entered in lately, each shared, with the encoding
    /// `file_encodings` names for it.
    pub(crate) entered_files: Vec<(Rc<str>, Option<String>)>,
    /// The spelling each loaded file was named by, against the path its
    /// symlinks resolve to. `__FILE__` and a backtrace name the spelling,
    /// while everything that loads or dedups works from the resolved path.
    pub(crate) reported_files: std::collections::HashMap<std::path::PathBuf, std::path::PathBuf>,
    /// The limits `Timeout.timeout` has open, innermost last: when each one
    /// runs out, and what to raise when it does. A sleep that would run past
    /// the nearest one ends the block instead.
    pub(crate) timeout_limits: Vec<(std::time::Instant, Object, Object)>,
    /// The limits each thread has open while another thread has the turn,
    /// by the fiber the thread's body runs on.
    pub(crate) thread_timeout_limits: HashMap<usize, Vec<(std::time::Instant, Object, Object)>>,
    /// Every object sent to another Ractor with `move: true`, held so its
    /// address names it alone, and those addresses.
    pub(crate) moved_objects: (Vec<Object>, std::collections::HashSet<usize>),
    /// The scheduler each thread was given, by the thread's address.
    pub(crate) thread_schedulers: HashMap<usize, Object>,
    /// The fibers schedulers hold until a Mutex, Queue or Thread lets them
    /// go, by that object's address, each with the scheduler holding it.
    pub(crate) scheduler_waiting: HashMap<usize, Vec<(Object, Object, Object)>>,
    /// Whether the methods every object has are about to answer for a
    /// body-less method stub standing in for a native one. A method bound
    /// explicitly reaches its native body even on an object whose class
    /// answers nothing of Kernel's. Only that one call reads it.
    pub(crate) answering_for_a_stub: bool,
    /// Whether the native method about to be reached is called through an
    /// alias of it, which reaches it even where the program has since
    /// written a method of the same name. The dispatcher it reaches takes
    /// the flag down, so a call nested inside it is dispatched as usual.
    pub(crate) through_native_alias: bool,
    /// Set while `clone` makes its copy, so the copy has the original's
    /// singleton class before `initialize_copy` runs on it, as Ruby's does.
    pub(crate) clone_copies_singleton: bool,
    /// The instance of a Hash subclass whose backing hash a native Hash
    /// method is working on, with that hash, so a default proc it runs is
    /// handed the instance rather than the hash behind it.
    pub(crate) hash_subclass_holder: Option<(Rc<RefCell<crate::object::HashEntries>>, Object)>,
    /// The method invocation a block written right now would return from.
    /// A `return` inside a block unwinds to the method that created the
    /// block, so the block records this id and the unwinding stops at the
    /// invocation that matches.
    pub(crate) current_method_frame: Option<u64>,
    /// The Sets a walk is running over, by address. A mutation while one is
    /// open is what Ruby reports as a modification during iteration.
    pub(crate) iterating_sets: Vec<usize>,
    /// The invocations that have not returned yet. A `return` from a block
    /// whose home invocation is gone has nowhere to go, which is what makes
    /// it a LocalJumpError.
    pub(crate) live_frames: Vec<u64>,
    /// The id the next method invocation takes.
    pub(crate) next_method_frame: u64,
    pub(crate) loaded_files: HashSet<PathBuf>,
    /// Depth counter that tracks whether we're inside a const-access
    /// autoload trigger. While >0, `effective_autoload` skips moving the
    /// cleared name to `unrealized_autoloads` — that bookkeeping only
    /// applies to the direct-require path.
    pub(crate) autoload_const_access_depth: u32,
    /// Stack of currently-executing Thread instances. The top of the stack
    /// is what `Thread.current` returns; pushed at the start of a
    /// `Thread.new { }` block's deferred execution (`.value`/`.join`) and
    /// popped on exit. When empty, `Thread.current` returns Nil.
    pub(crate) thread_current_stack: Vec<Object>,
    /// Threads created via `Thread.new` whose block hasn't been run yet
    /// (no `.value`/`.join` call). When `Queue#pop` is invoked on an
    /// empty queue, we drain this list and run their blocks — a
    /// coroutine-style hack so a `Queue.pop` that "waits" for another
    /// thread's `Queue.push` actually gets unblocked under our
    /// synchronous Thread model. Threads remove themselves on first
    /// `.value`/`.join` (whichever runs first).
    pub(crate) pending_threads: Vec<Object>,
    /// Whether the waiting threads are already being given a turn, so a
    /// thread that waits inside its own turn does not start the round again.
    pub(crate) stepping_threads: bool,
    /// The fibers a thread's own body runs on. A thread's body is its root
    /// fiber rather than one the program made, so the names it keeps under
    /// `Thread#[]` are the thread's own.
    pub(crate) thread_body_fibers: Vec<usize>,
    /// Whether the fiber that just handed control back did so because it is
    /// waiting on something rather than because it yielded a value. Waiting
    /// inside a fiber holds up the whole thread, so whoever resumed it waits
    /// too and resumes it again afterwards.
    pub(crate) blocking_in_fiber: bool,
    /// How many locks the thread running now has taken since it was last
    /// given a turn. A thread that takes enough of them hands the turn over,
    /// so one looping on a lock still lets the others run.
    pub(crate) locks_this_turn: usize,
    /// When the running thread took the turn. A thread that has held it for
    /// a time slice hands it over, so one that never waits on anything still
    /// lets the others run.
    pub(crate) turn_started: std::time::Instant,
    /// How many statements have run, which a round of turns in which every
    /// thread waits leaves unchanged.
    pub(crate) statements_run: u64,
    /// How many rounds of turns in a row ran no statement, which sets how
    /// long the pause after the next such round lasts.
    pub(crate) idle_rounds: u32,
    /// The descriptors the threads waiting this round named, which end the
    /// pause after it once one is ready.
    pub(crate) idle_descriptors: Vec<libc::pollfd>,
    /// The earliest time a wait named this round runs out.
    pub(crate) idle_deadline: Option<std::time::Instant>,
    /// What `canonical_load_path` last answered, with the `$LOAD_PATH`
    /// entries and the working directory it was answered for.
    pub(crate) canonical_load_path: Option<CanonicalLoadPath>,
    /// What a thread that asked for its exceptions to take the program down
    /// died of, waiting to be raised where the program next waits.
    pub(crate) thread_abort: Option<Object>,
    /// The mutexes locked and not yet seen unlocked, so the locks a thread
    /// still holds can be let go when the thread ends.
    pub(crate) taken_mutexes: Vec<std::rc::Weak<std::cell::RefCell<crate::object::Instance>>>,
    /// Stack of canonical paths whose body is *currently executing* via
    /// `execute_file`. The path joins this stack on entry (after the
    /// `$"` mark goes in) and leaves on exit. Distinct from `$"` because
    /// `$"` is added eagerly before the body runs to short-circuit
    /// recursive requires; this stack tells autoload "the constant
    /// hasn't been defined yet because the file is mid-execution, don't
    /// re-load."
    /// How far the lines of the source running now are shifted from the ones
    /// the lexer counted, which is what lets code counted from a line of its
    /// own report the numbers it was given.
    pub(crate) source_line_shift: i64,
    /// The files being loaded right now, each with the thread loading it, so
    /// a thread that asks for a file another is part-way through waits for it.
    pub(crate) loading_paths: Vec<(String, Object)>,
    /// The libraries held in the binary that are running now, by the file
    /// each names itself.
    pub(crate) embedded_libraries_loading: Vec<String>,
    /// Whether `-n` or `-p` wraps the program in a loop over its input,
    /// which gives Kernel `chop`, `chomp`, `sub` and `gsub` of its own.
    pub(crate) reads_lines: bool,
    /// Autoloads currently being loaded, with the thread that initiated
    /// the load. Stored as `(class, name, loading_thread)` triples.
    /// `effective_autoload` consults this list to differentiate the
    /// "loading thread" view (sees the autoload as cleared) from the
    /// "other thread" view (sees the autoload as still active).
    pub(crate) autoload_loading: Vec<(Rc<crate::class::Class>, String, Object)>,
    /// The autoloads whose file loaded or raised without defining the name,
    /// which stay registered though `$"` lists the file, as Ruby keeps them.
    pub(crate) autoloads_failed: Vec<(Rc<crate::class::Class>, String)>,
    /// The autoloads `remove_const` dropped while their file was loading,
    /// which a failed load leaves dropped.
    pub(crate) autoloads_removed_while_loading: Vec<(Rc<crate::class::Class>, String)>,
    /// Trailing block passed to the current call (e.g., `foo() do |x| ... end`).
    /// Set before invoke_method/invoke_callable; taken at method body entry.
    pub(crate) pending_block: Option<Object>,
    /// Whether `pending_block` arrived as `&expr` rather than as a literal
    /// block. `Kernel#lambda` rejects a non-lambda proc passed that way.
    pub(crate) pending_block_from_ampersand: bool,
    /// The cache of the call being dispatched, which keeps the method the
    /// dispatch reaches when nothing but the receiver's class decided it.
    pub(crate) recording_call_cache: Option<Rc<crate::bytecode::call_cache::CallCache>>,
    /// The running flags of the blocks attached to the calls now in
    /// progress, innermost last. Each is cleared when its call returns.
    pub(crate) attached_block_flags: Vec<Rc<crate::object::BlockFlags>>,
    /// Whether a method defined in top-level code is public, which a bare
    /// `public` or `private` there sets. Each file starts private.
    pub(crate) toplevel_public: bool,
    /// The method frame the running file's top level runs in, which is
    /// the frame of whatever loaded it.
    pub(crate) toplevel_frame: Option<u64>,
    /// For each method invocation running, keyed by its frame, the class or
    /// module the method was defined in and the depth of the def scope
    /// stack when it started. A `def` written in the method's body installs
    /// there, unless a class body opened since is deeper.
    pub(crate) method_definees: FrameEntries<(usize, Definee)>,
    /// For a frame `instance_exec` gave a receiver to, how many frames were
    /// borrowed when it did, so the receiver stands while no file has been
    /// loaded since.
    pub(crate) exec_definee_borrows: crate::fast_hash::NameMap<u64, usize>,
    /// Whether Rex's native fast paths run, which `config.fast_paths` sets.
    pub(crate) fast_paths_enabled: bool,
    /// Whether a library metorex carries is listed in `$LOADED_FEATURES` as
    /// it loads, which the libraries loaded at startup are not.
    pub(crate) lists_carried_features: bool,
    /// By method name, the methods Rex's fast paths stand in for, as Rex
    /// defined them.
    pub(crate) fast_path_originals: HashMap<String, Vec<Rc<crate::object::Method>>>,
    /// By class and method name, the method state a guard was last checked
    /// under and whether the class answered with a recorded method.
    pub(crate) fast_path_checks: HashMap<(usize, String), (u64, bool)>,
    /// The class-level methods Rex's fast paths stand in for: the owner,
    /// the name, and the method as Rex defined it.
    pub(crate) fast_path_class_originals:
        Vec<(Rc<crate::class::Class>, String, Rc<crate::object::Method>)>,
    /// The method state the class-level methods were last checked under,
    /// and whether each was still Rex's own.
    pub(crate) fast_path_class_check: Option<(u64, bool)>,
    /// The matchers Rex matches natively: the kind, the matcher class, and
    /// the names of its methods the native match stands in for.
    pub(crate) fast_matchers: Vec<(String, Rc<crate::class::Class>, Vec<Object>)>,
    /// Frames running code their method did not write: a file's top level,
    /// which runs in the frame of the method that loaded it, and a block
    /// `instance_exec` or `class_exec` runs. A `def` there is written in no
    /// method.
    pub(crate) borrowed_frames: Vec<Option<u64>>,
    /// The methods already warned about being passed a block they never
    /// use, known by where each was defined and its name, which warn once
    /// each.
    pub(crate) unused_block_methods: HashSet<MethodDefinitionKey>,
    /// For each block body now running, innermost last, the flag saying
    /// whether its call is still running. None for a lambda, where `break`
    /// ends the lambda itself.
    pub(crate) running_block_breaks: Vec<Option<Rc<crate::object::BlockFlags>>>,
    /// The object a `&` handed over as the block, where it was already a
    /// callable. `Proc.new(&callable)` answers that same callable.
    pub(crate) pending_block_source: Option<Object>,
    /// The Mersenne Twister `Kernel#rand` draws from, which is the generator
    /// Ruby's own numbers come from, so a seed gives the same sequence here.
    pub(crate) random_words: Vec<u32>,
    /// How far through the words the generator has read.
    pub(crate) random_at: usize,
    /// The seed `srand` last installed, which it answers on the next call.
    pub(crate) random_seed: Object,
    /// True while a FrozenError message is being built. Inspecting the object
    /// can itself try to modify it, and the nested error must not recurse.
    pub(crate) rendering_frozen_error: bool,
    /// The method frame a block opened right now belongs to, while a block
    /// body is running. A block written inside another belongs to the method
    /// the outer one was written in, not to whatever method is running it.
    pub(crate) lexical_home_frame: Option<Option<u64>>,
    /// What the last block written closed over, which a block written in
    /// the same scopes after it shares, whichever literal it is.
    pub(crate) closure_here: crate::vm::block_reuse::ClosureCache,
    /// A block literal set aside by the `MakeBlock` just run for the
    /// `Call` after it.
    pub(crate) literal_on_call: Option<crate::vm::unmade_block::LiteralOnCall>,
    /// The block literal a call hands the method it enters unmade, until
    /// the method's frame takes it.
    pub(crate) handed_literal: Option<crate::vm::unmade_block::UnmadeBlock>,
    /// What making a block where a call was made sets aside of the stacks.
    pub(crate) set_aside: crate::vm::unmade_block::SetAside,
    /// The scope the main script's own top level runs in. TOPLEVEL_BINDING
    /// stands over it, so the locals it names are whatever that scope holds
    /// when it is asked.
    pub(crate) main_script_scope: Option<Rc<std::cell::RefCell<crate::scope::Scope>>>,
    /// The value a `case` is matching, with what it answered when it was
    /// asked for its elements. One `case` asks its own subject once, and
    /// every clause in it reads that; a value nested inside a pattern is
    /// asked on its own.
    pub(crate) deconstructed_values: Vec<(Object, Option<Vec<Object>>)>,
    /// Why the pattern being tried failed, which a `case` holding a single
    /// `in` clause names in the error it raises. The first failure recorded
    /// is the innermost one, which is the one Ruby reports.
    pub(crate) pattern_failure: Option<crate::vm::pattern_matching::PatternFailure>,
    /// How many `when` arms are matching, which word no failure.
    pub(crate) unworded_pattern_failures: usize,
    /// The receiver a Kernel function was written with, which `Kernel.eval`
    /// and `obj.send(:eval, ...)` run the code against in place of the self
    /// in force where the call was made.
    pub(crate) kernel_function_receiver: Option<Object>,
    /// How many lambda bodies are running, so a `return` carried out of an
    /// eval can tell whether a lambda is there to return from.
    pub(crate) lambda_body_depth: usize,
    /// Whether the program asked for the place each object was made to be
    /// recorded, which `objspace/trace` and `trace_object_allocations` do.
    pub(crate) tracing_allocations: bool,
    /// The emitters Psych::Emitter objects write through, by number.
    pub(crate) yaml_emitters: HashMap<usize, crate::yaml::Emitter>,
    /// The TLS connections OpenSSL::SSL::SSLSocket objects run through, by
    /// number.
    pub(crate) tls_connections: HashMap<usize, crate::tls::Connection>,
    pub(crate) next_tls_connection: usize,
    /// The `$~` and `$_` of each method frame a call has set aside while
    /// the method it called runs, by the frame they belong to.
    pub(crate) parked_last_matches: Vec<(Option<u64>, Object, Object)>,
    /// The `$~` and `$_` of method frames that have returned, which the
    /// blocks written in them still read and set when they run.
    pub(crate) ended_frame_matches: crate::fast_hash::NameMap<u64, (Object, Object)>,
    /// The returned frames whose `$~` and `$_` are the ones in force, while
    /// a block written in each runs.
    pub(crate) ended_frames_in_force: Vec<u64>,
    /// The pairs of structs being compared, by address, so a struct that
    /// reaches itself through its members compares equal to its match.
    pub(crate) structs_being_compared: Vec<(usize, usize)>,
    /// The encoding of the String whose native method is running, which a
    /// match it records gives the pieces it cuts out.
    pub(crate) match_subject_encoding: Option<&'static str>,
    /// The frozen String the last recorded match was made in, which the
    /// next match in the same text shares rather than copying the text again.
    pub(crate) last_match_subject: Option<crate::vm::native_methods::regexp_methods::MatchSubject>,
    /// The text the last recorded match was made in, read into its
    /// characters.
    pub(crate) last_match_reading: Option<(Rc<str>, Rc<crate::regexp::ReadSubject>)>,
    /// The text a `gsub` or `scan` is walking, which each match it records
    /// is made in, so the two above can hold this buffer and know it again
    /// by where it lies.
    pub(crate) match_walk_text: Option<Rc<str>>,
    pub(crate) next_yaml_emitter: usize,
    /// How many `trace_object_allocations_start` calls are still open.
    pub(crate) allocation_tracing_depth: usize,
    /// Where each object made while tracing was on was made, by address.
    pub(crate) allocation_sites:
        HashMap<usize, (WeakTarget, crate::vm::allocation_sites::AllocationSite)>,
    /// Whether `--debug-frozen-string-literal` was written, which has every
    /// string literal remember where it was written so a refused change can
    /// name the place.
    pub(crate) debug_frozen_string_literal: bool,
    /// Collections frozen by `freeze`, keyed by the address they live at.
    /// An Array, Hash, or Set has nowhere of its own to record the flag. The
    /// value keeps the collection alive, so its address cannot be recycled by
    /// a later one and read back as frozen.
    pub(crate) frozen_collections: crate::fast_hash::AddressMap<usize, Object>,

    /// Patterns built by `Regexp.new`, which a program may still change. A
    /// pattern written as a literal is frozen where it stands. Each entry
    /// holds its pattern weakly, so a literal made later at the same address
    /// is not read as the built one that was freed.
    pub(crate) built_patterns: HashMap<usize, std::rc::Weak<String>>,
    /// The sets `compare_by_identity` was called on, against the address each
    /// one lives at. A Set has nowhere of its own to record the flag, and the
    /// value keeps the set alive so a later one cannot take its address and
    /// read back as comparing by identity.
    pub(crate) identity_sets: HashMap<usize, Object>,
    /// The strings `pack` wrote a pointer to, against the pointer it wrote.
    /// `unpack` with 'P' or 'p' reads a string back out of here, which is how
    /// a packed pointer keeps naming what it was given.
    pub(crate) packed_pointers: HashMap<u64, Object>,
    /// The ranges `dup` made, which are not frozen the way a range a program
    /// wrote is. The mark a range carries names it here, and the value keeps
    /// that mark alive so a later one cannot take its address.
    pub(crate) thawed_ranges: HashMap<usize, Rc<()>>,
    /// The mark each range written with literal ends carries, against where
    /// it was written. Ruby builds such a range once, so every run of the
    /// line answers the same object.
    pub(crate) written_ranges: HashMap<(String, u32, u32), Rc<()>>,
    /// Where the `require` or `load` now running was written, which is what a
    /// warning raised at the top of the loaded file names as its caller.
    pub(crate) load_call_site: Option<(String, crate::lexer::Position)>,
    /// The encoding of the source string each `Regexp.new` pattern was built
    /// from, recorded against the pattern's address since a Regexp carries
    /// its source as plain text.
    /// Each entry holds the pattern weakly, so a pattern built later at the
    /// same address is not read as the one that was freed.
    pub(crate) pattern_encodings: HashMap<usize, (std::rc::Weak<String>, String)>,
    /// The encodings C set on patterns with `rb_enc_associate`, which a
    /// pattern reports whatever it holds.
    pub(crate) forced_pattern_encodings: HashMap<usize, (std::rc::Weak<String>, String)>,
    /// The instance variables set on an Array, Hash, or Set. A collection has
    /// nowhere of its own to keep them, so the VM records them against the
    /// address it lives at.
    pub(crate) collection_variables: HashMap<usize, HashMap<String, Object>>,
    /// The objects `collection_variables` holds variables for, kept so that
    /// none is freed and its address given to a new object, which would then
    /// read as carrying the old one's variables.
    pub(crate) collection_variable_owners: HashMap<usize, Object>,
    /// Handlers `Signal.trap` installed, keyed by signal name without its
    /// `SIG` prefix. A String value names a built-in disposition; anything
    /// else is a callable `Process.kill` runs in place of raising.
    pub(crate) signal_handlers: HashMap<String, Object>,
    /// How many `Signal.trap` handlers are running, one inside another.
    /// A Mutex refuses to be locked from one.
    pub(crate) trap_handlers_running: usize,
    /// Whether this process was forked from a thread other than the main
    /// one. That thread is the only one the child has, so it waits in place
    /// rather than handing the turn to threads that are not there.
    pub(crate) alone_after_fork: bool,
    /// Whether this process is a child `fork` made. On macOS a forked child
    /// may not wait on the libdispatch semaphore a thread park waits on.
    pub(crate) forked_child: bool,
    /// The main script as the command line named it, which `$0` may later
    /// be changed away from.
    pub(crate) script_as_given: Option<String>,
    /// Whether the report being written is the one for an exception nothing
    /// rescued, which names the script where the exception names no place.
    pub(crate) reporting_uncaught: bool,
    /// The thread that called `fork` in a process forked from a thread other
    /// than the main one, which is the child's main thread.
    pub(crate) thread_that_forked: Option<Object>,
    /// Signals a thread other than the main one sent this process, waiting
    /// for the main thread to run their handlers.
    pub(crate) signals_for_main_thread: Vec<i32>,
    /// Hooks `trace_var` registered, keyed by global name without its `$`.
    /// Each runs with the new value whenever that global is assigned.
    pub(crate) traced_globals: HashMap<String, Vec<Object>>,
    /// Names the environment already held once the builtins were seeded.
    /// `local_variables` reports the names a program bound, not these.
    pub(crate) seeded_global_names: crate::fast_hash::NameSet<String>,
    /// Depth of nested wrapped `load(path, true)` calls. While >0, top-level
    /// `include` is suppressed (Ruby wraps the loaded scope in an anonymous
    /// module so includes don't pollute Object).
    pub(crate) load_wrap_depth: u32,
    /// The module a wrapped `load` runs its file inside, which its constants
    /// and top-level methods land on instead of Object.
    pub(crate) load_wrap_module: Option<Rc<crate::class::Class>>,
    /// Depth of user-defined method bodies we're currently inside (lexical
    /// nesting). Reset to 0 when executing a file top-level via load/require.
    pub(crate) user_def_nesting: u32,
    /// Stack of refinement scopes. Each scope holds a list of activated
    /// refinement modules (from `using`) with the snapshot of refined classes
    /// at activation time. Pushed on file load / eval; popped on exit.
    pub(crate) refinement_scopes: Vec<Vec<RefinementEntry>>,
    /// Emptied lists of refinement scopes, one of which a method call takes
    /// for its body, so a call at any depth allocates none of its own.
    pub(crate) spare_refinement_scopes: Vec<Vec<Vec<RefinementEntry>>>,
    /// Emptied register lists, which a unit run takes rather than
    /// allocating one.
    pub(crate) spare_registers: Vec<Vec<Object>>,
    /// Emptied run states, kept for the next units run to fill again rather
    /// than allocate.
    pub(crate) spare_run_states: Vec<crate::vm::bytecode_runner::RunState>,
    /// Emptied argument lists a block was handed and bound one to one,
    /// kept for the next block call to fill rather than allocate.
    pub(crate) spare_block_arguments: Vec<Vec<Object>>,
    /// `frames_file` for code that names no source file, made for the
    /// current file and dropped when the current file or its reported
    /// spelling changes.
    pub(crate) frames_path_held: Option<Rc<str>>,
    /// Stack of lexically enclosing class/module definitions. Used to route
    /// nested `class`/`module` declarations to the enclosing scope (so
    /// `module Foo; class Bar; end; end` defines `Foo::Bar`, not `::Bar`).
    /// Pushed on entering a `class`/`module` body; popped on exit. Does NOT
    /// track method call receivers — only lexical nesting.
    pub(crate) def_scope_stack: Vec<Rc<crate::class::Class>>,
    /// The patterns written with `o`, kept under the site each was written
    /// at so the same one is answered every time that line is reached.
    pub(crate) patterns_built_once: std::collections::HashMap<String, Object>,
    /// Whether the flip-flop written at each place is on. A range written
    /// where a condition goes holds its own state between turns.
    pub(crate) flip_flops: std::collections::HashMap<(String, usize, usize, usize), bool>,
    /// How long a match of each pattern written with a limit of its own may
    /// take. A pattern written with `timeout: nil` is held here as None,
    /// which says it takes as long as it takes whatever the class names.
    pub(crate) pattern_timeouts: std::collections::HashMap<String, Option<std::time::Duration>>,
    /// The binding of the method body that just finished, which a trace
    /// reading `binding` off a `return` event is handed. Captured before the
    /// body's scope is popped, since the locals are gone after that.
    pub(crate) traced_binding: Option<Object>,
    /// Lazily-populated singleton classes for value-kind receivers that
    /// have no per-object storage (Nil / true / false / Int / Float /
    /// Symbol / String). Keyed by the receiver's kind and address so every
    /// lookup for the same receiver returns the same Class instance.
    pub(crate) primitive_singleton_classes: crate::fast_hash::NameMap<
        crate::vm::eval::singleton_class_expr::SingletonKey,
        Rc<crate::class::Class>,
    >,
    /// The kinds of key `primitive_singleton_classes` holds one of, a bit
    /// for each, which spares the lookup for a value of any other kind.
    pub(crate) primitive_singleton_kinds: u16,
    /// The methods whose bodies are running, innermost last.
    pub(crate) running_methods: Vec<RunningMethod>,
    /// What each WeakRef handle points at, indexed by the handle.
    pub(crate) weak_references: Vec<WeakTarget>,
    /// The WeakRef handles let go of, which the next ones made reuse.
    pub(crate) weak_references_released: Vec<usize>,
    /// Each object a finalizer was defined for, without keeping it alive,
    /// and the id its finalizers are filed under.
    pub(crate) finalized_objects: Vec<(WeakTarget, Object)>,
    /// The libraries metorex carries that have run, each named by where its
    /// text sits, so a second name for one does not run it again.
    pub(crate) embedded_sources_run: std::collections::HashSet<usize>,
    /// The lexical nesting captured by each method currently on the call
    /// stack, so `Module.nesting` inside a body reports the definition site.
    pub(crate) method_nesting_stack: Vec<crate::object::Nesting>,
    /// The nesting the last `def` captured, which the next one shares when
    /// it is written among the same modules.
    pub(crate) last_def_nesting: std::cell::RefCell<crate::object::Nesting>,
    /// The depths of `method_nesting_stack` whose entry belongs to a block
    /// written at the top level, where an empty nesting means no module is
    /// open rather than that none was recorded.
    pub(crate) top_level_block_depths: Vec<usize>,
    /// Tags of the `catch` blocks currently running, innermost last. `throw`
    /// consults them so a tag nothing is catching raises rather than unwinding
    /// past the whole program.
    pub(crate) catch_tags: Vec<crate::object::Object>,
    /// Depth of autoload-driven re-runs of an already-required file. A
    /// constant assignment during one is repeating work Ruby would not have
    /// repeated, so its "already initialized" warning is an artifact.
    pub(crate) autoload_reload_depth: usize,
    /// Hash literals already reported for a duplicated key, by source file and
    /// position. Ruby names a duplicate once for the literal as written, so a
    /// literal inside a loop is reported the once.
    pub(crate) reported_duplicate_keys: std::collections::HashSet<(String, usize, usize)>,
}

/// A single activated refinement: the refinement module and the set of target
/// class names that were refined by it at activation time. The set is shared
/// by every scope and method that holds the entry.
#[derive(Debug, Clone)]
pub struct RefinementEntry {
    pub module: Rc<crate::class::Class>,
    pub classes: Rc<std::collections::HashSet<String>>,
    /// Whether the refinements define each method name asked about, kept
    /// while the method state stays where it was.
    pub defines: Rc<RefCell<RefinedNames>>,
}

/// What `RefinementEntry::defines` holds: the method state the answers were
/// found under and the answer for each name.
#[derive(Debug, Default)]
pub struct RefinedNames {
    state: u64,
    answers: crate::fast_hash::NameMap<String, bool>,
    defines_an_operator: Option<bool>,
}

impl RefinementEntry {
    /// Whether a refinement this entry holds defines `method_name` for any
    /// class.
    fn defines(&self, method_name: &str) -> bool {
        let mut held = self.current_answers();
        if let Some(answer) = held.answers.get(method_name) {
            return *answer;
        }
        let answer = self.finds(method_name);
        held.answers.insert(method_name.to_string(), answer);
        answer
    }

    /// Whether a refinement this entry holds defines one of the operators
    /// the arithmetic and comparison instructions apply.
    fn defines_an_operator(&self) -> bool {
        let mut held = self.current_answers();
        *held.defines_an_operator.get_or_insert_with(|| {
            crate::vm::specialized::OPERATOR_NAMES
                .iter()
                .any(|name| self.finds(name))
        })
    }

    /// The answers kept, emptied first when the method state has moved on
    /// since they were found.
    fn current_answers(&self) -> std::cell::RefMut<'_, RefinedNames> {
        let state = crate::class::method_state();
        let mut held = self.defines.borrow_mut();
        if held.state != state {
            *held = RefinedNames {
                state,
                ..RefinedNames::default()
            };
        }
        held
    }

    /// Whether a refinement this entry holds answers `method_name`.
    fn finds(&self, method_name: &str) -> bool {
        self.classes.iter().any(|target_key| {
            matches!(
                self.module.get_class_var(target_key).view(),
                Some(View::Class(holder) | View::Module(holder))
                    if holder.find_method(method_name).is_some()
            )
        })
    }
}

impl VirtualMachine {
    /// Construct a new virtual machine instance with all built-ins registered.
    pub fn new() -> Self {
        let _starting = crate::vm::memory_report::starting();
        crate::vm::eval::literals::note_starting_directory();
        let mut environment = Environment::new();
        let builtins = BuiltinClasses::new();

        initialize_builtin_methods(&builtins);

        let mut globals = GlobalRegistry::new();
        register_builtin_classes(&mut globals, &builtins);
        register_builtin_modules(&mut globals, &builtins);
        // After the singletons, which create the canonical Object that every
        // exception class descends from.
        let (object_class, main_object) = register_singletons(&mut globals);
        register_exception_classes(&mut globals);
        register_special_globals(&mut globals);
        register_native_functions(&mut globals);

        seed_environment_with_globals(&mut environment, &globals);
        let seeded_global_names = environment.current_scope_vars().into_keys().collect();

        let mut vm = Self {
            // `$-0` is `$/` under the flag's name, and so on for the others
            // the command line spells with a dash.
            hooked_globals: std::collections::HashMap::new(),
            global_aliases: [
                ("-0", "/"),
                ("-v", "VERBOSE"),
                ("-w", "VERBOSE"),
                ("-d", "DEBUG"),
                ("-I", ":"),
                // `$>` is where a program writes without naming a stream,
                // which is `$stdout` under another name.
                (">", "stdout"),
                // An assignment to `$0` renames the program for both.
                ("PROGRAM_NAME", "0"),
            ]
            .into_iter()
            .map(|(alias, original)| (alias.to_string(), original.to_string()))
            .collect(),
            environment,
            main_object,
            object_class,
            call_stack: Vec::new(),
            native_frames: Vec::new(),
            native_frame_names: Default::default(),
            send_caches: Default::default(),
            classes_without_members: Default::default(),
            class_receiver_lookups: Default::default(),
            statement_marks: Vec::new(),
            next_statement_serial: 0,
            continuation_resumes: std::collections::HashMap::new(),
            body_block_homes: Vec::new(),
            globals,
            heap: Rc::new(RefCell::new(Heap::default())),
            builtins,
            current_file: None,
            coverage: None,
            coverage_skip_line: None,
            body_contexts: Vec::new(),
            fiber_last_match_and_line: HashMap::new(),
            fiber_errors: HashMap::new(),
            fiber_source_files: HashMap::new(),
            reported_big_number_variables: std::collections::HashSet::new(),
            tracepoints: Vec::new(),
            running_code: Vec::new(),
            native_calls_running: 0,
            program_call_pending: false,
            reading_before_assignment: false,
            unanswered_native_call: None,
            loading_embedded_library: None,
            constant_homes: Vec::new(),
            traced_line: None,
            tracing: false,
            next_object_id: super::object_ids::FIRST_OBJECT_ID,
            object_ids: Default::default(),
            object_ids_prune_at: super::object_ids::FIRST_PRUNE_AT,
            hash_comparisons: Vec::new(),
            hash_walk: Vec::new(),
            hash_walk_looped: false,
            fibers: Vec::new(),
            fiber_frames: Vec::new(),
            fiber_chains: std::collections::HashMap::new(),
            root_fiber: None,
            root_storage: None,
            script_path: None,
            at_exit_handlers: Vec::new(),
            opened_blocks: std::collections::HashSet::new(),
            backtrace_limit: -1,
            class_var_home: Vec::new(),
            class_var_cref_stack: Vec::new(),
            deduped_strings: HashMap::new(),
            hash_key_strings: HashMap::new(),
            hash_key_strings_sweep_at: 1024,
            allocation_counts: HashMap::new(),
            open_sockets: Default::default(),
            open_streams: Default::default(),
            current_source_file: None,
            bare_names_missing: Vec::new(),
            refused_names_missing: Vec::new(),
            eval_named_files: Default::default(),
            current_source_encoding: None,
            file_encodings: Default::default(),
            evaluated_sources: Default::default(),
            entered_files: Vec::new(),
            reported_files: std::collections::HashMap::new(),
            timeout_limits: Vec::new(),
            thread_timeout_limits: HashMap::new(),
            moved_objects: (Vec::new(), std::collections::HashSet::new()),
            thread_schedulers: HashMap::new(),
            scheduler_waiting: HashMap::new(),
            answering_for_a_stub: false,
            through_native_alias: false,
            clone_copies_singleton: false,
            hash_subclass_holder: None,
            current_method_frame: Some(TOP_LEVEL_FRAME),
            iterating_sets: Vec::new(),
            live_frames: vec![TOP_LEVEL_FRAME],
            next_method_frame: TOP_LEVEL_FRAME + 1,
            loaded_files: HashSet::new(),
            autoload_const_access_depth: 0,
            thread_current_stack: Vec::new(),
            pending_threads: Vec::new(),
            stepping_threads: false,
            thread_body_fibers: Vec::new(),
            blocking_in_fiber: false,
            locks_this_turn: 0,
            turn_started: std::time::Instant::now(),
            statements_run: 0,
            idle_rounds: 0,
            idle_descriptors: Vec::new(),
            idle_deadline: None,
            canonical_load_path: None,
            thread_abort: None,
            taken_mutexes: Vec::new(),
            source_line_shift: 0,
            loading_paths: Vec::new(),
            embedded_libraries_loading: Vec::new(),
            reads_lines: false,
            autoload_loading: Vec::new(),
            autoloads_failed: Vec::new(),
            autoloads_removed_while_loading: Vec::new(),
            pending_block: None,
            pending_block_from_ampersand: false,
            recording_call_cache: None,
            attached_block_flags: Vec::new(),
            toplevel_public: false,
            toplevel_frame: Some(TOP_LEVEL_FRAME),
            method_definees: Default::default(),
            exec_definee_borrows: Default::default(),
            fast_paths_enabled: true,
            lists_carried_features: true,
            fast_path_originals: HashMap::new(),
            fast_path_checks: HashMap::new(),
            fast_path_class_originals: Vec::new(),
            fast_path_class_check: None,
            fast_matchers: Vec::new(),
            borrowed_frames: Vec::new(),
            unused_block_methods: HashSet::new(),
            running_block_breaks: Vec::new(),
            pending_block_source: None,
            random_words: Vec::new(),
            random_at: 0,
            random_seed: Object::Int(seed_from_clock() as i64),
            rendering_frozen_error: false,
            lexical_home_frame: None,
            closure_here: Default::default(),
            literal_on_call: None,
            handed_literal: None,
            set_aside: Default::default(),
            main_script_scope: None,
            deconstructed_values: Vec::new(),
            pattern_failure: None,
            unworded_pattern_failures: 0,
            kernel_function_receiver: None,
            lambda_body_depth: 0,
            tracing_allocations: false,
            yaml_emitters: HashMap::new(),
            tls_connections: HashMap::new(),
            next_tls_connection: 0,
            parked_last_matches: Vec::new(),
            ended_frame_matches: Default::default(),
            ended_frames_in_force: Vec::new(),
            structs_being_compared: Vec::new(),
            match_subject_encoding: None,
            last_match_subject: None,
            last_match_reading: None,
            match_walk_text: None,
            next_yaml_emitter: 0,
            allocation_tracing_depth: 0,
            allocation_sites: HashMap::new(),
            debug_frozen_string_literal: false,
            frozen_collections: Default::default(),
            built_patterns: HashMap::new(),
            identity_sets: HashMap::new(),
            packed_pointers: HashMap::new(),
            thawed_ranges: HashMap::new(),
            written_ranges: HashMap::new(),
            load_call_site: None,
            pattern_encodings: HashMap::new(),
            forced_pattern_encodings: HashMap::new(),
            collection_variables: HashMap::new(),
            collection_variable_owners: HashMap::new(),
            // The signals Ruby installs its own handler for read as written
            // for from the start, while every other signal is still the
            // operating system's to answer.
            signal_handlers: HashMap::from([
                ("INT".to_string(), Object::string("DEFAULT".to_string())),
                ("HUP".to_string(), Object::string("DEFAULT".to_string())),
                ("QUIT".to_string(), Object::string("DEFAULT".to_string())),
                ("TERM".to_string(), Object::string("DEFAULT".to_string())),
                ("ALRM".to_string(), Object::string("DEFAULT".to_string())),
                ("USR1".to_string(), Object::string("DEFAULT".to_string())),
                ("USR2".to_string(), Object::string("DEFAULT".to_string())),
                ("CHLD".to_string(), Object::string("DEFAULT".to_string())),
                // A broken pipe is set aside at the start, which is what
                // makes a write to one an error the program hears about
                // rather than the end of it.
                ("PIPE".to_string(), Object::Nil),
            ]),
            signals_for_main_thread: Vec::new(),
            trap_handlers_running: 0,
            alone_after_fork: false,
            forked_child: false,
            script_as_given: None,
            reporting_uncaught: false,
            thread_that_forked: None,
            traced_globals: HashMap::new(),
            seeded_global_names,
            load_wrap_depth: 0,
            load_wrap_module: None,
            user_def_nesting: 0,
            refinement_scopes: vec![Vec::new()],
            spare_refinement_scopes: Vec::new(),
            spare_registers: Vec::new(),
            spare_run_states: Vec::new(),
            spare_block_arguments: Vec::new(),
            frames_path_held: None,
            def_scope_stack: Vec::new(),
            patterns_built_once: std::collections::HashMap::new(),
            flip_flops: std::collections::HashMap::new(),
            pattern_timeouts: std::collections::HashMap::new(),
            traced_binding: None,
            primitive_singleton_classes: Default::default(),
            primitive_singleton_kinds: 0,
            running_methods: Vec::new(),
            weak_references: Vec::new(),
            weak_references_released: Vec::new(),
            finalized_objects: Vec::new(),
            embedded_sources_run: std::collections::HashSet::new(),
            method_nesting_stack: Vec::new(),
            last_def_nesting: std::cell::RefCell::new(crate::object::no_nesting()),
            top_level_block_depths: Vec::new(),
            catch_tags: Vec::new(),
            autoload_reload_depth: 0,
            reported_duplicate_keys: std::collections::HashSet::new(),
        };
        // Ruby always has an ARGV, so a program that reads or replaces it
        // works whether or not a caller has handed one over.
        vm.set_argv(Vec::new());
        vm.load_prelude();
        vm.open_standard_streams();
        // The prelude's own class and module names are part of the core
        // library, not locals the program declared, so `local_variables` and
        // friends have to keep skipping them.
        vm.seeded_global_names
            .extend(vm.environment.current_scope_vars().into_keys());
        // The program runs in a scope of its own beneath the one holding the
        // core library, so a method, which sees only that root scope, does
        // not see the program's top-level locals, and a block closes over
        // the program's locals without the core library's names.
        vm.environment.push_isolated_scope();
        vm
    }

    /// Record the exception a rescue clause is handling. Ruby exposes it as
    /// `$!`, and its backtrace as `$@`.
    /// Give `raised` the exception it followed as its `#cause`. Ruby sets it
    /// once, and never to the exception itself.
    pub(crate) fn record_cause(raised: &Object, cause: &Object) {
        let (View::Exception(raised_ref), View::Exception(cause_ref)) =
            (raised.view(), cause.view())
        else {
            return;
        };
        if Rc::ptr_eq(raised_ref, cause_ref)
            || raised_ref.borrow().cause.is_some()
            || raised_ref.borrow().cause_settled
        {
            return;
        }
        raised_ref.borrow_mut().cause = Some(Box::new(cause.clone()));
    }

    /// Put `$!` back to what it was before a rescue clause ran. A clause
    /// that handled an exception leaves the one it interrupted in place, so
    /// an outer handler still names what it is handling.
    pub(crate) fn restore_current_exception(&mut self, exception: Object) {
        let backtrace = match exception.view() {
            View::Exception(details) => details
                .borrow()
                .backtrace
                .as_ref()
                .map(|trace| {
                    let entries: Vec<Object> = trace
                        .iter()
                        .map(|line| Object::string(line.clone()))
                        .collect();
                    Object::array(entries)
                })
                .unwrap_or(Object::Nil),
            _ => Object::Nil,
        };
        self.environment()
            .global_scope()
            .borrow_mut()
            .define("$!".to_string(), exception.clone());
        self.globals_mut().set_variable("!", exception);
        self.globals_mut().set_variable("@", backtrace);
    }

    /// Say where an exception the interpreter raised came from, for one that
    /// carries no place of its own. The backtrace is built from it, so a
    /// NameError raised by a name lookup names the line that read the name.
    pub(crate) fn note_exception_location(
        &self,
        exception: &Object,
        location: &crate::error::SourceLocation,
    ) {
        if location.line == 0 {
            return;
        }
        if let View::Exception(details) = exception.view() {
            let mut held = details.borrow_mut();
            if held.location.is_none() && held.backtrace.is_none() {
                let named = location
                    .filename
                    .clone()
                    .or_else(|| self.file_for_frames())
                    .unwrap_or_else(|| "script".to_string());
                held.location = Some(crate::object::SourceLocation::new(
                    named,
                    location.line,
                    location.column,
                ));
            }
        }
    }

    pub(crate) fn set_current_exception(&mut self, exception: Object) {
        // The word that a thread or fiber is being stopped is not the
        // program's to see, so it never becomes `$!`.
        if let View::Exception(details) = exception.view()
            && details.borrow().exception_type == crate::vm::fibers::FIBER_KILLED
        {
            return;
        }
        // An exception reaching a rescue clause takes the one that was active
        // as its `#cause`, which is how an error raised inside a rescue body
        // records what it followed. Set once, and never to itself.
        if let View::Exception(details) = exception.view()
            && details.borrow().cause.is_none()
            && !details.borrow().cause_settled
            && let Some(active) = self.globals().get("!")
            && let View::Exception(active_ref) = active.view()
            && !Rc::ptr_eq(details, active_ref)
        {
            details.borrow_mut().cause = Some(Box::new(active.clone()));
        }
        // An exception raised by the interpreter itself carries no backtrace
        // of its own, and one being handled has to report where it came from,
        // so the stack it was raised on is recorded here.
        let exception = match exception.view() {
            View::Exception(details) if details.borrow().backtrace.is_none() => {
                let position = details
                    .borrow()
                    .location
                    .as_ref()
                    .map(|held| crate::lexer::Position::new(held.line, held.column, 0))
                    .unwrap_or_else(|| crate::lexer::Position::new(0, 0, 0));
                self.add_stack_trace_to_exception(exception.clone(), position)
            }
            _ => exception,
        };
        self.environment()
            .global_scope()
            .borrow_mut()
            .define("$!".to_string(), exception.clone());
        let backtrace = match exception.view() {
            View::Exception(details) => details
                .borrow()
                .backtrace
                .as_ref()
                .map(|trace| {
                    let entries: Vec<Object> = trace
                        .iter()
                        .map(|line| Object::string(line.clone()))
                        .collect();
                    Object::array(entries)
                })
                .unwrap_or(Object::Nil),
            _ => Object::Nil,
        };
        self.globals_mut().set_variable("!", exception);
        self.globals_mut().set_variable("@", backtrace);
    }

    /// A `SourceLocation` for `position`, tagged with the file being run so
    /// `Method#source_location` can name it.
    pub(crate) fn source_location_for(
        &self,
        position: crate::lexer::Position,
    ) -> crate::error::SourceLocation {
        let mut location = crate::error::SourceLocation::from(position);
        // A `def` belongs to the file it was written in, which is not always
        // the file being run: a block from another file runs with that file
        // still current.
        location.filename = self
            .loading_embedded_library
            .clone()
            .or_else(|| self.current_source_file.as_deref().map(str::to_string))
            .or_else(|| {
                self.reported_current_file()
                    .map(|file| file.display().to_string())
            });
        location
    }

    /// Activate a refinement module in the innermost scope.
    pub(crate) fn activate_refinement(&mut self, module: Rc<crate::class::Class>) {
        let entries = Self::refinement_entries_for(&module);
        if entries.iter().any(RefinementEntry::defines_an_operator) {
            crate::vm::jit::refinement_activated();
        } else {
            crate::vm::jit::assumptions_changed();
        }
        if let Some(top) = self.refinement_scopes.last_mut() {
            top.extend(entries);
        }
    }

    /// The refinement entries a module carries right now, including those it
    /// picks up from the modules it includes. Read at activation rather than
    /// held from an earlier point, so every refinement in a module is visible
    /// to the others no matter which was declared first.
    pub(crate) fn refinement_entries_for(module: &Rc<crate::class::Class>) -> Vec<RefinementEntry> {
        let mut entries = Vec::new();
        // What a module includes is recorded first and the module itself
        // last, since the search runs back through them and a refinement the
        // module writes stands ahead of one it takes in.
        let mut sources: Vec<Rc<crate::class::Class>> = module.transitive_mixins();
        sources.push(Rc::clone(module));
        for source in sources {
            let classes: std::collections::HashSet<String> = source
                .class_var_names()
                .into_iter()
                .filter(|key| key.starts_with(crate::vm::REFINEMENT_KEY_PREFIX))
                .collect();
            if !classes.is_empty() {
                entries.push(RefinementEntry {
                    module: source,
                    classes: Rc::new(classes),
                    defines: Rc::default(),
                });
            }
        }
        entries
    }

    /// The refinement modules active in the innermost scope, which is what
    /// `Module.used_refinements` reports.
    pub(crate) fn active_refinements(&self) -> Vec<Object> {
        let mut refinements = Vec::new();
        let Some(scope) = self.refinement_scopes.last() else {
            return refinements;
        };
        for entry in scope {
            for key in entry.classes.iter() {
                if let Some(View::Class(holder) | View::Module(holder)) =
                    entry.module.get_class_var(key).view()
                {
                    refinements.push(Object::Module(holder.clone()));
                }
            }
        }
        refinements
    }

    /// Whether any `using` is in force, which a call checks before it builds
    /// the keys a refinement is looked up under.
    pub(crate) fn any_refinement_active(&self) -> bool {
        self.refinement_scopes.iter().any(|scope| !scope.is_empty())
    }

    /// Whether a refinement in force defines one of the operators the
    /// arithmetic and comparison instructions apply, for any class.
    pub(crate) fn a_refinement_defines_an_operator(&self) -> bool {
        self.refinement_scopes
            .iter()
            .flatten()
            .any(RefinementEntry::defines_an_operator)
    }

    /// Whether a refinement in force defines a method named `method_name`
    /// for any class, which no other name can be answered by.
    pub(crate) fn any_refinement_defines(&self, method_name: &str) -> bool {
        self.refinement_scopes
            .iter()
            .flatten()
            .any(|entry| entry.defines(method_name))
    }

    /// Look up a refined method for the given target class (keyed by pointer
    /// + name), scanning active refinement scopes outermost-first.
    pub(crate) fn find_refined_method(
        &self,
        target_key: &str,
        method_name: &str,
    ) -> Option<Rc<crate::object::Method>> {
        for scope in self.refinement_scopes.iter().rev() {
            for entry in scope.iter().rev() {
                if !entry.classes.contains(target_key) {
                    continue;
                }
                if let Some(View::Class(holder) | View::Module(holder)) =
                    entry.module.get_class_var(target_key).view()
                    && let Some(m) = holder.find_method(method_name)
                {
                    return Some(m);
                }
            }
        }
        None
    }

    /// Snapshot all currently active refinement entries (for lexical capture
    /// into a method definition).
    /// The lexically enclosing modules at this point, innermost first. Used
    /// to give each method the `Module.nesting` in force where it was defined.
    pub(crate) fn snapshot_lexical_nesting(&self) -> Vec<Rc<crate::class::Class>> {
        self.def_scope_stack.iter().rev().map(Rc::clone).collect()
    }

    /// The modules a `def` written here reads constants through. In a block
    /// run as a class body, as `class_exec` runs one, those are the ones the
    /// block was written in, without the class it runs on.
    pub(crate) fn def_nesting(&self) -> crate::object::Nesting {
        let nesting = if self.applying_constant_home().is_none() {
            // Code running in a method or a block was written in the
            // modules it carries, as `Module.nesting` reports.
            if let Some(written_in) = self.method_nesting_stack.last() {
                return Rc::clone(written_in);
            }
            self.snapshot_lexical_nesting()
        } else {
            match self.method_nesting_stack.last() {
                Some(written_in) => return Rc::clone(written_in),
                None => self
                    .def_scope_stack
                    .iter()
                    .rev()
                    .skip(1)
                    .map(Rc::clone)
                    .collect(),
            }
        };
        let mut last = self.last_def_nesting.borrow_mut();
        let same = last.len() == nesting.len()
            && last
                .iter()
                .zip(&nesting)
                .all(|(held, open)| Rc::ptr_eq(held, open));
        if !same {
            *last = nesting.into();
        }
        Rc::clone(&last)
    }

    pub(crate) fn snapshot_active_refinements(&self) -> Vec<RefinementEntry> {
        self.refinement_scopes.iter().flatten().cloned().collect()
    }

    pub(crate) fn push_refinement_scope(&mut self) {
        self.refinement_scopes.push(Vec::new());
    }

    pub(crate) fn pop_refinement_scope(&mut self) {
        if self.refinement_scopes.len() > 1 {
            self.refinement_scopes.pop();
        }
    }

    /// True if we are lexically inside a `def` body relative to the current
    /// file-top-level / eval context.
    pub(crate) fn inside_user_method(&self) -> bool {
        self.user_def_nesting > 0
    }

    /// Access the environment.
    pub fn environment(&self) -> &Environment {
        &self.environment
    }

    /// Mutably access the environment (used by the interpreter).
    pub fn environment_mut(&mut self) -> &mut Environment {
        &mut self.environment
    }

    /// Access the registered built-in classes.
    pub fn builtins(&self) -> &BuiltinClasses {
        &self.builtins
    }

    /// Access the global registry.
    pub fn globals(&self) -> &GlobalRegistry {
        &self.globals
    }

    /// Mutably access the global registry.
    pub fn globals_mut(&mut self) -> &mut GlobalRegistry {
        &mut self.globals
    }

    /// Borrow the heap allocator.
    pub fn heap(&self) -> Rc<RefCell<Heap>> {
        Rc::clone(&self.heap)
    }

    /// Set the ARGV global with script arguments.
    pub fn set_argv(&mut self, args: Vec<String>) {
        // The arguments come in the locale's encoding.
        let locale = crate::vm::locale_encoding_name()
            .unwrap_or_else(|| crate::object::string_value::DEFAULT_ENCODING.to_string());
        // Each argument is frozen, as Ruby hands them over, which is what
        // lets a frozen ARGV be shared with a Ractor.
        let elements: Vec<Object> = args
            .into_iter()
            .map(|held| {
                let text = crate::vm::native_methods::external_text(held, &locale);
                if let crate::object::View::String(written) = text.view() {
                    written.freeze();
                }
                text
            })
            .collect();
        let argv = Object::array(elements);
        self.globals.set("ARGV", argv.clone());
        // `$*` is the same list under the name Ruby's own punctuation gives
        // it, which `$ARGV` reads through.
        self.globals.set_variable("*", argv.clone());
        self.environment
            .global_scope()
            .borrow_mut()
            .define("ARGV".to_string(), argv);
        self.seeded_global_names.insert("ARGV".to_string());
    }

    /// Run a closure with a new call frame pushed onto the stack.
    pub fn with_call_frame<F, R>(&mut self, mut frame: CallFrame, action: F) -> R
    where
        F: FnOnce(&mut Self) -> R,
        R: 'static,
    {
        frame.entered_from(self.environment.standing());
        self.call_stack.push(frame);
        let result = action(self);
        if let Some(Err(error)) = (&result as &dyn std::any::Any)
            .downcast_ref::<Result<Object, crate::error::MetorexError>>()
        {
            self.trace_error_leaving_frame(error);
        }
        self.call_stack.pop();
        result
    }

    /// Give an error the interpreter raised its backtrace as it leaves the
    /// frame it was raised in, while that frame and the ones below it still
    /// stand. Built later, where it is rescued, it would name only the frames
    /// left by then.
    #[inline(never)]
    /// Give an error that ended the program the backtrace of the place it was
    /// raised, when nothing has given it one yet.
    pub fn trace_uncaught_error(&mut self, error: &crate::error::MetorexError) {
        self.trace_error_leaving_frame(error);
    }

    pub(crate) fn trace_error_leaving_frame(&mut self, error: &crate::error::MetorexError) {
        let crate::error::MetorexError::UncaughtException {
            exception,
            location,
            ..
        } = error
        else {
            return;
        };
        let View::Exception(details) = exception.view() else {
            return;
        };
        if details.borrow().backtrace.is_some() || location.line == 0 {
            return;
        }
        self.note_exception_location(exception, location);
        self.add_stack_trace_to_exception(
            exception.clone(),
            crate::lexer::Position::new(location.line, location.column, location.offset),
        );
    }

    /// Record a native method or function as running, for a backtrace to
    /// list. A name the program cannot call, `raise` and `send`, which MRI
    /// lists no frame for, and a second dispatch of the call already recorded
    /// are left out. Answers whether a frame was recorded.
    pub(crate) fn enter_native_frame(
        &mut self,
        receiver: Option<&Object>,
        name: &str,
        position: crate::lexer::Position,
    ) -> bool {
        if name.starts_with("__") || matches!(name, "raise" | "fail" | "send") || position.line == 0
        {
            return false;
        }
        // MRI runs a Proc without a frame for the call that ran it.
        if matches!(receiver.view(), Some(View::Block(_)))
            && matches!(name, "call" | "()" | "[]" | "yield" | "===")
        {
            return false;
        }
        let depth = self.call_stack.len();
        if let Some(top) = self.native_frames.last()
            && top.depth == depth
            && top.line == (position.line as usize)
            && top.column == (position.column as usize)
            && &*top.name == name
        {
            return false;
        }
        let name = match self.native_frame_names.get(name) {
            Some(held) => Rc::clone(held),
            None => {
                let held: Rc<str> = Rc::from(name);
                self.native_frame_names.insert(Rc::clone(&held));
                held
            }
        };
        let file = self.frames_file();
        self.native_frames.push(NativeFrame {
            receiver: receiver.cloned(),
            name,
            line: (position.line as usize),
            column: (position.column as usize),
            file,
            depth,
        });
        true
    }

    /// Give an error a native method raised the backtrace it has with the
    /// method listed as its first frame.
    pub(crate) fn trace_native_error(
        &mut self,
        receiver: &Object,
        name: &str,
        position: crate::lexer::Position,
        error: &crate::error::MetorexError,
    ) {
        let entered = self.enter_native_frame(Some(receiver), name, position);
        self.leave_native_frame(entered, &Err::<(), _>(error.clone()));
    }

    /// End the native frame `enter_native_frame` recorded, giving an error
    /// leaving it the backtrace it has while the frame is still listed.
    pub(crate) fn leave_native_frame<T>(
        &mut self,
        entered: bool,
        answered: &Result<T, crate::error::MetorexError>,
    ) {
        if !entered {
            return;
        }
        self.leave_native_frame_traced(answered);
    }

    /// End a native call: one that recorded a frame gives an error leaving
    /// it the backtrace it has while the frame is listed, and an internal
    /// one the core library written in Ruby made gives it the backtrace
    /// from the place it was called, which stands where that code's caller
    /// does.
    pub(crate) fn leave_native_call<T>(
        &mut self,
        entered: bool,
        position: crate::lexer::Position,
        answered: &Result<T, crate::error::MetorexError>,
    ) {
        if entered {
            self.leave_native_frame_traced(answered);
            return;
        }
        if position.prelude
            && let Err(crate::error::MetorexError::UncaughtException {
                exception,
                location,
                ..
            }) = answered
            && let View::Exception(details) = exception.view()
            && details.borrow().backtrace.is_none()
            && location.line != 0
        {
            self.note_exception_location(exception, location);
            self.add_stack_trace_to_exception(exception.clone(), position);
        }
    }

    fn leave_native_frame_traced<T>(&mut self, answered: &Result<T, crate::error::MetorexError>) {
        if let Err(error) = answered {
            self.trace_error_leaving_frame(error);
        }
        self.native_frames.pop();
    }

    /// Push a frame that stays until it is popped, for scopes whose body is
    /// run by a loop rather than a single closure.
    pub(crate) fn call_stack_push(&mut self, mut frame: CallFrame) {
        frame.entered_from(self.environment.standing());
        self.call_stack.push(frame);
    }

    /// How many blocks deep a block about to run sits. One written straight
    /// in a method or a file is one deep, and one written inside another
    /// block is one deeper than that.
    pub(crate) fn block_nesting_depth(&self) -> u32 {
        match self.call_stack.last() {
            Some(frame) if frame.block_depth() > 0 => frame.block_depth() + 1,
            _ => 1,
        }
    }

    /// The scope a block written here belongs to. A block written inside
    /// another belongs to the same scope that one does, whatever the block
    /// is later called from, so the scope travels along the frames rather
    /// than being looked up on the stack.
    pub(crate) fn enclosing_scope_label(&self) -> Rc<str> {
        match self.call_stack.last() {
            Some(frame) if frame.block_depth() > 0 => frame
                .written_in_shared()
                .cloned()
                .unwrap_or_else(main_label),
            Some(frame) => frame.shared_name(),
            None => main_label(),
        }
    }

    /// Pop the frame `call_stack_push` added.
    pub(crate) fn call_stack_pop(&mut self) {
        self.call_stack.pop();
    }

    /// The (callee, defined) names of the method currently running, or None
    /// at file or class-body scope. Block frames report the method that
    /// lexically encloses them rather than whichever method called them.
    /// The class path and the name of the method enclosing what is running,
    /// as `ObjectSpace.allocation_class_path` and `allocation_method_id`
    /// report them. A singleton method has no class path.
    pub(crate) fn enclosing_method_owner(&self) -> Option<(Option<Rc<str>>, Rc<str>)> {
        use crate::vm::FrameKind;
        for frame in self.call_stack.iter().rev() {
            match frame.kind() {
                FrameKind::Block => continue,
                FrameKind::Boundary => return None,
                FrameKind::Method { defined, .. } => {
                    return Some((frame.owner_path(), Rc::clone(defined)));
                }
            }
        }
        None
    }

    pub(crate) fn enclosing_method_names(&self) -> Option<(Rc<str>, Rc<str>)> {
        use crate::vm::FrameKind;
        for frame in self.call_stack.iter().rev() {
            match frame.kind() {
                FrameKind::Block => continue,
                FrameKind::Boundary => return None,
                FrameKind::Method { callee, defined } => {
                    return Some((Rc::clone(callee), Rc::clone(defined)));
                }
            }
        }
        None
    }

    /// Inspect the current call stack (top is last element).
    pub fn call_stack(&self) -> &[CallFrame] {
        &self.call_stack
    }
}

impl Default for VirtualMachine {
    fn default() -> Self {
        Self::new()
    }
}

/// A starting seed drawn from the clock, so a fresh process draws a different
/// sequence than the last one.
pub(crate) fn seed_from_clock() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(0x9E3779B97F4A7C15)
        | 1
}

/// A method carries the class it was defined in, and a class carries its
/// methods, so the two hold each other up and neither is freed when the
/// machine that built them goes. A run that builds many machines, as the test
/// suite does, would keep every one of them.
///
/// Letting go of a machine walks the classes it can reach and has each drop
/// what points back at it, so the graph comes apart.
impl Drop for VirtualMachine {
    fn drop(&mut self) {
        let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let mut waiting: Vec<Rc<crate::class::Class>> = Vec::new();

        for class in self.builtins.all_classes().into_values() {
            waiting.push(class);
        }
        for (_, held) in self.globals.iter() {
            if let View::Class(class) | View::Module(class) = held.view() {
                waiting.push(Rc::clone(class));
            }
        }

        let mut found: Vec<Rc<crate::class::Class>> = Vec::new();
        while let Some(class) = waiting.pop() {
            if !seen.insert(Rc::as_ptr(&class) as usize) {
                continue;
            }
            if let Some(parent) = class.superclass() {
                waiting.push(parent);
            }
            waiting.extend(class.mixin_chain());
            waiting.extend(class.prepend_chain());
            if let Some(singleton) = class.singleton_class_slot().clone() {
                waiting.push(singleton);
            }
            for held in class.class_variable_values() {
                if let View::Class(inner) | View::Module(inner) = held.view() {
                    waiting.push(inner.clone());
                }
            }
            found.push(class);
        }

        for class in found {
            class.tear_down();
        }
    }
}

/// An object a WeakRef points at without keeping it alive. A value Ruby
/// never frees, such as an Integer or a Symbol, is held as it is.
pub(crate) enum WeakTarget {
    Instance(std::rc::Weak<RefCell<crate::object::Instance>>),
    Array(std::rc::Weak<RefCell<crate::object::ArrayItems>>),
    Dict(std::rc::Weak<RefCell<crate::object::HashEntries>>),
    String(std::rc::Weak<crate::object::StringValue>),
    Set(std::rc::Weak<RefCell<indexmap::IndexSet<crate::object::ObjectHash>>>),
    Exception(std::rc::Weak<RefCell<crate::object::Exception>>),
    Block(std::rc::Weak<crate::object::BlockStatement>),
    Method(std::rc::Weak<crate::object::Method>),
    Binding(std::rc::Weak<crate::object::Binding>),
    Held(Object),
}

impl WeakTarget {
    pub(crate) fn of(object: &Object) -> Self {
        match object.view() {
            View::Instance(held) => WeakTarget::Instance(Rc::downgrade(held)),
            View::Array(held) => WeakTarget::Array(Rc::downgrade(held)),
            View::Dict(held) => WeakTarget::Dict(Rc::downgrade(held)),
            View::String(held) => WeakTarget::String(Rc::downgrade(held)),
            View::Set(held) => WeakTarget::Set(Rc::downgrade(held)),
            View::Exception(held) => WeakTarget::Exception(Rc::downgrade(held)),
            View::Block(held) => WeakTarget::Block(Rc::downgrade(held)),
            View::Method(held) => WeakTarget::Method(Rc::downgrade(held)),
            View::Binding(held) => WeakTarget::Binding(Rc::downgrade(held)),
            _ => WeakTarget::Held(object.clone()),
        }
    }

    /// Whether something still holds the object.
    pub(crate) fn alive(&self) -> bool {
        match self {
            WeakTarget::Instance(held) => held.strong_count() > 0,
            WeakTarget::Array(held) => held.strong_count() > 0,
            WeakTarget::Dict(held) => held.strong_count() > 0,
            WeakTarget::String(held) => held.strong_count() > 0,
            WeakTarget::Set(held) => held.strong_count() > 0,
            WeakTarget::Exception(held) => held.strong_count() > 0,
            WeakTarget::Block(held) => held.strong_count() > 0,
            WeakTarget::Method(held) => held.strong_count() > 0,
            WeakTarget::Binding(held) => held.strong_count() > 0,
            WeakTarget::Held(_) => true,
        }
    }

    /// The object, when something else still holds it.
    pub(crate) fn reach(&self) -> Option<Object> {
        match self {
            WeakTarget::Instance(held) => held.upgrade().map(Object::Instance),
            WeakTarget::Array(held) => held.upgrade().map(Object::Array),
            WeakTarget::Dict(held) => held.upgrade().map(Object::Dict),
            WeakTarget::String(held) => held.upgrade().map(Object::String),
            WeakTarget::Set(held) => held.upgrade().map(Object::Set),
            WeakTarget::Exception(held) => held.upgrade().map(Object::Exception),
            WeakTarget::Block(held) => held.upgrade().map(Object::Block),
            WeakTarget::Method(held) => held.upgrade().map(Object::Method),
            WeakTarget::Binding(held) => held.upgrade().map(Object::Binding),
            WeakTarget::Held(object) => Some(object.clone()),
        }
    }
}

/// What a scope outside every method, block, and class body is named.
fn main_label() -> Rc<str> {
    thread_local! {
        static MAIN: Rc<str> = Rc::from("<main>");
    }
    MAIN.with(Rc::clone)
}
