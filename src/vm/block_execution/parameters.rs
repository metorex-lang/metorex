// Binding the parameters a block was written with to the
// arguments it was handed.

use super::*;
use crate::object::{OptionView, View};

/// Bind block parameters to arguments, handling `*args` (variadic) and
/// `&block` (block) prefixes in parameter names. `defaults` carries
/// default-value expressions keyed by index into `params`; they evaluate
/// in the block's fresh scope when the corresponding argument is missing.
/// Bind one block parameter. A `|(a, b)|` group spreads the value it is given
/// across the names in the group, filling nil where the array is shorter.
fn define_block_param(
    vm: &mut VirtualMachine,
    param: &str,
    value: Object,
) -> Result<(), MetorexError> {
    // The parameter a block takes because its body reads a bare `it` binds
    // that name without declaring it: `local_variables` does not report it,
    // and an `it` already in scope keeps its meaning.
    if param == crate::object::IMPLICIT_IT_PARAM {
        if vm.environment().get("it").is_none() || vm.environment().name_is_only_hoisted("it") {
            vm.environment_mut().define_hidden("it".to_string(), value);
        }
        return Ok(());
    }
    // A numbered parameter binds its name without declaring it, the same
    // way the implicit `it` does, and so does the value a `for` loop hands
    // its targets.
    if crate::parser::names_a_numbered_parameter(param)
        || param == crate::ast::for_loop::FOR_LOOP_VALUE
    {
        vm.environment_mut().define_hidden(param.to_string(), value);
        return Ok(());
    }
    let Some(names) = param.strip_prefix(crate::object::DESTRUCTURED_GROUP_PREFIX) else {
        vm.environment_mut().define_named(param, value);
        return Ok(());
    };
    bind_group_names(vm, names, value)
}

/// The names a destructuring group holds, split at the commas that stand
/// outside any nested group.
fn group_parts(names: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut held = String::new();
    let mut depth = 0usize;
    for letter in names.chars() {
        match letter {
            '(' => {
                depth += 1;
                held.push(letter);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                held.push(letter);
            }
            ',' if depth == 0 => parts.push(std::mem::take(&mut held)),
            _ => held.push(letter),
        }
    }
    if !held.is_empty() {
        parts.push(held);
    }
    parts
}

/// Spread one value across the names of a destructuring group. A group may
/// hold groups of its own, and one name may take whatever the others leave.
pub(crate) fn bind_group_names(
    vm: &mut VirtualMachine,
    names: &str,
    value: Object,
) -> Result<(), MetorexError> {
    // Anything but an Array is asked for `to_ary`, and what that answers
    // spreads across the names. A value that answers none has nothing to
    // spread: the first name that is not a splat takes it, the splats take
    // nothing, and the rest are nil.
    let (spread, spreads) = match vm.block_argument_spread(&value, Position::new(0, 0, 0))? {
        Some(elements) => (elements, true),
        None => (vec![value.clone()], false),
    };
    let parts = group_parts(names);
    let star_at = parts.iter().position(|part| part.starts_with('*'));
    let first_named = parts.iter().position(|part| !part.starts_with('*'));
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        // Everything the named parts do not take goes to the starred one.
        let taken = if !spreads {
            if Some(index) == first_named {
                value.clone()
            } else if Some(index) == star_at {
                // With no name beside it, the splat is what takes the value.
                if first_named.is_none() {
                    Object::array(vec![value.clone()])
                } else {
                    Object::array(Vec::new())
                }
            } else {
                Object::Nil
            }
        } else {
            match star_at {
                Some(star) if index == star => {
                    let after = parts.len() - index - 1;
                    let upto = spread.len().saturating_sub(after).max(index);
                    Object::array(spread.get(index..upto).unwrap_or(&[]).to_vec())
                }
                Some(star) if index > star => {
                    // The names after the splat take the last values, and
                    // where there are too few they start right after the
                    // names before the splat and run out into nil.
                    let after = parts.len() - star - 1;
                    let from = spread.len().saturating_sub(after).max(star);
                    spread
                        .get(from + index - star - 1)
                        .cloned()
                        .unwrap_or(Object::Nil)
                }
                _ => spread.get(index).cloned().unwrap_or(Object::Nil),
            }
        };
        match part
            .strip_prefix('(')
            .and_then(|rest| rest.strip_suffix(')'))
        {
            Some(nested) => bind_group_names(vm, nested, taken)?,
            None => {
                let name = part.strip_prefix('*').unwrap_or(part);
                if name.is_empty() {
                    continue;
                }
                vm.environment_mut().define_named(name, taken);
            }
        }
    }
    Ok(())
}

