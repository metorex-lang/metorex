// Building a Method from the parameter list it was written with.

use super::*;
use crate::object::{Seldom, Signature};

/// Build a Method from a parameter list, handling positional, variadic,
/// keyword, block, and default parameters. Shared by the FunctionDef arms in
/// `apply_class_body` (i.e. `def` inside `Class.new do ... end`) so they pick
/// up the same parameter modes as the MethodDef path.
pub(crate) fn build_method_from_params(
    name: String,
    parameters: &[crate::ast::Parameter],
    body: impl Into<crate::ast::Body>,
    refinements: Vec<crate::vm::core::RefinementEntry>,
    nesting: crate::object::Nesting,
) -> Method {
    let param_names: Vec<String> = parameters
        .iter()
        .filter(|p| !p.is_named_keyword && !p.is_keyword && !p.is_block)
        .map(|p| p.name.clone())
        .collect();
    let keyword_parameters: Vec<(String, Option<Expression>)> = parameters
        .iter()
        .filter(|p| p.is_named_keyword)
        .map(|p| (p.name.clone(), p.default_value.as_deref().cloned()))
        .collect();
    let block_parameter = parameters
        .iter()
        .find(|p| p.is_block)
        .map(|p| p.name.clone());
    let default_parameters: Vec<(usize, Expression)> = parameters
        .iter()
        .filter(|p| !p.is_named_keyword && !p.is_keyword && !p.is_block)
        .enumerate()
        .filter_map(|(i, p)| p.default_value.as_deref().cloned().map(|dv| (i, dv)))
        .collect();
    let variadic_param = parameters
        .iter()
        .filter(|p| !p.is_named_keyword && !p.is_keyword && !p.is_block)
        .enumerate()
        .find(|(_, p)| p.is_variadic)
        .map(|(i, p)| (i, p.name.clone()));
    let mut m = Method::new(name, param_names, body);
    m.signature = Seldom::holding(Signature {
        default_parameters,
        keyword_parameters,
        keyword_rest_parameter: parameters
            .iter()
            .find(|p| p.is_keyword)
            .map(|p| p.name.clone()),
        block_parameter,
        variadic_param,
    });
    if !refinements.is_empty() {
        m.provenance.captured_refinements = refinements;
    }
    m.captured_nesting = nesting;
    m
}
