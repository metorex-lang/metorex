//! Call frame tracking for the Metorex virtual machine.
//!
//! This module provides call frame information used for debugging and stack traces.

use std::cell::OnceCell;
use std::rc::Rc;

/// What kind of code a frame is running, which is what `__callee__` and
/// `__method__` walk the stack to find.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameKind {
    /// A method activation. `callee` is the name the method was called by,
    /// which differs from `defined` when the method was reached by an alias.
    Method { callee: Rc<str>, defined: Rc<str> },
    /// A block body, which reports the method that encloses it.
    Block,
    /// A class body or a loaded file, where no method is running at all.
    Boundary,
}

/// Where a frame was entered from.
#[derive(Debug, Clone)]
enum FrameLocation {
    /// A location written out, with the line read off its end once.
    Written {
        text: Box<str>,
        line: Option<u32>,
    },
    At {
        line: u32,
        column: u32,
    },
}

impl FrameLocation {
    /// The location `text` writes out, with the line it ends with.
    fn written(text: String) -> Self {
        let mut parts = text.rsplit(':');
        let line = parts
            .next()
            .and_then(|last| last.parse().ok().or_else(|| parts.next()?.parse().ok()));
        FrameLocation::Written {
            text: text.into_boxed_str(),
            line,
        }
    }
}

/// A frame's name and kind, or the method and class they are made from
/// when first read.
#[derive(Debug, Clone)]
enum Naming {
    Made(Rc<str>, FrameKind),
    Later {
        method: Rc<crate::object::Method>,
        class: Rc<crate::class::Class>,
        on_a_module: bool,
        made: OnceCell<Box<(Rc<str>, FrameKind)>>,
    },
}

/// Call frame information stored on the VM call stack for debugging.
#[derive(Debug, Clone)]
pub struct CallFrame {
    /// Human-readable frame identifier (method/function name), with what
    /// the frame is running. Shared, so a method's frames reuse the one
    /// name the method caches.
    naming: Naming,
    /// Optional source location ("file:line") to aid debugging.
    location: Option<FrameLocation>,
    /// The file the call site sits in, when known. `location` carries only a
    /// line and column, so this is what names the file for a backtrace.
    source_file: Option<Rc<str>>,
    /// How many blocks deep the frame sits inside the scope it names. Zero
    /// where the frame runs the scope itself rather than a block written in
    /// it, which is what tells `foo` from `block in foo`.
    block_depth: u32,
    /// Where the code a frame other than a plain call's was written, when
    /// it says.
    scoping: Option<Rc<Scoping>>,
    /// The scope that was current when the frame was pushed.
    entering_scope: Option<crate::environment::Standing>,
    /// What the running-code record of a plain method entered without one
    /// would hold, until a trace switched on while it runs gives it one.
    unrecorded: Option<UnrecordedBody>,
}

/// Where the code a frame runs was written, which a block frame and some
/// others carry and a plain call's frame reads from its method.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scoping {
    /// The scope the block this frame runs was written in, for a block frame.
    written_in: Option<Rc<str>>,
    /// The class path of the module the running method was defined in, for
    /// a method frame or a block written in one. None for a singleton
    /// method.
    owner_path: Option<Rc<str>>,
    /// The class or module the method a block frame was written in was
    /// defined on.
    owner_class: Option<Rc<crate::class::Class>>,
    /// What a backtrace names the frame, where that is not its name.
    label: Option<Rc<str>>,
}

/// What a plain method's body entered without a running-code record sets
/// aside for one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UnrecordedBody {
    /// How many running-code records stood when the body was entered.
    pub(crate) records_below: u32,
    /// How many native calls were running when the body was entered.
    pub(crate) native_calls_before: u32,
}

impl CallFrame {
    /// Create a new call frame description for a block body.
    pub fn new(name: impl Into<Rc<str>>, location: Option<String>) -> Self {
        Self {
            naming: Naming::Made(name.into(), FrameKind::Block),
            location: location.map(FrameLocation::written),
            source_file: None,
            block_depth: 1,
            scoping: None,
            entering_scope: None,
            unrecorded: None,
        }
    }

    /// Create a frame for a method activation.
    pub fn method(
        name: impl Into<Rc<str>>,
        location: Option<String>,
        callee: impl Into<Rc<str>>,
        defined: impl Into<Rc<str>>,
    ) -> Self {
        Self {
            naming: Naming::Made(
                name.into(),
                FrameKind::Method {
                    callee: callee.into(),
                    defined: defined.into(),
                },
            ),
            location: location.map(FrameLocation::written),
            source_file: None,
            block_depth: 0,
            scoping: None,
            entering_scope: None,
            unrecorded: None,
        }
    }

    /// Create a frame for a call of `method` found on `class`, made on a
    /// class or module itself when `on_a_module` says so, named the first
    /// time a backtrace or anything else reads its name.
    pub fn method_named_later(
        method: Rc<crate::object::Method>,
        class: Rc<crate::class::Class>,
        on_a_module: bool,
    ) -> Self {
        Self {
            naming: Naming::Later {
                method,
                class,
                on_a_module,
                made: OnceCell::new(),
            },
            location: None,
            source_file: None,
            block_depth: 0,
            scoping: None,
            entering_scope: None,
            unrecorded: None,
        }
    }