/// Bind a running block's `params` to `arguments`, into the block's frame
/// when each takes the argument in its place.
#[inline(always)]
/// Bind each of `arguments` to the parameter in its place, keeping the
/// emptied list for the next block call.
fn bind_one_to_one(vm: &mut VirtualMachine, params: &[String], mut arguments: Vec<Object>) {
    vm.environment_mut()
        .bind_block_parameters(params, &mut arguments);
    vm.pending_block = None;
    if vm.spare_block_arguments.len() < SPARE_BLOCK_ARGUMENT_LISTS {
        arguments.clear();
        vm.spare_block_arguments.push(arguments);
    }
}

/// How many emptied argument lists the machine keeps for block calls.
const SPARE_BLOCK_ARGUMENT_LISTS: usize = 16;

impl VirtualMachine {
    /// A list holding `element` alone, to hand a block, from the lists
    /// earlier block calls emptied when there is one.
    pub(crate) fn block_arguments_of(&mut self, element: Object) -> Vec<Object> {
        let mut arguments = self.spare_block_arguments.pop().unwrap_or_default();
        arguments.push(element);
        arguments
    }
}

pub(crate) fn bind_block_arguments(
    vm: &mut VirtualMachine,
    params: &[String],
    defaults: &[(usize, crate::ast::Expression)],
    arguments: Vec<Object>,
) -> Result<(), MetorexError> {
    if binds_one_to_one(params, defaults, &arguments) {
        bind_one_to_one(vm, params, arguments);
        return Ok(());
    }
    bind_block_params(vm, params, defaults, arguments, Position::new(0, 0, 0))
}

