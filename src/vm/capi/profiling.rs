//! What a sampling profiler such as stackprof asks of the C API: postponed
//! jobs, which a signal handler triggers and the interpreter runs at the
//! next statement, the frames running now, which `rb_profile_frames` reads
//! from inside a signal handler, the allocation event, and whether a
//! collection is running.
//!
//! A signal handler may run at any point of the interpreter's work, so what
//! it reads lives in atomics written at statement starts. Once a profiler
//! has registered a job, every statement start writes the running frame
//! there.

use super::values::{QNIL, Value, to_value};
use crate::lexer::Position;
use crate::object::Object;
use crate::vm::VirtualMachine;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// The most jobs a process registers, as MRI allows.
const JOB_SLOTS: usize = 32;

/// The handle `rb_postponed_job_preregister` answers when every slot is
/// taken.
const INVALID_HANDLE: u32 = u32::MAX;

static JOB_FUNCTIONS: [AtomicUsize; JOB_SLOTS] = [const { AtomicUsize::new(0) }; JOB_SLOTS];
static JOB_DATA: [AtomicUsize; JOB_SLOTS] = [const { AtomicUsize::new(0) }; JOB_SLOTS];

/// One bit for each job triggered and not run yet.
static TRIGGERED: AtomicU32 = AtomicU32::new(0);

/// Whether a profiler has registered a job, which has the running frames
/// written where `rb_profile_frames` reads them before each job runs.
static PROFILING: AtomicBool = AtomicBool::new(false);

/// Whether a profiler has registered a job and an interval timer is armed,
/// whose signal handler may read the frames at any statement, so each
/// statement start writes them.
static SAMPLING: AtomicBool = AtomicBool::new(false);

/// The most frames `rb_profile_frames` reads.
const FRAME_SLOTS: usize = 4096;

/// The frame object running at each depth, zero where none was written,
/// with the line it was last at.
static FRAMES: [AtomicUsize; FRAME_SLOTS] = [const { AtomicUsize::new(0) }; FRAME_SLOTS];
static LINES: [AtomicU32; FRAME_SLOTS] = [const { AtomicU32::new(0) }; FRAME_SLOTS];

/// How many depths hold a frame now.
static DEPTH: AtomicUsize = AtomicUsize::new(0);

/// What a depth was last written for: the identity of its call frame, how
/// many running methods the method frames up to it took, and whether each
/// that needed one found it.
#[derive(Clone, Copy)]
struct Written {
    identity: (usize, usize, u32),
    used: usize,
    lined_up: bool,
}

/// What a frame object stands for.
struct FrameDetails {
    label: String,
    path: Option<String>,
    first_line: u32,
}

thread_local! {
    /// The frame object made for each label and file, kept so a frame reads
    /// the same each time it is sampled.
    static FRAME_OBJECTS: RefCell<HashMap<(String, Option<String>), Value>> = RefCell::new(HashMap::new());
    /// What each frame object stands for.
    static DETAILS: RefCell<HashMap<Value, FrameDetails>> = RefCell::new(HashMap::new());
    /// What each depth was last written for.
    static WRITTEN_FOR: RefCell<Vec<Written>> = const { RefCell::new(Vec::new()) };
}

/// Whether each statement start writes the running frames, which it does
/// while a profiler that registered a job has an interval timer armed.
pub(crate) fn sampling() -> bool {
    SAMPLING.load(Ordering::SeqCst)
}

/// Whether a real-time or profiling interval timer is armed. Only C code
/// arms one, so this is asked as each call into C returns.
fn interval_timer_armed() -> bool {
    [libc::ITIMER_REAL, libc::ITIMER_PROF]
        .into_iter()
        .any(|which| {
            let mut timer = libc::itimerval {
                it_interval: libc::timeval {
                    tv_sec: 0,
                    tv_usec: 0,
                },
                it_value: libc::timeval {
                    tv_sec: 0,
                    tv_usec: 0,
                },
            };
            // SAFETY: `timer` is room for the answer `getitimer` writes.
            unsafe { libc::getitimer(which, &mut timer) };
            timer.it_value.tv_sec != 0 || timer.it_value.tv_usec != 0
        })
}

