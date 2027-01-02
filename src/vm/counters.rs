//! What a run with `METOREX_COUNTERS=1` counts, and the report it prints to
//! standard error at exit: each kind of instruction executed, each call by the method it was made from and the method it reached with
//! the heap allocations made while it ran, every heap allocation, each
//! block a literal built once the program started, each literal handed to a method unmade, the units the JIT compiled and the runs of their
//! machine code that went back to the interpreter, each bare name machine
//! code left to the interpreter to read, and each library metorex carries
//! that was parsed from its source.

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static ALLOCATED_BYTES: AtomicU64 = AtomicU64::new(0);
static BLOCKS_BUILT: AtomicU64 = AtomicU64::new(0);
static LITERALS_HANDED_UNMADE: AtomicU64 = AtomicU64::new(0);
static CLOSURES_SHARED: AtomicU64 = AtomicU64::new(0);
static UNITS_COMPILED_TO_MACHINE_CODE: AtomicU64 = AtomicU64::new(0);
static MACHINE_CODE_BYTES: AtomicU64 = AtomicU64::new(0);
static DEOPTIMIZATIONS: AtomicU64 = AtomicU64::new(0);
static COUNTS: Mutex<Option<Counts>> = Mutex::new(None);

/// How many call paths the report lists, the most frequent first.
const CALL_PATHS_REPORTED: usize = 100;

#[derive(Default)]
struct Counts {
    instructions: HashMap<&'static str, u64>,
    general_entries: HashMap<&'static str, u64>,
    general_entry_methods: HashMap<String, HashMap<&'static str, u64>>,
    bare_names_left: HashMap<String, u64>,
    calls: HashMap<String, CallCount>,
    libraries_parsed: Vec<String>,
}

#[derive(Default)]
struct CallCount {
    calls: u64,
    allocations: u64,
}

/// The system allocator, counting each allocation while counters are on,
/// and handing each block to the memory report when it was asked for.
pub struct CountingAllocator;