pub(crate) fn bind_block_params(
    vm: &mut VirtualMachine,
    params: &[String],
    defaults: &[(usize, crate::ast::Expression)],
    arguments: Vec<Object>,
    position: Position,
) -> Result<(), MetorexError> {
    if binds_one_to_one(params, defaults, &arguments) {
        bind_one_to_one(vm, params, arguments);
        return Ok(());
    }
    // A keyword declared without a default has to be given, and a call that
    // leaves one out is refused the way a method's would be.
    let mut missing_keywords: Vec<String> = Vec::new();
    // The keywords a call passed that the block names no parameter for,
    // which it refuses when it takes no `**rest` either.
    let mut unknown_keywords: Vec<Object> = Vec::new();
    // A trailing keyword-argument hash feeds the `name:` parameters, and
    // what is left over is bound by position.
    let keyword_params: Vec<String> = params
        .iter()
        .filter(|param| param.starts_with(crate::object::KEYWORD_PARAM_PREFIX))
        .cloned()
        .collect();
    // `|**rest|` takes whatever keywords the named ones leave.
    let keyword_rest: Option<String> = params
        .iter()
        .find(|param| param.starts_with("**") && *param != crate::object::NO_KEYWORDS_PARAM)
        .map(|param| param.trim_start_matches('*').to_string());
    let mut arguments = arguments;
    // `**empty` passes no keywords at all, so it leaves nothing to bind.
    if matches!(arguments.last().view(), Some(View::Dict(entries))
        if passed_as_keywords(entries) && keyword_entries_are_empty(entries))
    {
        arguments.pop();
    }
    if !keyword_params.is_empty() || keyword_rest.is_some() {
        // Only a hash passed as keywords feeds them. One passed by position
        // stays a positional argument.
        let named = match arguments.last().view() {
            Some(View::Dict(entries)) if passed_as_keywords(entries) => {
                let taken = entries.borrow().clone();
                arguments.pop();
                taken
            }
            _ => Default::default(),
        };
        if keyword_rest.is_none() {
            unknown_keywords = named
                .keys()
                .filter(|key| !crate::vm::native_methods::hash_methods::is_internal_key(key))
                .filter(|key| {
                    !key.strip_prefix(':').is_some_and(|name| {
                        keyword_params.iter().any(|param| {
                            param.strip_prefix(crate::object::KEYWORD_PARAM_PREFIX) == Some(name)
                        })
                    })
                })
                .map(|key| crate::vm::native_methods::hash_methods::reconstruct_key(&named, key))
                .collect();
        }
        if let Some(rest_name) = &keyword_rest
            && !rest_name.is_empty()
        {
            let declared: std::collections::HashSet<String> = keyword_params
                .iter()
                .map(|param| {
                    format!(
                        ":{}",
                        param
                            .strip_prefix(crate::object::KEYWORD_PARAM_PREFIX)
                            .unwrap_or(param)
                    )
                })
                .collect();
            let rest: crate::object::HashEntries = named
                .iter()
                .filter(|(name, _)| {
                    !declared.contains(name.as_str())
                        && name.as_str() != crate::vm::param_binding::KWARGS_MARKER
                })
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect();
            vm.environment_mut().define(
                rest_name.clone(),
                Object::Dict(std::rc::Rc::new(std::cell::RefCell::new(rest))),
            );
        }
        for param in &keyword_params {
            let name = param
                .strip_prefix(crate::object::KEYWORD_PARAM_PREFIX)
                .unwrap_or(param)
                .to_string();
            let given = named
                .get(format!(":{}", name).as_str())
                .or_else(|| named.get(name.as_str()))
                .cloned();
            let value = match given {
                Some(value) => value,
                // A keyword the call left out takes its default. A lambda
                // declaring none refuses the call, the way a method does.
                None => {
                    let index = params
                        .iter()
                        .position(|declared| declared == param)
                        .unwrap_or(usize::MAX);
                    match defaults.iter().find(|(at, _)| *at == index) {
                        Some((_, default)) => vm.evaluate_expression(default)?,
                        // A keyword declared without a default has to be
                        // given, whether the block is a lambda or a proc.
                        None => {
                            missing_keywords.push(name);
                            continue;
                        }
                    }
                }
            };
            vm.environment_mut().define(name, value);
        }
    }
    // A `**kwargs` parameter takes no positional value, so it is left out of
    // the positional binding entirely.
    let positional = |param: &&String| {
        !param.starts_with("**") && !param.starts_with(crate::object::KEYWORD_PARAM_PREFIX)
    };
    let kept: std::borrow::Cow<'_, [String]> = if params.iter().all(|param| positional(&param)) {
        std::borrow::Cow::Borrowed(params)
    } else {
        std::borrow::Cow::Owned(params.iter().filter(positional).cloned().collect())
    };
    let params: &[String] = &kept;
    let block_idx = params.iter().position(|p| p.starts_with('&'));
    bind_positional_params(vm, params, defaults, arguments)?;

    // A `&name` parameter takes the block the call was handed, which is nil
    // when it was handed none.
    if let Some(bi) = block_idx {
        let name = params[bi].trim_start_matches('&').to_string();
        if !name.is_empty() {
            let given = vm.pending_block.take().unwrap_or(Object::Nil);
            vm.environment_mut().define(name, given);
        }
    } else {
        // A block that takes no block of its own lets go of the one it was
        // handed, so the first call in its body is not handed it instead.
        vm.pending_block = None;
    }
    if !missing_keywords.is_empty() {
        let named = missing_keywords
            .iter()
            .map(|name| format!(":{name}"))
            .collect::<Vec<_>>()
            .join(", ");
        let plural = if missing_keywords.len() == 1 {
            "keyword"
        } else {
            "keywords"
        };
        return Err(crate::vm::errors::simple_exception(
            "ArgumentError",
            &format!("missing {plural}: {named}"),
            position,
        ));
    }
    if !unknown_keywords.is_empty() {
        let mut named = Vec::with_capacity(unknown_keywords.len());
        for key in &unknown_keywords {
            named.push(vm.get_inspect_representation(key, position)?);
        }
        let plural = if named.len() == 1 {
            "keyword"
        } else {
            "keywords"
        };
        return Err(crate::vm::errors::simple_exception(
            "ArgumentError",
            &format!("unknown {plural}: {}", named.join(", ")),
            position,
        ));
    }
    Ok(())
}

/// Whether each of `params` is a plain name without a default that takes
/// the argument in its place, with as many arguments as parameters and no
/// keywords among them, which the general binding would bind the same way.
fn binds_one_to_one(
    params: &[String],
    defaults: &[(usize, crate::ast::Expression)],
    arguments: &[Object],
) -> bool {
    params.len() == arguments.len()
        && defaults.is_empty()
        && !matches!(arguments.last().view(), Some(View::Dict(entries)) if passed_as_keywords(entries))
        && params
            .iter()
            .all(|param| is_plain_name(param) && !param.starts_with('_'))
}