    /// The frame's name and what it is running.
    fn naming(&self) -> (&Rc<str>, &FrameKind) {
        match &self.naming {
            Naming::Made(name, kind) => (name, kind),
            Naming::Later {
                method,
                class,
                on_a_module,
                made,
            } => {
                let (name, kind) = &**made.get_or_init(|| {
                    let (callee, name, defined) = crate::vm::method_execution::frame_names_for(
                        method,
                        class,
                        &method.name,
                        *on_a_module,
                    );
                    Box::new((name, FrameKind::Method { callee, defined }))
                });
                (name, kind)
            }
        }
    }

    /// Create a frame for a class body or a loaded file.
    pub fn boundary(name: impl Into<Rc<str>>) -> Self {
        Self {
            naming: Naming::Made(name.into(), FrameKind::Boundary),
            location: None,
            source_file: None,
            block_depth: 0,
            scoping: None,
            entering_scope: None,
            unrecorded: None,
        }
    }

    /// Set the part of the frame's scoping `field` picks to `value`, making
    /// the scoping only for a value to hold.
    fn set_scoping<T>(&mut self, value: Option<T>, field: fn(&mut Scoping) -> &mut Option<T>) {
        match (&mut self.scoping, value) {
            (Some(scoping), value) => *field(Rc::make_mut(scoping)) = value,
            (None, None) => {}
            (scoping @ None, Some(value)) => {
                *field(Rc::make_mut(scoping.get_or_insert_with(Rc::default))) = Some(value);
            }
        }
    }

    /// The scoping a frame for a block with these places would carry,
    /// made once for the block's frames to share.
    pub(crate) fn block_scoping(
        written_in: Option<&Rc<str>>,
        owner_path: Option<&Rc<str>>,
        owner_class: Option<&Rc<crate::class::Class>>,
    ) -> Option<Rc<Scoping>> {
        (written_in.is_some() || owner_path.is_some() || owner_class.is_some()).then(|| {
            Rc::new(Scoping {
                written_in: written_in.cloned(),
                owner_path: owner_path.cloned(),
                owner_class: owner_class.cloned(),
                label: None,
            })
        })
    }

    /// Carry `scoping` as the frame's, in place of what it held.
    pub(crate) fn scoped(mut self, scoping: Option<Rc<Scoping>>) -> Self {
        self.scoping = scoping;
        self
    }

    /// Name the frame in backtraces by `label` when there is one.
    pub fn labeled(mut self, label: Option<Rc<str>>) -> Self {
        self.set_scoping(label, |scoping| &mut scoping.label);
        self
    }

    /// Note that the frame's body runs without a running-code record, and
    /// what one would hold.
    pub(crate) fn unrecorded(mut self, unrecorded: Option<UnrecordedBody>) -> Self {
        self.unrecorded = unrecorded;
        self
    }

    /// Whether the frame's body runs without a running-code record.
    pub(crate) fn runs_unrecorded(&self) -> bool {
        self.unrecorded.is_some()
    }

    /// What the frame's body set aside for a running-code record, leaving
    /// it marked as holding one.
    pub(crate) fn take_unrecorded(&mut self) -> Option<UnrecordedBody> {
        self.unrecorded.take()
    }

    /// What a backtrace names the frame, where that is not its name.
    pub fn label(&self) -> Option<&str> {
        match &self.naming {
            Naming::Later { method, .. } => method.provenance.block_label.as_deref(),
            Naming::Made(..) => self.scoping.as_ref()?.label.as_deref(),
        }
    }

    /// What this frame is running.
    pub fn kind(&self) -> &FrameKind {
        self.naming().1
    }

    /// The method a plain call's frame runs, which it names once read.
    pub(crate) fn plain_method(&self) -> Option<&Rc<crate::object::Method>> {
        match &self.naming {
            Naming::Later { method, .. } => Some(method),
            Naming::Made(..) => None,
        }
    }

    /// What tells this frame's name and kind from another's without making
    /// its name: the method and class a plain call's frame names itself
    /// from, or the name another frame holds, with the block depth.
    pub(crate) fn identity(&self) -> (usize, usize, u32) {
        match &self.naming {
            Naming::Made(name, _) => (name.as_ptr() as usize, 0, self.block_depth),
            Naming::Later { method, class, .. } => (
                Rc::as_ptr(method) as usize,
                Rc::as_ptr(class) as usize,
                self.block_depth,
            ),
        }
    }

    /// Whether the frame runs a method's own body rather than a block in
    /// it, read from a plain call's method without making its name.
    pub(crate) fn runs_a_method_body(&self) -> bool {
        self.block_depth == 0
            && match &self.naming {
                Naming::Later { .. } => true,
                Naming::Made(_, kind) => matches!(kind, FrameKind::Method { .. }),
            }
    }

    /// The class a plain call's frame found its method on.
    pub(crate) fn plain_class(&self) -> Option<&Rc<crate::class::Class>> {
        match &self.naming {
            Naming::Later { class, .. } => Some(class),
            Naming::Made(..) => None,
        }
    }