// SAFETY: every call is handed to the system allocator, or to the memory
// report, which hands it on with a header in front. The counting touches
// nothing but atomics, so it neither allocates nor blocks.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation(layout.size());
        if super::memory_report::enabled() {
            return unsafe { super::memory_report::alloc(layout, false) };
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_allocation(layout.size());
        if super::memory_report::enabled() {
            return unsafe { super::memory_report::alloc(layout, true) };
        }
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, held: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_allocation(new_size);
        if super::memory_report::enabled() {
            return unsafe { super::memory_report::realloc(held, layout, new_size) };
        }
        unsafe { System.realloc(held, layout, new_size) }
    }

    unsafe fn dealloc(&self, held: *mut u8, layout: Layout) {
        if super::memory_report::enabled() {
            return unsafe { super::memory_report::dealloc(held, layout) };
        }
        unsafe { System.dealloc(held, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn count_allocation(size: usize) {
    if ENABLED.load(Ordering::Relaxed) {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        ALLOCATED_BYTES.fetch_add(size as u64, Ordering::Relaxed);
    }
}

/// Whether this run counts.
#[inline]
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Start counting when `METOREX_COUNTERS` is set to anything but `0` or
/// nothing, and print the report when the process exits.
pub fn enable_from_environment() {
    let wanted =
        std::env::var("METOREX_COUNTERS").is_ok_and(|held| !held.is_empty() && held != "0");
    if !wanted {
        return;
    }
    *COUNTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Counts::default());
    ENABLED.store(true, Ordering::Relaxed);
    extern "C" fn report_at_exit() {
        report(&mut std::io::stderr());
    }
    // SAFETY: the handler is a plain function that lives as long as the
    // process does.
    unsafe {
        libc::atexit(report_at_exit);
    }
}

fn with_counts(change: impl FnOnce(&mut Counts)) {
    let mut held = COUNTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(counts) = held.as_mut() {
        change(counts);
    }
}

pub fn count_instruction(kind: &'static str) {
    with_counts(|counts| *counts.instructions.entry(kind).or_default() += 1);
}

/// Count a block a literal built rather than handing out again.
pub fn count_block_built() {
    if enabled() {
        BLOCKS_BUILT.fetch_add(1, Ordering::Relaxed);
    }
}

/// Start the count of blocks built over, so the blocks built while
/// metorex started up and loaded its libraries are left out of it.
pub fn program_starting() {
    BLOCKS_BUILT.store(0, Ordering::Relaxed);
}

/// Count a block literal handed to the method a call enters without a
/// block made of it.
pub fn count_literal_handed_unmade() {
    if enabled() {
        LITERALS_HANDED_UNMADE.fetch_add(1, Ordering::Relaxed);
    }
}

/// Count a block built that shares the cells an earlier block closed over.
pub fn count_closure_shared() {
    if enabled() {
        CLOSURES_SHARED.fetch_add(1, Ordering::Relaxed);
    }
}

/// Count a unit compiled to `bytes` of machine code.
pub fn count_unit_compiled_to_machine_code(bytes: usize) {
    if enabled() {
        UNITS_COMPILED_TO_MACHINE_CODE.fetch_add(1, Ordering::Relaxed);
        MACHINE_CODE_BYTES.fetch_add(bytes as u64, Ordering::Relaxed);
    }
}

/// Count a run of machine code that went back to the interpreter.
pub fn count_deoptimization() {
    if enabled() {
        DEOPTIMIZATIONS.fetch_add(1, Ordering::Relaxed);
    }
}

/// Count a library metorex carries, or its core library, parsed from its
/// source rather than read already parsed from the binary.
pub fn count_library_parsed(name: &str) {
    with_counts(|counts| counts.libraries_parsed.push(name.to_string()));
}

/// Count a call of `callee`, a method written in Ruby, that took the
/// general entry, under what kept it from entering plainly.
pub fn count_general_entry(reason: &'static str, callee: &str) {
    with_counts(|counts| {
        *counts.general_entries.entry(reason).or_default() += 1;
        let reasons = match counts.general_entry_methods.get_mut(callee) {
            Some(reasons) => reasons,
            None => counts
                .general_entry_methods
                .entry(callee.to_string())
                .or_default(),
        };
        *reasons.entry(reason).or_default() += 1;
    });
}

/// Count a read of the bare name `name` that machine code left to the
/// interpreter, reading it neither as a call it kept nor as a closed-over
/// local, under the class of the `self` it was read in.
pub fn count_bare_name_left(class: &str, name: &str) {
    with_counts(|counts| {
        *counts
            .bare_names_left
            .entry(format!("{class} {name}"))
            .or_default() += 1;
    });
}

/// How many heap allocations this run has made so far.
pub fn allocations_so_far() -> u64 {
    ALLOCATIONS.load(Ordering::Relaxed)
}

/// Count a call from `caller` to `callee` that made `allocations` heap
/// allocations, counting those the calls it made in turn made.
pub fn count_call(caller: &str, callee: &str, allocations: u64) {
    with_counts(|counts| {
        let held = counts
            .calls
            .entry(format!("{caller} -> {callee}"))
            .or_default();
        held.calls += 1;
        held.allocations += allocations;
    });
}

/// Write the report: the totals, then each table, the largest count first.
pub fn report(out: &mut dyn Write) {
    let Some(counts) = COUNTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take()
    else {
        return;
    };
    ENABLED.store(false, Ordering::Relaxed);
    let mut text = String::new();
    text.push_str(&format!(
        "metorex counters, process {}\n",
        std::process::id()
    ));
    text.push_str(&format!(
        "heap allocations: {} ({} bytes)\n",
        ALLOCATIONS.load(Ordering::Relaxed),
        ALLOCATED_BYTES.load(Ordering::Relaxed)
    ));
    text.push_str(&format!(
        "blocks built: {}\n",
        BLOCKS_BUILT.load(Ordering::Relaxed)
    ));
    text.push_str(&format!(
        "block literals handed unmade: {}\n",
        LITERALS_HANDED_UNMADE.load(Ordering::Relaxed)
    ));
    text.push_str(&format!(
        "blocks sharing the cells an earlier block closed over: {}\n",
        CLOSURES_SHARED.load(Ordering::Relaxed)
    ));
    text.push_str(&format!(
        "units compiled to machine code: {}\n",
        UNITS_COMPILED_TO_MACHINE_CODE.load(Ordering::Relaxed)
    ));
    text.push_str(&format!(
        "bytes of machine code they compiled to: {}\n",
        MACHINE_CODE_BYTES.load(Ordering::Relaxed)
    ));
    text.push_str(&format!(
        "returns from machine code to the interpreter: {}\n",
        DEOPTIMIZATIONS.load(Ordering::Relaxed)
    ));
    text.push_str(&format!(
        "libraries parsed from source: {}\n",
        counts.libraries_parsed.len()
    ));
    for name in &counts.libraries_parsed {
        text.push_str(&format!("{:>14}  {name}\n", ""));
    }
    let total: u64 = counts.instructions.values().sum();
    text.push_str(&format!("\ninstructions executed: {total}\n"));
    let mut rows: Vec<_> = counts.instructions.iter().collect();
    rows.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));
    for (kind, count) in rows {
        text.push_str(&format!("{count:>14}  {kind}\n"));
    }
    let total: u64 = counts.general_entries.values().sum();
    text.push_str(&format!(
        "\ncalls entered without the plain entry: {total}, by what kept them from it\n"
    ));
    let mut rows: Vec<_> = counts.general_entries.iter().collect();
    rows.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));
    for (reason, count) in rows {
        text.push_str(&format!("{count:>14}  {reason}\n"));
    }
    text.push_str(&format!(
        "\nthe {CALL_PATHS_REPORTED} methods most often entered without it\n"
    ));
    let mut rows: Vec<_> = counts
        .general_entry_methods
        .iter()
        .flat_map(|(method, reasons)| {
            reasons
                .iter()
                .map(move |(reason, count)| (format!("{method}, {reason}"), *count))
        })
        .collect();
    rows.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
    for (method, count) in rows.into_iter().take(CALL_PATHS_REPORTED) {
        text.push_str(&format!("{count:>14}  {method}\n"));
    }
    let total: u64 = counts.bare_names_left.values().sum();
    text.push_str(&format!(
        "\nbare names machine code left to the interpreter: {total}, the {CALL_PATHS_REPORTED} most frequent by the class of self\n"
    ));
    let mut rows: Vec<_> = counts.bare_names_left.iter().collect();
    rows.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));
    for (name, count) in rows.into_iter().take(CALL_PATHS_REPORTED) {
        text.push_str(&format!("{count:>14}  {name}\n"));
    }
    let total: u64 = counts.calls.values().map(|held| held.calls).sum();
    text.push_str(&format!(
        "\ncalls: {total}, the {CALL_PATHS_REPORTED} most frequent paths, with the heap allocations made during them\n"
    ));
    text.push_str(&format!(
        "{:>14}  {:>14}  caller -> callee\n",
        "calls", "allocations"
    ));
    let mut rows: Vec<_> = counts.calls.iter().collect();
    rows.sort_by(|left, right| right.1.calls.cmp(&left.1.calls).then(left.0.cmp(right.0)));
    for (path, held) in rows.into_iter().take(CALL_PATHS_REPORTED) {
        text.push_str(&format!(
            "{:>14}  {:>14}  {path}\n",
            held.calls, held.allocations
        ));
    }
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}