/// Have statement starts write the running frames while a profiler that
/// registered a job has an interval timer armed, and stop once it has none.
pub(crate) fn note_sampling_timer() {
    if !PROFILING.load(Ordering::Relaxed) {
        return;
    }
    let armed = interval_timer_armed();
    SAMPLING.store(armed, Ordering::SeqCst);
    if armed {
        crate::vm::signals::raise_pending_flag();
    }
}

/// Whether a job is waiting to run.
pub(crate) fn job_waiting() -> bool {
    TRIGGERED.load(Ordering::SeqCst) != 0 || crate::object::live::allocations_unreported() > 0
}

/// Register `function`, to be called with `data` once triggered, answering
/// the handle that triggers it. Registering a function again answers its
/// first handle and keeps the new data.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_postponed_job_preregister(
    _flags: u32,
    function: *const (),
    data: usize,
) -> u32 {
    PROFILING.store(true, Ordering::SeqCst);
    crate::vm::signals::raise_pending_flag();
    let address = function as usize;
    for slot in 0..JOB_SLOTS {
        let held = JOB_FUNCTIONS[slot].load(Ordering::SeqCst);
        if held == address {
            JOB_DATA[slot].store(data, Ordering::SeqCst);
            return slot as u32;
        }
        if held == 0
            && JOB_FUNCTIONS[slot]
                .compare_exchange(0, address, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        {
            JOB_DATA[slot].store(data, Ordering::SeqCst);
            return slot as u32;
        }
    }
    INVALID_HANDLE
}

/// Have the job `handle` names run at the next statement. Safe to call from
/// a signal handler.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_postponed_job_trigger(handle: u32) {
    if (handle as usize) < JOB_SLOTS {
        TRIGGERED.fetch_or(1 << handle, Ordering::SeqCst);
        crate::vm::signals::raise_pending_flag();
    }
}

/// Register `function` with `data` and trigger it, answering 1, or 0 when
/// no slot is left.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_postponed_job_register_one(
    flags: u32,
    function: *const (),
    data: usize,
) -> i32 {
    let handle = rb_postponed_job_preregister(flags, function, data);
    if handle == INVALID_HANDLE {
        return 0;
    }
    rb_postponed_job_trigger(handle);
    1
}

/// The same as `rb_postponed_job_register_one`.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_postponed_job_register(
    flags: u32,
    function: *const (),
    data: usize,
) -> i32 {
    rb_postponed_job_register_one(flags, function, data)
}

/// Copy up to `limit` of the frames running now, innermost first and
/// passing over the first `start`, into `frames`, and the line each is at
/// into `lines`, answering how many were copied. Reads only atomics, so a
/// signal handler may call it.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_profile_frames(
    start: i32,
    limit: i32,
    frames: *mut Value,
    lines: *mut i32,
) -> i32 {
    // With no timer armed no signal handler is reading the frames, so C
    // asking for them from a call made by Ruby code has them written now.
    if !interval_timer_armed() && super::has_running_interpreter() {
        let position = super::called_from();
        super::running_interpreter().write_running_frame(position);
    }
    let depth = DEPTH.load(Ordering::Acquire).min(FRAME_SLOTS);
    let mut skipped = 0;
    let mut copied = 0;
    for slot in (0..depth).rev() {
        if copied >= limit {
            break;
        }
        let frame = FRAMES[slot].load(Ordering::Acquire);
        if frame == 0 {
            continue;
        }
        if skipped < start {
            skipped += 1;
            continue;
        }
        // SAFETY: the caller hands over room for `limit` frames, and for
        // as many lines when it asks for them.
        unsafe {
            *frames.add(copied as usize) = frame as Value;
            if !lines.is_null() {
                *lines.add(copied as usize) = LINES[slot].load(Ordering::Acquire) as i32;
            }
        }
        copied += 1;
    }
    copied
}