/// Bind the positional parameters the way a proc does. The required ones
/// before any optional one or the splat take the first values, the required
/// ones after take the next, the optional ones take what is left in order,
/// and the splat takes the rest. With too few values the later required
/// parameters are nil, and with too many and no splat the extra are dropped.
fn bind_positional_params(
    vm: &mut VirtualMachine,
    params: &[String],
    defaults: &[(usize, crate::ast::Expression)],
    mut arguments: Vec<Object>,
) -> Result<(), MetorexError> {
    let has_default = |index: usize| defaults.iter().any(|(at, _)| *at == index);
    let positional: Vec<(usize, &String)> = params
        .iter()
        .enumerate()
        .filter(|(_, param)| !param.starts_with('&'))
        .collect();
    let splat_at = positional
        .iter()
        .position(|(_, param)| param.starts_with('*'));
    let optional_count = positional
        .iter()
        .filter(|(index, _)| has_default(*index))
        .count();
    let first_optional = positional.iter().position(|(index, _)| has_default(*index));
    let pre_count = [first_optional, splat_at]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(positional.len());
    let post_count =
        positional.len() - pre_count - optional_count - usize::from(splat_at.is_some());
    if splat_at.is_none() {
        arguments.truncate(pre_count + optional_count + post_count);
    }
    let beyond_required = arguments.len().saturating_sub(pre_count + post_count);
    let mut for_optionals = beyond_required.min(optional_count);
    let splat_count = beyond_required - for_optionals;
    // Every parameter is a local of the block before any default runs, so a
    // default that reads its own parameter reads nil.
    if !defaults.is_empty() {
        for (_, param) in &positional {
            if is_plain_name(param) {
                vm.environment_mut().define_named(param, Object::Nil);
            }
        }
    }
    let mut cursor = 0usize;
    let mut bound = std::collections::HashSet::new();
    for (slot, (index, param)) in positional.iter().enumerate() {
        let value = if Some(slot) == splat_at {
            let rest = arguments
                .get(cursor..cursor + splat_count)
                .unwrap_or(&[])
                .to_vec();
            cursor += splat_count;
            Object::array(rest)
        } else if has_default(*index) && for_optionals == 0 {
            let default = defaults
                .iter()
                .find(|(at, _)| at == index)
                .map(|(_, default)| default)
                .expect("the parameter has a default");
            vm.evaluate_expression(default)?
        } else {
            if has_default(*index) {
                for_optionals -= 1;
            }
            let value = arguments.get(cursor).cloned().unwrap_or(Object::Nil);
            cursor += 1;
            value
        };
        let name = param.trim_start_matches('*');
        if name.is_empty() {
            continue;
        }
        // `|_, _|` may repeat a name that starts with an underscore, and the
        // first one binds.
        if name.starts_with('_') && !bound.insert(name.to_string()) {
            continue;
        }
        if Some(slot) == splat_at {
            vm.environment_mut().define_named(name, value);
        } else {
            define_block_param(vm, param, value)?;
        }
    }
    Ok(())
}

/// Whether a block parameter is a plain name, rather than a group, a splat,
/// or the name an implicit or numbered parameter binds.
pub(crate) fn is_plain_name(param: &str) -> bool {
    !param.is_empty()
        && param
            .chars()
            .all(|letter| letter.is_alphanumeric() || letter == '_')
        && !crate::parser::names_a_numbered_parameter(param)
}

impl VirtualMachine {
    /// The values a lone argument spreads into across a block's parameters:
    /// an Array's elements, or what `to_ary` answers for anything else that
    /// answers it. `None` leaves the argument whole.
    pub(crate) fn block_argument_spread(
        &mut self,
        value: &Object,
        position: Position,
    ) -> Result<Option<Vec<Object>>, MetorexError> {
        if let View::Array(elements) = value.view() {
            return Ok(Some(elements.borrow().to_vec()));
        }
        // An Array subclass is taken apart as the Array it is, without
        // asking it to convert.
        if let Some(View::Array(elements)) =
            crate::vm::native_methods::subclasses::array_subclass_value(value).view()
        {
            return Ok(Some(elements.borrow().to_vec()));
        }
        if !self.answers_conversion(value, "to_ary", position)? {
            return Ok(None);
        }
        match self
            .send_to_object(value.clone(), "to_ary", Vec::new(), position)?
            .view()
        {
            View::Array(elements) => Ok(Some(elements.borrow().to_vec())),
            View::Nil => Ok(None),
            answered => {
                let named = self.builtins().class_of(value).ruby_name();
                let gives = self.builtins().class_of(&answered.to_object()).ruby_name();
                Err(crate::vm::errors::simple_exception(
                    "TypeError",
                    &format!("can't convert {named} to Array ({named}#to_ary gives {gives})"),
                    position,
                ))
            }
        }
    }

