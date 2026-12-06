// Copying a string, and replacing what a pattern matches in it.

use super::*;
use crate::object::{OptionView, View};

impl VirtualMachine {
    /// Copying a string, and replacing what a pattern matches in it.
    pub(crate) fn call_string_substitution_method(
        &mut self,
        receiver: &Object,
        string_value: &Rc<crate::object::StringValue>,
        method_name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        match method_name {
            "dup" => {
                if !arguments.is_empty() {
                    return Err(method_argument_error(
                        method_name,
                        0,
                        arguments.len(),
                        position,
                    ));
                }
                // The copy is written in the same encoding, and reads what
                // it holds the same way.
                let made = string_value.copy_of();
                // A copy of a packed string names the same run of text,
                // which is what lets `unpack` read a pointer out of it.
                made.set_pointer(string_value.pointer());
                Ok(Some(Object::String(std::rc::Rc::new(made))))
            }
            // `scan` walks every match of a pattern. Without capture
            // groups each match is the text it matched, and with them each is
            // the array of what the groups took.
            "scan" => {
                if arguments.len() != 1 {
                    return Err(method_argument_error(
                        method_name,
                        1,
                        arguments.len(),
                        position,
                    ));
                }
                self.prepare_pattern_argument(arguments.first(), receiver, position)?;
                let (pattern, flags) = match pattern_of(&arguments[0]) {
                    Some(held) => held,
                    None => {
                        let needle = self.string_needle(method_name, &arguments[0], position)?;
                        (crate::regexp::escape(&needle.as_str()), String::new())
                    }
                };
                // `\G` asks each match to begin where the one before it ended,
                // so the walk stops at the first gap.
                let (anchored, source) =
                    match crate::vm::native_methods::regexp_methods::previous_match_split(&pattern)
                    {
                        Some((before, after)) if before.is_empty() => (true, after),
                        _ => (false, pattern.clone()),
                    };
                let Some(compiled) =
                    crate::vm::native_methods::regexp_methods::compile(&source, &flags)
                else {
                    return Err(crate::vm::errors::simple_exception(
                        "RegexpError",
                        &format!("invalid pattern: /{}/", source),
                        position,
                    ));
                };
                let text = string_value.as_str().to_string();
                self.walking_text(&text, |vm, subject| {
                    let groups = compiled.group_count() - 1;
                    let mut found: Vec<Object> = Vec::new();
                    // Where each match began, so the walk can report it as the
                    // last match while the block runs.
                    let mut reached: Vec<usize> = Vec::new();
                    let read = crate::vm::native_methods::regexp_methods::read_subject(
                        subject,
                        string_value.encoding_name(),
                    );
                    let mut cursor = 0usize;
                    while let Some(captured) = compiled.captures_in(&read, subject, cursor) {
                        let Some(whole) = captured.get(0) else { break };
                        if anchored && whole.start() != cursor {
                            break;
                        }
                        reached.push(whole.start());
                        // What a match took is written in the encoding of the
                        // String it was found in.
                        let piece =
                            |text: &str| Object::String(Rc::new(string_value.spelled_like(text)));
                        if groups == 0 {
                            found.push(piece(whole.as_str()));
                        } else {
                            let taken: Vec<Object> = (1..=groups)
                                .map(|index| match captured.get(index) {
                                    Some(held) => piece(held.as_str()),
                                    None => Object::Nil,
                                })
                                .collect();
                            found.push(Object::array(taken));
                        }
                        if whole.end() > whole.start() {
                            cursor = whole.end();
                            continue;
                        }
                        // An empty match moves on by one character, and the one at
                        // the very end closes the walk.
                        if whole.end() >= subject.len() {
                            break;
                        }
                        cursor = read.next_start(whole.end());
                    }
                    let last = reached.last().copied();
                    let answer = match vm.pending_block.take().view() {
                        Some(View::Block(block)) => {
                            for (index, item) in found.into_iter().enumerate() {
                                // `$~` and the readings taken from it name the
                                // match the block is being handed.
                                let at = reached.get(index).copied().unwrap_or(0);
                                vm.regexp_match_data_in(
                                    &source, &flags, subject, at, None, position,
                                )?;
                                // A match with groups arrives as one Array, which
                                // a block of several parameters spreads out.
                                vm.execute_block_callable(block, vec![item], position)?;
                            }
                            receiver.clone()
                        }
                        _ => Object::array(found),
                    };
                    // The walk leaves the last match behind it, whatever the block
                    // matched while it ran.
                    match last {
                        Some(at) => {
                            vm.regexp_match_data_in(&source, &flags, subject, at, None, position)?;
                        }
                        None => {
                            vm.globals_mut().set(
                                crate::vm::native_methods::regexp_methods::LAST_MATCH,
                                Object::Nil,
                            );
                        }
                    }
                    Ok(Some(answer))
                })
            }
            // A pattern is matched against characters, so a string whose
            // bytes spell nothing has nothing to match against.
            "gsub" | "sub" if !holds_valid_text(string_value) => {
                Err(broken_text_error(string_value, position))
            }
            "gsub" | "sub" => {
                self.prepare_pattern_argument(arguments.first(), receiver, position)?;
                let text = string_value.as_str().to_string();
                self.walking_text(&text, |vm, subject| {
                    vm.substitute(
                        receiver,
                        string_value,
                        subject,
                        method_name,
                        arguments,
                        position,
                    )
                })
                .map(Some)
            }

            "empty?" => {
                if !arguments.is_empty() {
                    return Err(method_argument_error(
                        method_name,
                        0,
                        arguments.len(),
                        position,
                    ));
                }
                Ok(Some(Object::Bool(string_value.byte_len() == 0)))
            }
            _ => Ok(None),
        }
    }
}