fn details<T>(frame: Value, read: impl FnOnce(&FrameDetails) -> T) -> Option<T> {
    DETAILS.with(|held| held.borrow().get(&frame).map(read))
}

/// The file the code of `frame` was written in.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_profile_frame_path(frame: Value) -> Value {
    details(frame, |held| held.path.clone())
        .flatten()
        .map_or(QNIL, |path| to_value(&Object::string(path)))
}

/// The same as `rb_profile_frame_path`, which metorex writes absolute where
/// the file was loaded by an absolute path.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_profile_frame_absolute_path(frame: Value) -> Value {
    rb_profile_frame_path(frame)
}

/// The name a backtrace gives `frame`, as `Class#method` or `block in ...`.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_profile_frame_full_label(frame: Value) -> Value {
    details(frame, |held| held.label.clone()).map_or(QNIL, |label| to_value(&Object::string(label)))
}

/// The same as `rb_profile_frame_full_label`.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_profile_frame_label(frame: Value) -> Value {
    rb_profile_frame_full_label(frame)
}

/// The first line of `frame` the interpreter ran.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_profile_frame_first_lineno(frame: Value) -> Value {
    details(frame, |held| held.first_line)
        .map_or(QNIL, |line| to_value(&Object::Int(i64::from(line))))
}

/// Whether a collection is running now, which a signal handler may ask.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rb_during_gc() -> i32 {
    i32::from(crate::object::live::collection_running())
}

/// The C hooks of the TracePoints made for the allocation event, with the
/// data each was made with, and whether each is enabled.
struct AllocationHook {
    trace: Value,
    function: usize,
    data: usize,
    enabled: bool,
}

thread_local! {
    static ALLOCATION_HOOKS: RefCell<Vec<AllocationHook>> = const { RefCell::new(Vec::new()) };
}

/// Note that the TracePoint `trace` calls `function` with `data` for each
/// object allocated once it is enabled.
pub(super) fn add_allocation_hook(trace: Value, function: *const (), data: usize) {
    ALLOCATION_HOOKS.with(|hooks| {
        hooks.borrow_mut().push(AllocationHook {
            trace,
            function: function as usize,
            data,
            enabled: false,
        })
    });
}

/// Switch the allocation hook of `trace` on or off, answering whether it
/// has one.
pub(super) fn set_allocation_hook(trace: Value, enabled: bool) -> bool {
    ALLOCATION_HOOKS.with(|hooks| {
        let mut hooks = hooks.borrow_mut();
        let mut found = false;
        for hook in hooks.iter_mut().filter(|hook| hook.trace == trace) {
            hook.enabled = enabled;
            found = true;
        }
        crate::object::live::count_allocations(hooks.iter().any(|hook| hook.enabled));
        found
    })
}

/// Whether the allocation hook of `trace` is enabled, or None when it has
/// none.
pub(super) fn allocation_hook_enabled(trace: Value) -> Option<bool> {
    ALLOCATION_HOOKS.with(|hooks| {
        hooks
            .borrow()
            .iter()
            .find(|hook| hook.trace == trace)
            .map(|hook| hook.enabled)
    })
}

/// Whether the allocation event is being fired, which a hook reads through
/// `rb_tracearg_event_flag`.
pub(super) static FIRING_ALLOCATION: AtomicBool = AtomicBool::new(false);

