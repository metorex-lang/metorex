// The elements an argument stands for, and the positions a
// subscript names.

use super::*;
use crate::object::{OptionView, View};

impl VirtualMachine {
    /// The elements of an argument that stands for an array: one as it is, and
    /// anything else through `to_ary`.
    /// One index that must fit a machine word, counted from the end when
    /// negative. A value too large for one is a RangeError, which is what
    /// Ruby raises before it looks at the array.
    pub(crate) fn machine_index(
        &mut self,
        value: &Object,
        length: i64,
        position: Position,
    ) -> Result<i64, MetorexError> {
        let index = match value.view() {
            View::Int(index) => index,
            // A Float past the width of a machine word names no index at all.
            View::Float(index)
                if !(-9.223_372_036_854_776e18..9.223_372_036_854_776e18).contains(&index) =>
            {
                let message = crate::vm::errors::float_out_of_range_of_integer(index);
                return Err(crate::vm::errors::simple_exception(
                    "RangeError",
                    &message,
                    position,
                ));
            }
            View::Float(index) => index as i64,
            _ => {
                let wide = self.coerce_integer_argument(value, position)?;
                let Ok(index) = i64::try_from(&wide) else {
                    return Err(crate::vm::errors::simple_exception(
                        "RangeError",
                        "bignum too big to convert into 'long'",
                        position,
                    ));
                };
                index
            }
        };
        Ok(if index < 0 { index + length } else { index })
    }

    /// The start and length a Range names over `length` elements, with a
    /// negative bound counted from the end.
    pub(crate) fn range_bounds(
        &mut self,
        range: &Object,
        length: i64,
        position: Position,
    ) -> Result<(i64, i64), MetorexError> {
        let View::Range {
            start,
            end,
            exclusive,
            ..
        } = range.view()
        else {
            return Ok((0, 0));
        };
        let first = match start.view() {
            View::Nil => 0,
            _ => self.machine_index(start, length, position)?,
        };
        let last = match end.view() {
            View::Nil => length - 1,
            _ => {
                let resolved = self.machine_index(end, length, position)?;
                if exclusive { resolved - 1 } else { resolved }
            }
        };
        Ok((first, last.saturating_sub(first).saturating_add(1).max(0)))
    }

    /// One index into an array of `length` elements, counted from the end when
    /// negative and coerced through `to_int` when it is not already an
    /// Integer.
    pub(crate) fn index_from(
        &mut self,
        value: &Object,
        length: i64,
        position: Position,
    ) -> Result<i64, MetorexError> {
        let index: i64 = match value.view() {
            View::Int(index) => index,
            View::Float(index) => index as i64,
            _ => self
                .coerce_integer_argument(value, position)?
                .try_into()
                .unwrap_or(i64::MAX),
        };
        Ok(if index < 0 { index + length } else { index })
    }

    /// The elements an argument to `zip` stands for: an Array, something that
    /// answers `to_ary`, or failing that anything that can be walked with
    /// `each`. An object with neither is refused the way Ruby refuses it.
    /// The values one `zip` argument lines up against, taking at most
    /// `wanted` of them so an endless walk still ends.
    pub(crate) fn zip_column(
        &mut self,
        value: &Object,
        wanted: usize,
        position: Position,
    ) -> Result<Vec<Object>, MetorexError> {
        if let View::Array(elements) = value.view() {
            return Ok(elements.borrow().to_vec());
        }
        if self.answers_to(value, "to_ary", position)?
            && let View::Array(elements) = self
                .send_to_object(value.clone(), "to_ary", vec![], position)?
                .view()
        {
            return Ok(elements.borrow().to_vec());
        }
        if self.answers_to(value, "each", position)? {
            let walk = self.send_to_object(
                value.clone(),
                "to_enum",
                vec![Object::symbol("each".to_string())],
                position,
            )?;
            // `first` stops the walk as soon as it has enough, which is what
            // lets an endless walk be zipped against a finite array.
            let taken =
                self.send_to_object(walk, "first", vec![Object::Int(wanted as i64)], position)?;
            if let View::Array(elements) = taken.view() {
                return Ok(elements.borrow().to_vec());
            }
            return Ok(Vec::new());
        }
        let named = match value.view() {
            View::Bool(true) => "TrueClass".to_string(),
            View::Bool(false) => "FalseClass".to_string(),
            View::Nil => "NilClass".to_string(),
            _ => self.builtins().class_of(value).ruby_name().to_string(),
        };
        let message = format!("wrong argument type {} (must respond to :each)", named);
        Err(crate::vm::errors::simple_exception(
            "TypeError",
            &message,
            position,
        ))
    }

    pub(crate) fn coerce_to_array(
        &mut self,
        value: &Object,
        position: Position,
    ) -> Result<Vec<Object>, MetorexError> {
        if let View::Array(elements) = value.view() {
            return Ok(elements.borrow().to_vec());
        }
        // An instance of an Array subclass already is an Array, so its
        // elements are taken directly rather than through `to_ary`.
        if let Some(View::Array(elements)) =
            crate::vm::native_methods::array_subclass_value(value).view()
        {
            return Ok(elements.borrow().to_vec());
        }
        let refuse = |vm: &mut Self| {
            let message = format!(
                "no implicit conversion of {} into Array",
                vm.builtins().class_of(value).name()
            );
            crate::vm::errors::simple_exception("TypeError", &message, position)
        };
        if !self.responds_to(value, "to_ary") {
            return Err(refuse(self));
        }
        match self
            .send_to_object(value.clone(), "to_ary", vec![], position)?
            .view()
        {
            View::Array(elements) => Ok(elements.borrow().to_vec()),
            _ => Err(refuse(self)),
        }
    }
}

/// One index into an array, counted from the end when negative, and None when
/// it names no element at all.
pub(crate) fn normalize_index(value: &Object, length: i64) -> Option<usize> {
    let index = match value.view() {
        View::Int(index) => index,
        View::Float(index) => index as i64,
        _ => return None,
    };
    let index = if index < 0 { index + length } else { index };
    if index < 0 || index >= length {
        return None;
    }
    Some(index as usize)
}
