//! A method body that nothing reads a local of by name, through `binding`,
//! `eval`, a block, a pattern, or a bare name, holds its locals in
//! registers after its temporaries, where `GetLocal` and `SetLocal` are
//! moves.

use crate::bytecode::instruction::Instruction;
use crate::bytecode::unit::{LocalRegisters, Unit};

/// Calls that read or write the locals of the method they are written in
/// by name, or that run code which can.
const CALLS_READING_LOCALS: &[&str] = &[
    "binding",
    "local_variables",
    "eval",
    "instance_eval",
    "class_eval",
    "module_eval",
    "send",
    "__send__",
    "public_send",
    "method",
    "public_method",
    "callcc",
    "set_trace_func",
    "trace_var",
];

/// One more than the highest register an instruction names.
const REGISTERS: usize = 1 << u8::BITS;

/// Whether `instruction` reads and writes nothing but registers, the
/// receiver, the block, and state outside the method's locals, or is a
/// read or write of a local by its slot.
fn leaves_locals_to_slots(instruction: &Instruction) -> bool {
    matches!(
        instruction,
        Instruction::Move { .. }
            | Instruction::LoadConstant { .. }
            | Instruction::LoadInteger { .. }
            | Instruction::LoadNil { .. }
            | Instruction::LoadTrue { .. }
            | Instruction::LoadFalse { .. }
            | Instruction::LoadSelf { .. }
            | Instruction::LoadSymbol { .. }
            | Instruction::NewString { .. }
            | Instruction::LoadFrozenString { .. }
            | Instruction::LoadRegex { .. }
            | Instruction::LoadFile { .. }
            | Instruction::LoadDirectory { .. }
            | Instruction::Add { .. }
            | Instruction::Subtract { .. }
            | Instruction::Multiply { .. }
            | Instruction::Divide { .. }
            | Instruction::Modulo { .. }
            | Instruction::Equal { .. }
            | Instruction::NotEqual { .. }
            | Instruction::Less { .. }
            | Instruction::LessEqual { .. }
            | Instruction::Greater { .. }
            | Instruction::GreaterEqual { .. }
            | Instruction::BinaryOperator { .. }
            | Instruction::Negate { .. }
            | Instruction::Not { .. }
            | Instruction::Positive { .. }
            | Instruction::Jump { .. }
            | Instruction::JumpIfTrue { .. }
            | Instruction::JumpIfFalse { .. }
            | Instruction::JumpIfNil { .. }
            | Instruction::Call { .. }
            | Instruction::StartArguments
            | Instruction::PushArgument { .. }
            | Instruction::SplatArgument { .. }
            | Instruction::KeywordSplatArgument { .. }
            | Instruction::BlockArgument { .. }
            | Instruction::ArgumentsToArray { .. }
            | Instruction::ResolveCall { .. }
            | Instruction::ResolveScopedCall { .. }
            | Instruction::CallResolved { .. }
            | Instruction::SafeNavigation { .. }
            | Instruction::SplatInto { .. }
            | Instruction::IndexSpread { .. }
            | Instruction::Unhoist { .. }
            | Instruction::GetLocal { .. }
            | Instruction::SetLocal { .. }
            | Instruction::GetInstanceVariable { .. }
            | Instruction::SetInstanceVariable { .. }
            | Instruction::GetConstant { .. }
            | Instruction::GetTopLevelConstant { .. }
            | Instruction::GetScopedConstant { .. }
            | Instruction::GetClassVariable { .. }
            | Instruction::SetClassVariable { .. }
            | Instruction::GetGlobal { .. }
            | Instruction::SetGlobal { .. }
            | Instruction::NewArray { .. }
            | Instruction::DuplicateArray { .. }
            | Instruction::AppendArray { .. }
            | Instruction::NewHash { .. }
            | Instruction::AddToHash { .. }
            | Instruction::NewRange { .. }
            | Instruction::ToText { .. }
            | Instruction::Interpolate { .. }
            | Instruction::Index { .. }
            | Instruction::FindBlock { .. }
            | Instruction::CallBlock { .. }
            | Instruction::ExitReturn { .. }
            | Instruction::Checkpoint
            | Instruction::CoverBranch { .. }
            | Instruction::CoverLine
            | Instruction::EnterLoop
            | Instruction::LeaveLoop
            | Instruction::BreakCheck { .. }
            | Instruction::ExitBreak { .. }
            | Instruction::ExitNext { .. }
            | Instruction::ExitRedo
            | Instruction::Raise { .. }
            | Instruction::Return { .. }
    )
}

/// Whether nothing in `unit` binds a name in the scope it runs in, apart
/// from its locals by their slots, so a bare name it reads that is none of
/// its locals is bound there only if it was bound on entry.
pub fn binds_only_its_locals(unit: &Unit) -> bool {
    unit.blocks.is_empty()
        && unit.handlers.is_empty()
        && unit.instructions.iter().all(|instruction| {
            matches!(instruction, Instruction::GetIdentifier { .. })
                || leaves_locals_to_slots(instruction)
        })
        && calls_leave_locals_alone(unit)
}