    /// Whether a plain call's frame was made on a class or module itself.
    pub(crate) fn plain_on_a_module(&self) -> bool {
        matches!(
            self.naming,
            Naming::Later {
                on_a_module: true,
                ..
            }
        )
    }

    /// Return the frame name.
    pub fn name(&self) -> &str {
        self.naming().0
    }

    /// Return the optional source location.
    pub fn location(&self) -> Option<std::borrow::Cow<'_, str>> {
        self.location.as_ref().map(|location| match location {
            FrameLocation::Written { text, .. } => std::borrow::Cow::Borrowed(&**text),
            FrameLocation::At { line, column } => {
                std::borrow::Cow::Owned(format!("{line}:{column}"))
            }
        })
    }

    /// The line the frame was entered from, when the frame records one.
    pub fn call_line(&self) -> Option<u32> {
        match self.location.as_ref()? {
            FrameLocation::At { line, .. } => Some(*line),
            FrameLocation::Written { line, .. } => *line,
        }
    }

    /// Record the file the call site sits in.
    /// Record where the frame was entered from, which is what pairs a
    /// backtrace entry with the frame that made the call.
    pub fn with_location(mut self, location: Option<String>) -> Self {
        self.location = location.map(FrameLocation::written);
        self
    }

    /// Record that the frame was entered from `line` and `column`, which
    /// `location` writes out as `line:column` when it is read.
    pub fn entered_at(mut self, line: usize, column: usize) -> Self {
        self.location = Some(FrameLocation::At {
            line: line as u32,
            column: column as u32,
        });
        self
    }

    pub fn with_source_file(mut self, source_file: Option<impl Into<Rc<str>>>) -> Self {
        self.source_file = source_file.map(Into::into);
        self
    }

    /// The file the call site sits in, when it was recorded.
    pub fn source_file(&self) -> Option<&str> {
        self.source_file.as_deref()
    }

    /// Say the frame runs a block written `depth` blocks inside the scope it
    /// names.
    pub fn nested_in_a_block(mut self, depth: u32) -> Self {
        self.block_depth = depth;
        self
    }

    /// How many blocks deep the frame sits inside the scope it names.
    pub fn block_depth(&self) -> u32 {
        self.block_depth
    }

    /// Say which scope the block this frame runs was written in.
    pub fn written_in_scope(mut self, scope: Option<impl Into<Rc<str>>>) -> Self {
        self.set_scoping(scope.map(Into::into), |scoping| &mut scoping.written_in);
        self
    }

    /// The scope the block this frame runs was written in.
    pub fn written_in(&self) -> Option<&str> {
        self.scoping.as_ref()?.written_in.as_deref()
    }

    /// `written_in`, shared rather than borrowed.
    pub fn written_in_shared(&self) -> Option<&Rc<str>> {
        self.scoping.as_ref()?.written_in.as_ref()
    }

    /// `name`, shared rather than borrowed.
    pub fn shared_name(&self) -> Rc<str> {
        Rc::clone(self.naming().0)
    }

    /// Say which module the running method was defined in, by class path.
    pub fn owned_by(mut self, owner_path: Option<impl Into<Rc<str>>>) -> Self {
        self.set_scoping(owner_path.map(Into::into), |scoping| {
            &mut scoping.owner_path
        });
        self
    }

    pub fn owned_by_class(mut self, owner_class: Option<Rc<crate::class::Class>>) -> Self {
        self.set_scoping(owner_class, |scoping| &mut scoping.owner_class);
        self
    }

    /// The class or module the method a block frame was written in was
    /// defined on.
    pub fn owner_class(&self) -> Option<&Rc<crate::class::Class>> {
        self.scoping.as_ref()?.owner_class.as_ref()
    }

    /// The class path of the module the running method was defined in. A
    /// plain call's frame reads it from its method when asked. A singleton
    /// method has none.
    pub fn owner_path(&self) -> Option<Rc<str>> {
        if let Some(path) = self
            .scoping
            .as_ref()
            .and_then(|scoping| scoping.owner_path.as_ref())
        {
            return Some(Rc::clone(path));
        }
        let method = self.plain_method()?;
        let owner = method
            .owner_class
            .as_ref()
            .filter(|owner| !owner.is_singleton_class())?;
        method.body_facts.owner_path(owner)
    }

    /// Record where the code making the call stood when the frame was
    /// pushed.
    pub(crate) fn entered_from(&mut self, standing: crate::environment::Standing) {
        self.entering_scope = Some(standing);
    }

    /// Where the code that made the call stood when the frame was pushed.
    pub(crate) fn entering_scope(&self) -> Option<&crate::environment::Standing> {
        self.entering_scope.as_ref()
    }
}

/// The line a body of `method` called from `call_line` opens on: where the
/// method was written, when it was written in a file.
pub(crate) fn line_opened_on(method: &crate::object::Method, call_line: usize) -> usize {
    method
        .source_location
        .as_ref()
        .filter(|written| written.filename.is_some())
        .map_or(call_line, |written| written.line)
}
