// Expression evaluation, split by category.
//
// `dispatch` holds the small `match` over `Expression` variants in
// `evaluate_expression_inner`. Each variant delegates to a helper that lives
// in one of the sibling modules below:
//
//   - identifier: Identifier resolution (vars, methods, classes, bare `new`)
//   - calls:      Call (with bare-id self-method fallback)
//   - super_expr: Super dispatch
//   - defined:    `defined?` introspection
//   - yield_expr: yield to block
//   - literals:   String and Symbol literals, and reading an identifier
//   - vars:       SelfExpr / InstanceVariable / ClassVariable / GlobalVariable

mod calls;
pub(crate) use calls::{AUTO_INVOKED_NATIVES, CallRoute, binds_a_def_of};
mod defined;
mod dispatch;
pub(crate) use dispatch::{binary_op_method_name, literal_range_end};
mod identifier;
pub(crate) mod literals;
pub(crate) mod singleton_class_expr;
pub(crate) mod super_expr;
pub(crate) use super_expr::SuperArguments;
mod vars;
mod yield_expr;