    /// Whether `value` answers a conversion method such as `to_ary`. An
    /// object that defines its own `respond_to?` is asked, and one whose
    /// `method_missing` stands in for the method says so through
    /// `respond_to_missing?`.
    pub(crate) fn answers_conversion(
        &mut self,
        value: &Object,
        conversion: &str,
        position: Position,
    ) -> Result<bool, MetorexError> {
        let asked = vec![Object::symbol(conversion.to_string()), Object::Bool(true)];
        if self.defines_method(value, "respond_to?") {
            return Ok(self
                .send_to_object(value.clone(), "respond_to?", asked, position)?
                .is_truthy());
        }
        if self.responds_to(value, conversion) {
            return Ok(true);
        }
        if self.defines_method(value, "respond_to_missing?") {
            return Ok(self
                .send_to_object(value.clone(), "respond_to_missing?", asked, position)?
                .is_truthy());
        }
        Ok(false)
    }

    /// Whether `value` has `name` written in Ruby, rather than answering it
    /// natively or not at all. A method with no body stands for a native one
    /// unless the program wrote it.
    fn defines_method(&self, value: &Object, name: &str) -> bool {
        self.lookup_method(value, name).is_some_and(|(_, method)| {
            !method.is_undefined
                && (!method.body.is_empty()
                    || crate::vm::method_execution::written_by_the_program(&method))
        })
    }
}

/// `(**nil)` says the callable takes no keyword arguments at all, so a call
/// that hands it one is refused.
pub(crate) fn refuse_keywords_for_none_declared(
    block: &BlockStatement,
    arguments: &[Object],
    position: Position,
) -> Result<(), MetorexError> {
    if !block
        .parameters
        .iter()
        .any(|name| name == crate::object::NO_KEYWORDS_PARAM)
    {
        return Ok(());
    }
    if matches!(arguments.last().view(), Some(View::Dict(entries))
        if entries.borrow().contains_key(crate::vm::param_binding::KWARGS_MARKER))
    {
        return Err(crate::vm::errors::simple_exception(
            "ArgumentError",
            "no keywords accepted",
            position,
        ));
    }
    Ok(())
}

/// A lambda refuses a call that gives it the wrong number of arguments, the
/// way a method does. A splat parameter makes the upper bound open, and a
/// parameter with a default makes the lower bound smaller.
pub(crate) fn check_lambda_arity(
    block: &BlockStatement,
    arguments: &[Object],
    position: Position,
) -> Result<(), MetorexError> {
    refuse_keywords_for_none_declared(block, arguments, position)?;
    let names = block.binding_parameters();
    let positional: Vec<&String> = names
        .iter()
        .filter(|name| {
            !name.starts_with('&')
                && !name.starts_with(crate::object::KEYWORD_PARAM_PREFIX)
                && !name.starts_with("**")
        })
        .collect();
    if positional.iter().any(|name| name.starts_with('*')) {
        return Ok(());
    }
    let takes_keywords = names.iter().any(|name| {
        name.starts_with(crate::object::KEYWORD_PARAM_PREFIX) || name.starts_with("**")
    });
    let given = if takes_keywords && matches!(arguments.last().view(), Some(View::Dict(_))) {
        arguments.len().saturating_sub(1)
    } else {
        arguments.len()
    };
    let expected = positional.len();
    let optional = block
        .parameter_defaults
        .iter()
        .filter(|(index, _)| {
            names
                .get(*index)
                .is_some_and(|name| !name.starts_with(crate::object::KEYWORD_PARAM_PREFIX))
        })
        .count();
    let required = expected.saturating_sub(optional);
    if given >= required && given <= expected {
        return Ok(());
    }
    let accepted = if required == expected {
        crate::vm::errors::Arity::Exact(expected)
    } else {
        crate::vm::errors::Arity::Range(required, expected)
    };
    Err(crate::vm::errors::argument_count_error(
        accepted, given, position,
    ))
}

