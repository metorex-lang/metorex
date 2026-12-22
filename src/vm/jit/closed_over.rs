//! A bare name machine code reads with `GetIdentifier` in a block whose
//! body binds no name but its own locals, when the block closed over a
//! local of that name the time the body was compiled, is read from the
//! cell it shares with that local, at the place among the closed-over
//! names the site found it last, while the block holds those same names.

use crate::object::View;
use crate::vm::VirtualMachine;
use crate::vm::bytecode_runner::UnitRun;
use std::cell::Cell;

/// Where among the names a block closed over one `GetIdentifier` found
/// its name last, with the identity of those names.
#[derive(Default)]
pub(super) struct ClosedOverSite {
    found: Cell<Option<(u64, usize)>>,
}

impl VirtualMachine {
    /// Read the `GetIdentifier` at `at` from the cell the block running
    /// shares for its name, unless the value there is a method or a native
    /// function, which a read calls. Whether it was read so.
    pub(super) fn read_shared_cell(
        &self,
        site: &ClosedOverSite,
        run: &mut UnitRun,
        at: usize,
    ) -> bool {
        let unit = run.unit();
        let (to, name) = unit.instructions[at]
            .identifier_read()
            .expect("a closed-over local is read only at a GetIdentifier");
        let name = unit.names[usize::from(name)].text.as_str();
        let read = self.environment().read_captured(|captured| {
            let index = match site.found.get() {
                Some((names, index)) if names == captured.identity() => index,
                _ => {
                    let index = captured.get_index_of(name)?;
                    site.found.set(Some((captured.identity(), index)));
                    index
                }
            };
            let (held_name, cell) = captured.get_index(index)?;
            debug_assert_eq!(held_name, name, "a closed-over name keeps its place");
            let value = cell.borrow().clone();
            (!matches!(value.view(), View::Method(_) | View::NativeFunction(_))).then_some(value)
        });
        let Some(value) = read else {
            return false;
        };
        run.set_register(usize::from(to), value);
        true
    }
}

/// Whether the bare name `name` reads, in a unit that binds no name but
/// its own locals, is one the block running closed over and does not bind
/// itself, holding neither a method nor a native function.
pub(super) fn closed_over_now(vm: &VirtualMachine, name: &str) -> bool {
    vm.environment()
        .read_closed_over(name, |captured, bound_here| {
            let cell = captured.get(name).filter(|_| !bound_here)?;
            let value = cell.borrow();
            (!matches!(value.view(), View::Method(_) | View::NativeFunction(_))).then_some(())
        })
        .is_some()
}
