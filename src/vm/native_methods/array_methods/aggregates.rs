// The smallest, largest and how many, and the sets two arrays make.

use super::*;
use crate::object::{OptionView, View};

impl VirtualMachine {
    /// The smallest, largest and how many, and the sets two arrays make.
    pub(crate) fn call_array_aggregate_method(
        &mut self,
        receiver: &Object,
        array_rc: &Rc<RefCell<crate::object::ArrayItems>>,
        method_name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        match method_name {
            // `count` answers how many elements there are, how many equal the
            // argument, or how many the block answers for.
            "count" => {
                if arguments.len() > 1 {
                    return Err(method_argument_error(
                        method_name,
                        1,
                        arguments.len(),
                        position,
                    ));
                }
                if let Some(wanted) = arguments.first() {
                    self.warn_unused_block(position)?;
                    let elements = array_rc.borrow().to_vec();
                    let mut counted = 0;
                    for element in &elements {
                        if self.elements_equal(element, wanted, position)? {
                            counted += 1;
                        }
                    }
                    return Ok(Some(Object::Int(counted)));
                }
                let viewed = self.pending_block.take();
                let Some(View::Block(block)) = viewed.view() else {
                    return Ok(Some(Object::Int(array_rc.borrow().len() as i64)));
                };
                let mut counted = 0;
                let mut index = 0;
                while let Some(element) = element_at(array_rc, index) {
                    index += 1;
                    let verdict = self.execute_block_callable(block, vec![element], position)?;
                    if verdict.is_truthy() {
                        counted += 1;
                    }
                }
                Ok(Some(Object::Int(counted)))
            }
            // `sum` adds the elements, or what the block answers for each, to
            // the starting value: whole numbers and Rationals exactly, Floats
            // with Kahan-Babuska compensation, and anything else with `+`.
            // Numbers are added without consulting a program's own Integer#+
            // or Float#+.
            "sum" => {
                if arguments.len() > 1 {
                    return Err(crate::vm::errors::argument_count_error(
                        crate::vm::errors::Arity::Range(0, 1),
                        arguments.len(),
                        position,
                    ));
                }
                let viewed = self.pending_block.take();
                let block = match viewed.view() {
                    Some(View::Block(block)) => Some(Rc::clone(block)),
                    _ => None,
                };
                let mut total = arguments.first().cloned().unwrap_or(Object::Int(0));
                let mut adding_with_plus = !is_exact_number(&total);
                let mut floats = match total.view() {
                    View::Float(value) => Some(CompensatedSum::new(value)),
                    _ => None,
                };
                adding_with_plus &= floats.is_none();
                let mut index = 0;
                while let Some(element) = element_at(array_rc, index) {
                    index += 1;
                    let element = match &block {
                        Some(block) => {
                            self.execute_block_callable(block, vec![element], position)?
                        }
                        None => element,
                    };
                    if let Some(running) = floats.as_mut() {
                        if let View::Float(value) = element.view() {
                            running.add(value);
                            continue;
                        }
                        if is_exact_number(&element) {
                            let value = exact_number_as_float(&element);
                            running.add(value);
                            continue;
                        }
                        // Past a value that is not a number, the rest are
                        // added with `+` to the Float so far.
                        total = Object::Float(running.total);
                        floats = None;
                        adding_with_plus = true;
                    } else if !adding_with_plus && let View::Float(value) = element.view() {
                        let mut running = CompensatedSum::new(exact_number_as_float(&total));
                        running.add(value);
                        floats = Some(running);
                        continue;
                    }
                    let exact = !adding_with_plus && is_exact_number(&element);
                    adding_with_plus = !exact;
                    let built_in = if exact {
                        self.builtin_number_operator("+", total.clone(), element.clone(), position)
                    } else {
                        None
                    };
                    total = match built_in {
                        Some(added) => added?,
                        None => self.send_to_object(total, "+", vec![element], position)?,
                    };
                }
                Ok(Some(match floats {
                    Some(running) => Object::Float(running.total + running.compensation),
                    None => total,
                }))
            }
            // `take_while` keeps the leading run the block answers for, and
            // `drop_while` answers what is left after it.
            "take_while" | "drop_while" => {
                if !arguments.is_empty() {
                    return Err(method_argument_error(
                        method_name,
                        0,
                        arguments.len(),
                        position,
                    ));
                }
                let viewed = self.pending_block.take();
                let Some(View::Block(block)) = viewed.view() else {
                    return self
                        .make_enumerator(receiver, method_name, arguments, position)
                        .map(Some);
                };
                let mut taken = Vec::new();
                let mut index = 0;
                while let Some(element) = element_at(array_rc, index) {
                    let verdict =
                        self.execute_block_callable(block, vec![element.clone()], position)?;
                    if !verdict.is_truthy() {
                        break;
                    }
                    taken.push(element);
                    index += 1;
                }
                if method_name == "take_while" {
                    return Ok(Some(Object::array(taken)));
                }
                let rest = array_rc.borrow()[index.min(array_rc.borrow().len())..].to_vec();
                Ok(Some(Object::array(rest)))
            }
            // `union`, `intersection`, and `difference` fold the matching
            // operator over every argument, so each one is coerced and matched
            // the same way `|`, `&`, and `-` are.
            "union" | "intersection" | "difference" => {
                let operator = match method_name {
                    "union" => crate::ast::BinaryOp::BitwiseOr,
                    "intersection" => crate::ast::BinaryOp::BitwiseAnd,
                    _ => crate::ast::BinaryOp::Subtract,
                };
                // With no arguments each answers a copy, which for `union` and
                // `intersection` has its duplicates dropped.
                let mut folded = if arguments.is_empty() && method_name != "difference" {
                    let elements = array_rc.borrow().to_vec();
                    let mut unique = Vec::new();
                    for element in &elements {
                        if !self.contains_eql(&unique, element, position)? {
                            unique.push(element.clone());
                        }
                    }
                    Object::array(unique)
                } else {
                    Object::array(array_rc.borrow().to_vec())
                };
                for argument in arguments {
                    folded = self.evaluate_binary_operation(
                        &operator,
                        folded,
                        argument.clone(),
                        position,
                    )?;
                }
                Ok(Some(folded))
            }
            // `fetch(index)` raises when the index names no element, unless a
            // default value or a block says what to answer instead.
            "fetch" => {
                if arguments.is_empty() || arguments.len() > 2 {
                    return Err(method_argument_error(
                        method_name,
                        1,
                        arguments.len(),
                        position,
                    ));
                }
                // The block is set aside first, since coercing the index runs
                // `to_int` on an object of the program's own, which would
                // otherwise take the block for itself.
                let viewed = self.pending_block.take();
                let block = match viewed.view() {
                    Some(View::Block(block)) => Some(block),
                    _ => None,
                };
                let index: i64 = self
                    .coerce_integer_argument(&arguments[0], position)?
                    .try_into()
                    .unwrap_or(i64::MAX);
                let length = array_rc.borrow().len() as i64;
                let resolved = if index < 0 { index + length } else { index };
                // A block wins over a default value, and Ruby says so whether
                // or not the index names an element.
                if block.is_some() && arguments.len() == 2 {
                    let message = format!(
                        "{}block supersedes default value argument\n",
                        self.warning_prefix(0, position)
                    );
                    self.warn_through_warning_module(message, position)?;
                }
                if resolved >= 0 && resolved < length {
                    return Ok(Some(array_rc.borrow()[resolved as usize].clone()));
                }
                if let Some(block) = block {
                    return self
                        .execute_block_callable(block, vec![arguments[0].clone()], position)
                        .map(Some);
                }
                if let Some(fallback) = arguments.get(1) {
                    return Ok(Some(fallback.clone()));
                }
                let message = format!(
                    "index {} outside of array bounds: {}...{}",
                    index, -length, length
                );
                Err(crate::vm::errors::simple_exception(
                    "IndexError",
                    &message,
                    position,
                ))
            }
            // `fetch_values(*indexes)` fetches each one, so a missing index
            // raises unless the block says what to answer for it.
            "fetch_values" => {
                let viewed = self.pending_block.take();
                let block = match viewed.view() {
                    Some(View::Block(block)) => Some(block),
                    _ => None,
                };
                let mut fetched = Vec::with_capacity(arguments.len());
                for wanted in arguments {
                    let index: i64 = self
                        .coerce_integer_argument(wanted, position)?
                        .try_into()
                        .unwrap_or(i64::MAX);
                    let length = array_rc.borrow().len() as i64;
                    let resolved = if index < 0 { index + length } else { index };
                    if resolved >= 0 && resolved < length {
                        fetched.push(array_rc.borrow()[resolved as usize].clone());
                        continue;
                    }
                    let Some(block) = &block else {
                        let message = format!(
                            "index {} outside of array bounds: {}...{}",
                            index, -length, length
                        );
                        return Err(crate::vm::errors::simple_exception(
                            "IndexError",
                            &message,
                            position,
                        ));
                    };
                    let block = Rc::clone(block);
                    fetched.push(self.execute_block_callable(
                        &block,
                        vec![wanted.clone()],
                        position,
                    )?);
                }
                Ok(Some(Object::array(fetched)))
            }
            _ => Ok(None),
        }
    }
}

