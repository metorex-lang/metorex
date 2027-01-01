// What a hash answers for a key it has no entry for.

use super::*;
use crate::object::View;

impl VirtualMachine {
    /// What a hash answers for a key it has no entry for.
    pub(crate) fn call_hash_default_method(
        &mut self,
        receiver: &Object,
        dict_rc: &Rc<RefCell<crate::object::HashEntries>>,
        method_name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        match method_name {
            "default_proc" => Ok(Some(
                dict_rc
                    .borrow()
                    .get(DEFAULT_PROC_KEY)
                    .cloned()
                    .unwrap_or(Object::Nil),
            )),
            "default_proc=" => {
                if self.object_is_frozen(receiver) {
                    return Err(self.frozen_modification_error(receiver, position));
                }
                if arguments.len() != 1 {
                    return Err(method_argument_error(
                        method_name,
                        1,
                        arguments.len(),
                        position,
                    ));
                }
                match arguments[0].view() {
                    View::Nil => {
                        dict_rc.borrow_mut().shift_remove(DEFAULT_PROC_KEY);
                    }
                    other => {
                        // Anything that spells itself out as a callable may
                        // be the default, and one that names its arguments
                        // strictly must take the hash and the key.
                        let held = match other {
                            View::Block(_) | View::Method(_) => arguments[0].clone(),
                            _ if self.responds_to(&arguments[0], "to_proc") => self
                                .send_to_object(
                                    arguments[0].clone(),
                                    "to_proc",
                                    vec![],
                                    position,
                                )?,
                            _ => {
                                return Err(crate::vm::errors::simple_exception(
                                    "TypeError",
                                    &format!(
                                        "wrong default_proc type {} (expected Proc)",
                                        self.builtins().class_of(&arguments[0]).ruby_name()
                                    ),
                                    position,
                                ));
                            }
                        };
                        if let View::Block(block) = held.view()
                            && block.is_lambda
                        {
                            let counted =
                                crate::vm::native_methods::method_object_methods::block_arity(
                                    block,
                                );
                            if counted != 2 {
                                return Err(crate::vm::errors::simple_exception(
                                    "TypeError",
                                    "default_proc takes two arguments (2 for 1)",
                                    position,
                                ));
                            }
                        }
                        let mut dict = dict_rc.borrow_mut();
                        // A hash answers with a default value or a default
                        // block, never both.
                        dict.shift_remove(DEFAULT_VALUE_KEY);
                        dict.insert(DEFAULT_PROC_KEY.into(), held);
                    }
                }
                Ok(Some(arguments[0].clone()))
            }
            "length" | "size" => {
                if !arguments.is_empty() {
                    return Err(method_argument_error(
                        method_name,
                        0,
                        arguments.len(),
                        position,
                    ));
                }
                let count = program_entry_count(&dict_rc.borrow());
                Ok(Some(Object::Int(count as i64)))
            }
            "[]" => {
                if arguments.len() != 1 {
                    return Err(method_argument_error(
                        method_name,
                        1,
                        arguments.len(),
                        position,
                    ));
                }
                // A subclass that writes its own `default` decides what a
                // missing key reads as, which is what Ruby asks before it
                // falls back to the default value or block.
                let found = self.hash_find_key(dict_rc, &arguments[0], position)?;
                let stored = found
                    .as_ref()
                    .and_then(|slot| dict_rc.borrow().get(slot.as_str()).cloned());
                if let Some(value) = stored {
                    return Ok(Some(value));
                }
                if found.is_none()
                    && let Some((owner, method)) = self.lookup_method(receiver, "default")
                    && !method.is_undefined
                {
                    return self
                        .invoke_method(
                            owner,
                            method,
                            receiver.clone(),
                            vec![arguments[0].clone()],
                            position,
                        )
                        .map(Some);
                }
                Ok(Some(self.evaluate_index_operation(
                    receiver.clone(),
                    arguments[0].clone(),
                    position,
                )?))
            }
            _ => Ok(None),
        }
    }
}
