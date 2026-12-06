// The Enumerator a method answers when it is called without the
// block it walks with.

use super::*;
use crate::object::{OptionView, View};

impl VirtualMachine {
    /// The Enumerator a method answers when it is called without the block it
    /// would have yielded to. It remembers the receiver and the call, so
    /// walking it runs the method with a block of the Enumerator's own.
    pub(crate) fn make_enumerator(
        &mut self,
        receiver: &Object,
        method_name: &str,
        arguments: &[Object],
        position: crate::lexer::Position,
    ) -> Result<Object, crate::error::MetorexError> {
        // The size an Enumerator reports without walking it, which for a
        // collection is how many elements it holds. A search reports none,
        // since how far it runs depends on what it finds.
        let counted = !matches!(method_name, "rindex" | "index" | "find_index");
        let size = match receiver.view() {
            View::Array(elements) if counted => Object::Int(elements.borrow().len() as i64),
            // A Hash counts its pairs, not the entries it keeps for itself.
            View::Dict(entries) if counted => Object::Int(
                entries
                    .borrow()
                    .keys()
                    .filter(|key| !crate::vm::native_methods::hash_methods::is_internal_key(key))
                    .count() as i64,
            ),
            _ => Object::Nil,
        };
        self.enumerator_over(
            receiver.clone(),
            method_name,
            arguments.to_vec(),
            size,
            position,
        )
    }

    /// What the prelude's `Enumerator.over(receiver, method_name, arguments,
    /// size)` answers, made without running it.
    pub(crate) fn enumerator_over(
        &mut self,
        receiver: Object,
        method_name: &str,
        arguments: Vec<Object>,
        size: Object,
        position: crate::lexer::Position,
    ) -> Result<Object, crate::error::MetorexError> {
        let viewed = self.globals().get("Enumerator");
        let Some(View::Class(enumerator)) = viewed.view() else {
            return Err(crate::error::MetorexError::runtime_error(
                "Enumerator is not defined",
                crate::vm::utils::position_to_location(position),
            ));
        };
        let made = crate::object::Instance::new(Rc::clone(enumerator));
        {
            let mut held = made.borrow_mut();
            held.set_program_var("receiver".to_string(), receiver);
            held.set_program_var(
                "method_name".to_string(),
                Object::symbol(method_name.to_string()),
            );
            held.set_program_var("arguments".to_string(), Object::array(arguments));
            held.set_program_var("size".to_string(), size);
            held.set_program_var("position".to_string(), Object::Int(0));
            held.set_program_var("generator".to_string(), Object::Nil);
        }
        Ok(Object::Instance(made))
    }

    /// Whether an object answers to a name, asking it with `respond_to?` when
    /// it is one of the program's own, since its answer may be written rather
    /// than declared.
    pub(crate) fn answers_to(
        &mut self,
        held: &Object,
        name: &str,
        position: crate::lexer::Position,
    ) -> Result<bool, crate::error::MetorexError> {
        if self.responds_to(held, name) {
            return Ok(true);
        }
        if !matches!(held.view(), View::Instance(_)) {
            return Ok(false);
        }
        // Ruby asks after a private method too when it is looking for the
        // one that converts, so the second argument is passed. A
        // `respond_to?` written to take one argument alone is asked again
        // without it.
        let asked = self.send_to_object(
            held.clone(),
            "respond_to?",
            vec![Object::symbol(name.to_string()), Object::Bool(true)],
            position,
        );
        let answer = match asked {
            Ok(answer) => answer,
            Err(_) => self.send_to_object(
                held.clone(),
                "respond_to?",
                vec![Object::symbol(name.to_string())],
                position,
            )?,
        };
        Ok(answer.is_truthy())
    }
}

/// A string cut from another is in the same encoding, so an answer still
/// carrying the encoding a fresh literal gets is retagged with the
/// receiver's. A method that named an encoding of its own keeps it.
pub(crate) fn carry_string_encoding(
    receiver: &Object,
    method_name: &str,
    answer: Option<Object>,
) -> Option<Object> {
    // A method that pads with a string of its own works out which encoding
    // the two have in common, as `sub` and `gsub` do with what replaces a
    // match, `encode` is named an encoding outright, `inspect` writes its
    // answer in the encoding answers are written in, and `scrub` builds its
    // answer from bytes in the string's own encoding, as `chars` does with
    // each character, so each is already tagged.
    if matches!(
        method_name,
        "center"
            | "ljust"
            | "rjust"
            | "+"
            | "encode"
            | "inspect"
            | "sub"
            | "gsub"
            | "scrub"
            | "chars"
    ) {
        return answer;
    }
    let View::String(source) = receiver.view() else {
        return answer;
    };
    let held = source.encoding_name();
    if held == crate::object::string_value::DEFAULT_ENCODING && !source.holds_bytes() {
        return answer;
    }
    let carry = |derived: &crate::object::StringValue| {
        if derived.encoding_name() != crate::object::string_value::DEFAULT_ENCODING
            || derived.holds_bytes()
        {
            return;
        }
        derived.set_encoding(held);
        // Characters that stand for bytes go on standing for bytes in
        // whatever the method made out of them.
        if source.holds_bytes() {
            derived.mark_bytes();
        }
    };
    match answer.view() {
        Some(View::String(derived)) => carry(derived),
        // The pieces a string was cut into read the way the whole one did.
        // A split around a separator hands that separator back as it was
        // written, so its own reading stands.
        Some(View::Array(pieces)) if !matches!(method_name, "partition" | "rpartition") => {
            for piece in pieces.borrow().iter() {
                if let View::String(derived) = piece.view() {
                    carry(derived);
                }
            }
        }
        _ => {}
    }
    answer
}