/// Whether no call `unit` makes reads or writes the locals of the scope it
/// runs in by name.
fn calls_leave_locals_alone(unit: &Unit) -> bool {
    unit.call_sites
        .iter()
        .all(|site| !site.forwards_arguments && !CALLS_READING_LOCALS.contains(&site.name.as_str()))
}

/// Whether nothing reads `unit`'s locals except by their slots, which fit
/// in few enough registers for an instruction to name.
pub fn can_hold_locals_in_registers(unit: &Unit) -> bool {
    unit.register_count + unit.locals.len() <= REGISTERS && reads_locals_only_by_slot(unit)
}

/// Whether nothing in `unit` reads one of its locals except by its slot.
fn reads_locals_only_by_slot(unit: &Unit) -> bool {
    unit.blocks.is_empty()
        && unit.handlers.is_empty()
        && unit.instructions.iter().all(leaves_locals_to_slots)
        && calls_leave_locals_alone(unit)
}

/// Hold `unit`'s locals in registers after its temporaries, once
/// `can_hold_locals_in_registers` has said it can, where `parameters` are
/// the names the body was compiled with.
pub fn hold_locals_in_registers(unit: &mut Unit, parameters: &[String]) {
    let first = unit.register_count;
    let held = |slot: u16| (first + usize::from(slot)) as u8;
    for instruction in &mut unit.instructions {
        *instruction = match *instruction {
            Instruction::GetLocal { to, slot } => Instruction::Move {
                to,
                from: held(slot),
            },
            Instruction::SetLocal { from, slot } => Instruction::Move {
                to: held(slot),
                from,
            },
            // Nothing closes over a local held in a register.
            Instruction::Unhoist { slot } => Instruction::Move {
                to: held(slot),
                from: held(slot),
            },
            other => other,
        };
    }
    let parameters = unit
        .locals
        .iter()
        .enumerate()
        .filter_map(|(slot, local)| {
            let parameter = parameters.iter().position(|name| *name == local.text)?;
            Some((slot, parameter))
        })
        .collect();
    unit.register_count = first + unit.locals.len();
    let frame_unpushed = !unit.instructions.iter().any(calls_by_name);
    let records_unpushed = unit.instructions.iter().all(reads_no_method_record);
    let running_unpushed = unit.instructions.iter().all(|instruction| {
        reads_no_method_record(instruction) || reads_only_nesting_or_block(instruction)
    });
    unit.local_registers = Some(LocalRegisters {
        first,
        parameters,
        frame_unpushed,
        records_unpushed,
        running_unpushed,
    });
}

/// Whether `instruction` reads none of the running method, the constant
/// nesting and the class-variable scope of the method it runs in. A
/// method an operator calls reads its own.
fn reads_no_method_record(instruction: &Instruction) -> bool {
    matches!(
        instruction,
        Instruction::Move { .. }
            | Instruction::LoadConstant { .. }
            | Instruction::LoadInteger { .. }
            | Instruction::LoadNil { .. }
            | Instruction::LoadTrue { .. }
            | Instruction::LoadFalse { .. }
            | Instruction::LoadSelf { .. }
            | Instruction::LoadSymbol { .. }
            | Instruction::LoadFrozenString { .. }
            | Instruction::Add { .. }
            | Instruction::Subtract { .. }
            | Instruction::Multiply { .. }
            | Instruction::Divide { .. }
            | Instruction::Modulo { .. }
            | Instruction::Equal { .. }
            | Instruction::NotEqual { .. }
            | Instruction::Less { .. }
            | Instruction::LessEqual { .. }
            | Instruction::Greater { .. }
            | Instruction::GreaterEqual { .. }
            | Instruction::Jump { .. }
            | Instruction::JumpIfTrue { .. }
            | Instruction::JumpIfFalse { .. }
            | Instruction::JumpIfNil { .. }
            | Instruction::CoverBranch { .. }
            | Instruction::Return { .. }
    )
}

/// Whether `instruction` reads a constant through the nesting of the method
/// it runs in, or yields to the block the method was given, and nothing
/// else of the method's entries. A block it yields to reads its own.
fn reads_only_nesting_or_block(instruction: &Instruction) -> bool {
    matches!(
        instruction,
        Instruction::GetConstant { .. }
            | Instruction::FindBlock { .. }
            | Instruction::CallBlock { .. }
    )
}

/// Whether `instruction` calls a method by name, which can reach code
/// reading the frame it is called from.
fn calls_by_name(instruction: &Instruction) -> bool {
    matches!(
        instruction,
        Instruction::Call { .. }
            | Instruction::ResolveCall { .. }
            | Instruction::ResolveScopedCall { .. }
            | Instruction::CallResolved { .. }
    )
}
