//! `Module#private_constant`, `Module#public_constant`, and
//! `Module#deprecate_constant`, plus the `Warning[]` category switches that
//! decide whether a deprecation warning is emitted.

use crate::class::Class;
use crate::error::MetorexError;
use crate::lexer::Position;
use crate::object::Object;
use crate::object::{OptionView, View};
use crate::vm::VirtualMachine;
use crate::vm::utils::position_to_location;
use std::rc::Rc;

impl VirtualMachine {
    /// Dispatch the constant-visibility methods for a class or module
    /// receiver. Returns `Ok(None)` when `method_name` is not one of them.
    pub(crate) fn call_constant_visibility_methods(
        &mut self,
        receiver: &Object,
        method_name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        let class_rc = match receiver.view() {
            View::Class(c) | View::Module(c) => c,
            _ => return Ok(None),
        };

        match method_name {
            "private_constant" | "public_constant" => {
                let make_private = method_name == "private_constant";
                let names = constant_names(self, method_name, arguments, position)?;
                require_own_constants(class_rc, &names, position)?;
                for name in names {
                    if make_private {
                        class_rc.mark_private_constant(name);
                    } else {
                        class_rc.unmark_private_constant(&name);
                    }
                }
                Ok(Some(Object::Nil))
            }
            "deprecate_constant" => {
                let names = constant_names(self, method_name, arguments, position)?;
                require_own_constants(class_rc, &names, position)?;
                for name in names {
                    class_rc.mark_deprecated_constant(name);
                }
                Ok(Some(receiver.clone()))
            }
            _ => Ok(None),
        }
    }

    /// Emit MRI's deprecation warning for `Owner::NAME` when the constant is
    /// marked deprecated and the `:deprecated` warning category is on.
    pub(crate) fn warn_deprecated_constant(
        &mut self,
        class_rc: &Rc<Class>,
        name: &str,
        position: Position,
    ) -> Result<(), MetorexError> {
        if !self.warning_category_enabled("deprecated") {
            return Ok(());
        }
        // The constant may be found on an ancestor, which is the class
        // that marked it and the one the warning names.
        let owner = match self.const_entry_on(class_rc, name, true, false) {
            Some((owner, _)) => owner,
            None => Rc::clone(class_rc),
        };
        if !owner.is_deprecated_constant(name) {
            return Ok(());
        }
        // Object's own constants are written `::NAME`.
        let holder = match constant_owner(&owner) {
            named if named == "Object" => String::new(),
            named => named,
        };
        let message = format!(
            "{}constant {}::{} is deprecated\n",
            self.warning_prefix(0, position),
            holder,
            name
        );
        self.warn_in_category(message, "deprecated", position)
    }

    /// `iterator?`, the old name of `block_given?`, which warns that it is
    /// deprecated when the `:deprecated` warning category is on.
    pub(crate) fn iterator_query(&mut self, position: Position) -> Object {
        if self.warning_category_enabled("deprecated") {
            let prefix = self.warning_prefix(0, position);
            self.emit_warning_to_stderr(
                &format!("{prefix}iterator? is deprecated; use block_given? instead"),
                position,
            );
        }
        Object::Bool(matches!(
            self.environment().get("block_given?").view(),
            Some(View::Bool(true))
        ))
    }

    /// Turn a warning category on, which `-w` does for the deprecation
    /// warnings a plain run keeps quiet.
    pub fn enable_warning_category(&mut self, category: &str) {
        self.set_warning_category(category, true);
    }

    /// Say whether a warning category is on, which `-W:name` and
    /// `-W:no-name` decide for a run.
    pub fn set_warning_category(&mut self, category: &str, enabled: bool) {
        if let Some(View::Module(warning) | View::Class(warning)) =
            self.globals().get("Warning").view()
        {
            warning.set_class_var(category_key(category), Object::Bool(enabled));
        }
    }

    /// `Warning[:category]` — a category no one has set reads as its own
    /// default, and one Ruby does not know reads as off.
    pub(crate) fn warning_category_enabled(&self, category: &str) -> bool {
        match self.warning_category_slot(category).view() {
            Some(View::Bool(enabled)) => enabled,
            _ => category == "experimental",
        }
    }

    /// The `Warning[:category]` value a program set, or None when it set
    /// none.
    pub(crate) fn warning_category_setting(&self, category: &str) -> Option<Object> {
        self.warning_category_slot(category)
    }

    /// The stored `Warning[:category]` value, if the `Warning` module and the
    /// category are both present.
    fn warning_category_slot(&self, category: &str) -> Option<Object> {
        match self.globals().get("Warning").view() {
            Some(View::Module(warning)) | Some(View::Class(warning)) => {
                warning.get_class_var(&held_category_key(category))
            }
            _ => None,
        }
    }