impl VirtualMachine {
    /// Write the frame running now where `rb_profile_frames` reads it, then
    /// run the jobs triggered since the last statement and the allocation
    /// hooks for the objects allocated since.
    pub(crate) fn run_profiling_work(
        &mut self,
        position: Position,
    ) -> Result<(), crate::error::MetorexError> {
        if PROFILING.load(Ordering::SeqCst) {
            self.write_running_frame(position);
        }
        let triggered = TRIGGERED.swap(0, Ordering::SeqCst);
        for slot in 0..JOB_SLOTS {
            if triggered & (1 << slot) == 0 {
                continue;
            }
            let function = JOB_FUNCTIONS[slot].load(Ordering::SeqCst);
            if function == 0 {
                continue;
            }
            let data = JOB_DATA[slot].load(Ordering::SeqCst);
            // SAFETY: the address is the job function C registered, which
            // takes the data it registered with.
            let job: extern "C-unwind" fn(usize) = unsafe { std::mem::transmute(function) };
            super::enter(self, super::Caller::at(position), || job(data))?;
        }
        let allocated = crate::object::live::take_unreported_allocations();
        if allocated > 0 {
            let hooks: Vec<(Value, usize, usize)> = ALLOCATION_HOOKS.with(|hooks| {
                hooks
                    .borrow()
                    .iter()
                    .filter(|hook| hook.enabled)
                    .map(|hook| (hook.trace, hook.function, hook.data))
                    .collect()
            });
            FIRING_ALLOCATION.store(true, Ordering::SeqCst);
            let fired = (|| -> Result<(), crate::error::MetorexError> {
                for _ in 0..allocated {
                    for (trace, function, data) in &hooks {
                        // SAFETY: the address is the hook C handed
                        // `rb_tracepoint_new`, which takes the TracePoint and
                        // its data.
                        let hook: extern "C-unwind" fn(Value, usize) =
                            unsafe { std::mem::transmute(*function) };
                        super::enter(self, super::Caller::at(position), || hook(*trace, *data))?;
                    }
                }
                Ok(())
            })();
            FIRING_ALLOCATION.store(false, Ordering::SeqCst);
            fired?;
        }
        Ok(())
    }

    /// Write each frame running at its depth, with the line it is at, and
    /// the depth itself. Depth zero is the code the program started in, and
    /// a frame's line and file are those of the call the frame above it
    /// made, the innermost frame's being where the interpreter is now. A
    /// depth whose frame is the one written there before keeps its object.
    fn write_running_frame(&mut self, position: Position) {
        let depth = self.call_stack.len();
        if depth + 1 > FRAME_SLOTS {
            return;
        }
        let identity = |slot: usize| match slot {
            0 => (0, 0, 0),
            _ => self.call_stack[slot - 1].identity(),
        };
        let first_changed = WRITTEN_FOR.with(|written| {
            let written = written.borrow();
            (0..=depth)
                .find(|slot| {
                    written.get(*slot).map(|held| held.identity) != Some(identity(*slot))
                        || FRAMES[*slot].load(Ordering::Acquire) == 0
                })
                .unwrap_or(depth + 1)
        });
        for (slot, above) in self.call_stack.iter().enumerate() {
            LINES[slot].store(above.call_line().unwrap_or(0), Ordering::Release);
        }
        LINES[depth].store(position.line, Ordering::Release);
        if first_changed <= depth {
            self.write_changed_frames(position, first_changed);
        }
        WRITTEN_FOR.with(|written| written.borrow_mut().truncate(depth + 1));
        DEPTH.store(depth + 1, Ordering::Release);
    }