/// A lambda counts its arguments the way a method does. A proc pads what is
/// missing with nil and drops what is extra, so nothing is checked for one.
pub(crate) fn strict_arity_check(
    block: &BlockStatement,
    found: usize,
    position: Position,
) -> Result<(), MetorexError> {
    if !block.is_lambda {
        return Ok(());
    }
    let parameters = block.binding_parameters();
    // A keyword parameter and a `**rest` take their values from the keyword
    // arguments, and a `&block` from the block, which the positional count
    // leaves out on both sides.
    let positional: Vec<&String> = parameters
        .iter()
        .filter(|name| {
            !name.starts_with("**")
                && !name.starts_with('&')
                && !name.starts_with(crate::object::KEYWORD_PARAM_PREFIX)
        })
        .collect();
    let defaults = block
        .parameter_defaults
        .iter()
        .filter(|(index, _)| {
            parameters.get(*index).is_some_and(|name| {
                !name.starts_with("**") && !name.starts_with(crate::object::KEYWORD_PARAM_PREFIX)
            })
        })
        .count();
    // A splat takes everything past the named parameters, so only the count
    // below it is settled. The ones before it are still required.
    let splat = positional.iter().any(|name| name.starts_with('*'));
    let expected = positional
        .iter()
        .filter(|name| !name.starts_with('*'))
        .count();
    let required = expected.saturating_sub(defaults);
    if found >= required && (splat || found <= expected) {
        return Ok(());
    }
    if block.from_symbol.is_some() {
        return Err(crate::vm::errors::simple_exception(
            "ArgumentError",
            "no receiver given",
            position,
        ));
    }
    if splat {
        return Err(crate::vm::errors::argument_count_error(
            crate::vm::errors::Arity::AtLeast(required),
            found,
            position,
        ));
    }
    let accepted = if required == expected {
        crate::vm::errors::Arity::Exact(expected)
    } else {
        crate::vm::errors::Arity::Range(required, expected)
    };
    Err(crate::vm::errors::argument_count_error(
        accepted, found, position,
    ))
}

/// A proc named by `ruby2_keywords` keeps the keyword hash its splat gathers
/// marked, so the splat can pass it on as keywords again.
pub(crate) fn marked_keyword_tail(
    block: &BlockStatement,
    mut arguments: Vec<Object>,
) -> Vec<Object> {
    if !block.flags.ruby2_keywords.get() {
        return arguments;
    }
    let Some(View::Dict(entries)) = arguments.last().view() else {
        return arguments;
    };
    if !entries
        .borrow()
        .contains_key(crate::vm::param_binding::KWARGS_MARKER)
    {
        return arguments;
    }
    let mut marked: crate::object::HashEntries = entries
        .borrow()
        .iter()
        .filter(|(key, _)| key.as_str() != crate::vm::param_binding::KWARGS_MARKER)
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    marked.insert(
        crate::vm::native_methods::hash_methods::RUBY2_KEYWORDS_KEY
            .to_string()
            .into(),
        Object::Bool(true),
    );
    arguments.pop();
    arguments.push(Object::Dict(std::rc::Rc::new(std::cell::RefCell::new(
        marked,
    ))));
    arguments
}

/// Whether a hash reached the block as keywords: written as keywords at the
/// call, or marked by `ruby2_keywords` to be passed on as them.
fn passed_as_keywords(
    entries: &std::rc::Rc<std::cell::RefCell<crate::object::HashEntries>>,
) -> bool {
    let held = entries.borrow();
    held.contains_key(crate::vm::param_binding::KWARGS_MARKER)
        || held.contains_key(crate::vm::native_methods::hash_methods::RUBY2_KEYWORDS_KEY)
}

/// Whether a keyword hash names no keyword, once its own bookkeeping entries
/// are left out.
fn keyword_entries_are_empty(
    entries: &std::rc::Rc<std::cell::RefCell<crate::object::HashEntries>>,
) -> bool {
    entries.borrow().keys().all(|key| {
        matches!(
            key.as_str(),
            crate::vm::param_binding::KWARGS_MARKER
                | crate::vm::native_methods::hash_methods::RUBY2_KEYWORDS_KEY
                | crate::vm::native_methods::hash_methods::KEY_OBJECTS_KEY
        )
    })
}