    /// `Warning[]` and `Warning[]=`. Returns `Ok(None)` for any other
    /// receiver or method so normal dispatch continues.
    pub(crate) fn call_warning_methods(
        &mut self,
        class_rc: &Rc<Class>,
        method_name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        if class_rc.name() != "Warning" {
            return Ok(None);
        }
        // `Warning[]`/`Warning[]=` are native, so they are invisible to the
        // generic `respond_to?`. Other names fall through to it.
        if matches!(method_name, "respond_to?" | "respond_to_missing?") {
            let named = match arguments.first().view() {
                Some(View::Symbol(name) | View::String(name)) => name.as_str().to_string(),
                _ => return Ok(None),
            };
            return Ok(match named.as_str() {
                "[]" | "[]=" | "categories" => Some(Object::Bool(true)),
                _ => None,
            });
        }
        // `Warning.categories` — every category Ruby knows, in the order it
        // lists them.
        if method_name == "categories" && arguments.is_empty() {
            let categories = WARNING_CATEGORIES
                .iter()
                .map(|name| Object::symbol((*name).to_string()))
                .collect();
            return Ok(Some(Object::array(categories)));
        }
        if !matches!(method_name, "[]" | "[]=") {
            return Ok(None);
        }
        let category = self.warning_category_argument(arguments.first(), position)?;
        match method_name {
            "[]" => Ok(Some(Object::Bool(self.warning_category_enabled(&category)))),
            _ => {
                let value = arguments.get(1).cloned().unwrap_or(Object::Nil);
                let enabled = crate::vm::utils::is_truthy(&value);
                class_rc.set_class_var(category_key(&category), Object::Bool(enabled));
                Ok(Some(value))
            }
        }
    }

    /// The category `Warning[]` was indexed with. Ruby takes a Symbol and
    /// nothing else, and only one it knows.
    fn warning_category_argument(
        &mut self,
        argument: Option<&Object>,
        position: Position,
    ) -> Result<String, MetorexError> {
        let Some(View::Symbol(name)) = argument.view() else {
            let given = argument.cloned().unwrap_or(Object::Nil);
            let message = format!(
                "no implicit conversion of {} into Symbol",
                crate::vm::errors::conversion_subject(&given)
            );
            return Err(MetorexError::UncaughtException {
                exception: Object::exception("TypeError", message.clone()),
                location: position_to_location(position),
                message,
            });
        };
        if !WARNING_CATEGORIES.contains(&&*name.as_str()) {
            let message = format!("unknown category: {}", name);
            return Err(MetorexError::UncaughtException {
                exception: Object::exception("ArgumentError", message.clone()),
                location: position_to_location(position),
                message,
            });
        }
        Ok(name.as_str().to_string())
    }
}

/// The categories `Warning.categories` reports, which are the only ones
/// `Warning[]` accepts.
const WARNING_CATEGORIES: &[&str] = &[
    "deprecated",
    "experimental",
    "performance",
    "strict_unused_block",
];

/// Class-variable slot backing one `Warning[]` category.
fn category_key(category: &str) -> String {
    held_category_key(category).to_string()
}

/// `category_key`, without formatting it for the categories Ruby has.
fn held_category_key(category: &str) -> std::borrow::Cow<'static, str> {
    use std::borrow::Cow;
    match category {
        "deprecated" => Cow::Borrowed("__category_deprecated"),
        "experimental" => Cow::Borrowed("__category_experimental"),
        "performance" => Cow::Borrowed("__category_performance"),
        "strict_unused_block" => Cow::Borrowed("__category_strict_unused_block"),
        _ => Cow::Owned(format!("__category_{}", category)),
    }
}

/// Name to print on the left of `::` in constant messages. Anonymous modules
/// fall back to their `#<Module:0x…>` inspect form.
fn constant_owner(class_rc: &Rc<Class>) -> String {
    let name = class_rc.ruby_name();
    if name.is_empty() {
        class_rc.inspect_name()
    } else {
        name
    }
}

/// Coerce the argument list into constant names. Every one of these methods
/// accepts any mix of Symbols and Strings.
fn constant_names(
    vm: &mut VirtualMachine,
    method_name: &str,
    arguments: &[Object],
    position: Position,
) -> Result<Vec<String>, MetorexError> {
    arguments
        .iter()
        .map(|arg| vm.coerce_method_name(arg, method_name, position))
        .collect()
}

/// Every name must be a constant of `class_rc` itself. Ruby's constant
/// visibility methods do not reach inherited constants, and name one that is
/// missing with a NameError.
fn require_own_constants(
    class_rc: &Rc<Class>,
    names: &[String],
    position: Position,
) -> Result<(), MetorexError> {
    for name in names {
        if class_rc.get_class_var(name).is_none() && class_rc.get_autoload(name).is_none() {
            let message = format!(
                "constant {}::{} not defined",
                constant_owner(class_rc),
                name
            );
            return Err(MetorexError::UncaughtException {
                exception: Object::exception("NameError", message.clone()),
                location: position_to_location(position),
                message,
            });
        }
    }
    Ok(())
}