/// Whether `value` is a whole number or a Rational, which `Array#sum` adds
/// exactly.
fn is_exact_number(value: &Object) -> bool {
    matches!(value.view(), View::Int(_) | View::BigInt(_))
        || crate::vm::native_methods::rational_parts(value).is_some()
}

/// A whole number or Rational as the Float it rounds to.
fn exact_number_as_float(value: &Object) -> f64 {
    if let View::Int(held) = value.view() {
        return held as f64;
    }
    let (numerator, denominator) = crate::vm::native_methods::rational_parts(value)
        .unwrap_or_else(|| (value.as_big_integer().unwrap_or_default(), 1.into()));
    crate::vm::native_methods::exact_ratio(&numerator, &denominator)
}

/// A running Float total with the rounding error Kahan-Babuska summation
/// adds back at the end. An infinity or a NaN takes over the total.
struct CompensatedSum {
    total: f64,
    compensation: f64,
}

impl CompensatedSum {
    fn new(total: f64) -> Self {
        Self {
            total,
            compensation: 0.0,
        }
    }

    fn add(&mut self, value: f64) {
        if self.total.is_nan() {
            return;
        }
        if value.is_nan() {
            self.total = value;
            return;
        }
        if value.is_infinite() {
            self.total = if self.total.is_infinite()
                && value.is_sign_negative() != self.total.is_sign_negative()
            {
                f64::NAN
            } else {
                value
            };
            return;
        }
        if self.total.is_infinite() {
            return;
        }
        let running = self.total + value;
        self.compensation += if self.total.abs() >= value.abs() {
            (self.total - running) + value
        } else {
            (value - running) + self.total
        };
        self.total = running;
    }
}