    /// Write the frame object at each depth from `first_changed` up, whose
    /// frame differs from the one written there before.
    fn write_changed_frames(&mut self, position: Position, first_changed: usize) {
        let depth = self.call_stack.len();
        let current_file = self.current_source_file.as_deref().map(str::to_string);
        let below = WRITTEN_FOR.with(|written| {
            first_changed
                .checked_sub(1)
                .and_then(|slot| written.borrow().get(slot).copied())
        });
        let (mut used, mut lined_up) = below.map_or((0, true), |slot| (slot.used, slot.lined_up));
        let mut written = Vec::with_capacity(depth + 1 - first_changed);
        let mut definition_lines = Vec::with_capacity(depth + 1 - first_changed);
        for slot in first_changed..=depth {
            let mut definition_line = None;
            let identity = match slot {
                0 => (0, 0, 0),
                _ => {
                    let frame = &self.call_stack[slot - 1];
                    if frame.runs_a_method_body() {
                        definition_line = self.definition_line_of(frame, &mut used, &mut lined_up);
                    }
                    frame.identity()
                }
            };
            definition_lines.push(definition_line);
            written.push(Written {
                identity,
                used,
                lined_up,
            });
        }
        // The running methods line up with the method frames only when each
        // frame found its own and none is left over.
        let lined_up = lined_up && used == self.running_methods.len();
        for (slot, definition_line) in (first_changed..=depth).zip(definition_lines) {
            let definition_line = definition_line.filter(|_| lined_up);
            let (line, path) = if slot < depth {
                let above = &self.call_stack[slot];
                (
                    above.call_line().unwrap_or(0),
                    above
                        .source_file()
                        .map(str::to_string)
                        .or_else(|| current_file.clone()),
                )
            } else {
                (position.line, current_file.clone())
            };
            let label = if slot == 0 {
                "<main>".to_string()
            } else {
                crate::vm::native_functions::frame_label_at(&[&self.call_stack[slot - 1]], 0)
            };
            // The code the program started in reads as a frame of its own
            // only where no frame stands for it.
            let frame = if slot == 1 && label == "<main>" {
                0
            } else {
                // A file's own code starts at its first line.
                let first_line = if label == "<main>" || label == "<top (required)>" {
                    1
                } else {
                    definition_line.unwrap_or(line)
                };
                self.frame_object(label, path, first_line)
            };
            FRAMES[slot].store(frame, Ordering::Release);
        }
        WRITTEN_FOR.with(|held| {
            let mut held = held.borrow_mut();
            held.truncate(first_changed);
            held.extend(written);
        });
    }

    /// The line the `def` of the method `frame` runs is on. A plain call's
    /// frame holds its method, and takes the running method at `used` when
    /// it is that method. Every other method frame takes the running method
    /// at `used`, and with none there the frames no longer line up.
    fn definition_line_of(
        &self,
        frame: &crate::vm::CallFrame,
        used: &mut usize,
        lined_up: &mut bool,
    ) -> Option<u32> {
        let running = self.running_methods.get(*used);
        match frame.plain_method() {
            Some(method) => {
                if running.is_some_and(|record| std::rc::Rc::ptr_eq(&record.method, method)) {
                    *used += 1;
                }
                definition_line(method)
            }
            None => match running {
                Some(record) => {
                    *used += 1;
                    definition_line(&record.method)
                }
                None => {
                    *lined_up = false;
                    None
                }
            },
        }
    }
}

impl VirtualMachine {
    /// The frame object for `label` written in `path`, made the first time,
    /// when the frame was at `first_line`.
    fn frame_object(&mut self, label: String, path: Option<String>, first_line: u32) -> Value {
        let key = (label.clone(), path.clone());
        if let Some(held) = FRAME_OBJECTS.with(|held| held.borrow().get(&key).copied()) {
            return held;
        }
        let made = Object::array(vec![Object::string(label.clone())]);
        self.freeze_object(&made);
        let value = to_value(&made);
        super::collection::rb_gc_register_mark_object(value);
        FRAME_OBJECTS.with(|held| held.borrow_mut().insert(key, value));
        DETAILS.with(|held| {
            held.borrow_mut().insert(
                value,
                FrameDetails {
                    label,
                    path,
                    first_line,
                },
            )
        });
        value
    }
}

/// The line a method's `def` is on, when it has one.
fn definition_line(method: &crate::object::Method) -> Option<u32> {
    method
        .source_location
        .as_ref()
        .and_then(|location| u32::try_from(location.line).ok())
}
