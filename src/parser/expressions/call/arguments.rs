// The arguments a call written with parentheses was given.

use super::*;

impl Parser<'_> {
    /// Parse function/method arguments (with parentheses)
    pub(crate) fn parse_arguments(&mut self) -> Result<Vec<Expression>, MetorexError> {
        // `held.name (value rescue other)` writes the parentheses apart from
        // the name, which makes them a group around one argument rather than
        // the argument list itself.
        let written_apart = self.previous().had_leading_space;
        if !written_apart {
            self.call_argument_depth += 1;
        }
        // A `do` inside the parentheses belongs to the call it follows there,
        // even where the call they belong to is itself an argument written
        // without parentheses, as in `expect eq(list.map do ... end)`.
        let enclosing_paren_less = std::mem::take(&mut self.paren_less_arg_depth);
        let read = self.parse_arguments_inside_parens();
        self.paren_less_arg_depth = enclosing_paren_less;
        if !written_apart {
            self.call_argument_depth -= 1;
        }
        read.map(|mut arguments| {
            crate::parser::tighten(&mut arguments);
            arguments
        })
    }

    pub(crate) fn parse_arguments_inside_parens(
        &mut self,
    ) -> Result<Vec<Expression>, MetorexError> {
        let mut arguments = Vec::new();
        self.skip_whitespace();

        if self.check(&[TokenKind::RParen]) {
            self.advance();
            return Ok(arguments);
        }

        // The `name: value` and `key => value` pairs, in the order they were
        // written, which is the order the hash they build holds them in.
        let mut pairs: Vec<(Expression, Expression)> = Vec::new();
        // Where each `**held` sat among the keyword arguments, so the two can
        // be put back in the order they were written.
        let mut splat_slots: Vec<(usize, usize)> = Vec::new();

        loop {
            self.skip_whitespace();

            // Detect keyword argument: a name followed by a Colon. A keyword
            // such as `lambda:` names one the same as an identifier does.
            if crate::parser::expressions::primary::groups::keyword_symbol_key(&self.peek().kind)
                .is_some()
                && matches!(self.peek_ahead(1).kind, TokenKind::Colon)
                && !self.peek_ahead(1).had_leading_space
            {
                let name = crate::parser::expressions::primary::groups::keyword_symbol_key(
                    &self.peek().kind,
                )
                .expect("the name was checked")
                .to_string();
                self.advance();
                let named_at = self.previous().position;
                self.advance(); // consume ':'
                self.skip_whitespace();
                // `m(a:, b:)` passes what `a` and `b` name, which is Ruby's
                // shorthand for `m(a: a, b: b)`.
                let value = if matches!(self.peek().kind, TokenKind::Comma | TokenKind::RParen) {
                    Expression::Identifier {
                        name: name.clone(),
                        position: named_at,
                    }
                } else {
                    self.parse_expression_with_assignment()?
                };
                pairs.push((symbol_key(&name, named_at), value));
            } else if matches!(self.peek().kind, TokenKind::Colon)
                && matches!(self.peek_ahead(1).kind, TokenKind::Ident(_))
                && matches!(self.peek_ahead(2).kind, TokenKind::FatArrow)
            {
                // Old-style hash arg: `:name => value`. Equivalent to `name: value`.
                let named_at = self.advance().position; // consume ':'
                let name = match self.advance().kind {
                    TokenKind::Ident(n) => n,
                    _ => unreachable!(),
                };
                self.advance(); // consume '=>'
                self.skip_whitespace();
                let value = self.parse_expression_with_assignment()?;
                pairs.push((symbol_key(&name, named_at), value));
            } else if self.check(&[TokenKind::DotDotDot]) && self.dots_are_forwarding() {
                // `foo(...)` passes on everything `def foo(...)` collected. A
                // `...` with an operand after it is a beginless range instead.
                self.advance();
                let position = self.previous().position;
                let named = |name: &str| Expression::Identifier {
                    name: name.to_string(),
                    position,
                };
                arguments.push(Expression::Splat {
                    expression: Box::new(named(crate::parser::ANONYMOUS_SPLAT)),
                    position,
                });
                arguments.push(Expression::KeywordSplat {
                    expression: Box::new(named(crate::parser::ANONYMOUS_KWREST)),
                    position,
                });
                arguments.push(Expression::BlockArg {
                    expression: Box::new(named(crate::parser::ANONYMOUS_BLOCK)),
                    position,
                });
            } else if self.match_token(&[TokenKind::Star]) {
                // Splat argument: *expr — expand array into individual args.
                // A bare `*` forwards the anonymous splat `def foo(*)` bound.
                let position = self.previous().position;
                let expr = if self.bare_anonymous_argument_ends() {
                    if self.block_declares_anonymous(|declared| declared.rest) {
                        return Err(self.error_at_previous(
                            "anonymous rest parameter is also used within block",
                        ));
                    }
                    Expression::Identifier {
                        name: crate::parser::ANONYMOUS_SPLAT.to_string(),
                        position,
                    }
                } else {
                    self.parse_expression_with_assignment()?
                };
                arguments.push(Expression::Splat {
                    expression: Box::new(expr),
                    position,
                });
            } else if self.match_token(&[TokenKind::StarStar]) {
                // Double-splat: **expr — a Hash passed as keyword arguments.
                // A bare `**` forwards what `def foo(**)` bound.
                let position = self.previous().position;
                let expr = if self.bare_anonymous_argument_ends() {
                    if self.block_declares_anonymous(|declared| declared.keyword_rest) {
                        return Err(self.error_at_previous(
                            "anonymous keyword rest parameter is also used within block",
                        ));
                    }
                    Expression::Identifier {
                        name: crate::parser::ANONYMOUS_KWREST.to_string(),
                        position,
                    }
                } else {
                    self.parse_expression_with_assignment()?
                };
                splat_slots.push((arguments.len(), pairs.len()));
                arguments.push(Expression::KeywordSplat {
                    expression: Box::new(expr),
                    position,
                });
            } else if self.match_token(&[TokenKind::Ampersand]) {
                // `&expr`: convert to a block argument. The runtime drops it
                // entirely if `expr` evaluates to nil and binds it as the
                // pending block otherwise. A bare `&` forwards the anonymous
                // block parameter the enclosing `def foo(&)` bound.
                let position = self.previous().position;
                let expr = if self.bare_anonymous_argument_ends() {
                    if self.block_declares_anonymous(|declared| declared.block) {
                        return Err(self.error_at_previous(
                            "anonymous block parameter is also used within block",
                        ));
                    }
                    if self.method_anonymous_block.last() != Some(&true) {
                        return Err(self.error_at_previous("no anonymous block parameter"));
                    }
                    Expression::Identifier {
                        name: crate::parser::ANONYMOUS_BLOCK.to_string(),
                        position,
                    }
                } else {
                    self.parse_expression_with_assignment()?
                };
                arguments.push(Expression::BlockArg {
                    expression: Box::new(expr),
                    position,
                });
            } else {
                // An argument may assign, which answers what it assigned:
                // `StringIO.new(text = "hello")` binds `text` and passes it.
                let expression = self.parse_expression_with_assignment()?;
                // A quoted string touching a colon is a label, `"name": value`.
                if crate::parser::expressions::primary::groups::is_quoted_string(&expression)
                    && self.check(&[TokenKind::Colon])
                    && !self.peek().had_leading_space
                {
                    self.advance();
                    self.skip_whitespace();
                    let key = self.quoted_label_key(expression)?;
                    let value = self.parse_expression_with_assignment()?;
                    pairs.push((key, value));
                    self.skip_whitespace();
                    if !self.match_token(&[TokenKind::Comma]) {
                        break;
                    }
                    self.skip_whitespace();
                    if self.check(&[TokenKind::RParen]) {
                        break;
                    }
                    continue;
                }
                self.skip_whitespace();
                if self.match_token(&[TokenKind::FatArrow]) {
                    self.skip_whitespace();
                    let value = self.parse_expression_with_assignment()?;
                    // A key that is not a literal symbol makes the pairs the
                    // implicit hash `struct_class.new(key => 1)` takes.
                    pairs.push((expression, value));
                } else {
                    arguments.push(expression);
                }
            }

            self.skip_whitespace();

            if !self.match_token(&[TokenKind::Comma]) {
                break;
            }

            // Allow trailing comma before closing paren: foo(a, b,)
            self.skip_whitespace();
            if self.check(&[TokenKind::RParen]) {
                break;
            }
        }

        // If there were keyword args, append them as a Dict with a sentinel marker
        // so the runtime can distinguish parser-synthesized kwargs from a user hash.
        if !pairs.is_empty() {
            let position = self.peek().position;
            let mut entries = pairs;
            fold_keyword_splats(&mut arguments, &mut entries, &splat_slots, position);
            // Marker entry the runtime recognizes (see split_keyword_args).
            entries.push((
                Expression::StringLiteral {
                    value: "__MX_KWARGS__".to_string(),
                    position,
                },
                Expression::BoolLiteral {
                    value: true,
                    position,
                },
            ));
            push_keyword_hash(&mut arguments, Expression::Dictionary { entries, position });
        }

        self.skip_whitespace();
        self.expect(TokenKind::RParen, "Expected ')' after arguments")?;

        Ok(arguments)
    }

    /// Whether a bare `*`, `**` or `&` ends at the cursor, before a comma or
    /// the closing parenthesis, which may stand on a later line.
    fn bare_anonymous_argument_ends(&self) -> bool {
        let mut offset = 0;
        while matches!(self.peek_ahead(offset).kind, TokenKind::Newline) {
            offset += 1;
        }
        match self.peek_ahead(offset).kind {
            TokenKind::RParen => true,
            TokenKind::Comma => offset == 0,
            _ => false,
        }
    }

    /// Whether a bare `*` or `**` in an Array or Hash literal ends at the
    /// cursor, as `[:first, *]` and `{ key:, ** }` spread the method's
    /// anonymous parameters.
    pub(crate) fn bare_anonymous_element_ends(&self) -> bool {
        let mut offset = 0;
        while matches!(self.peek_ahead(offset).kind, TokenKind::Newline) {
            offset += 1;
        }
        match self.peek_ahead(offset).kind {
            TokenKind::RBrace | TokenKind::RBracket => true,
            TokenKind::Comma => offset == 0,
            _ => false,
        }
    }

    /// Check if the next token can start an argument in a parentheses-less call
    /// Also checks if this looks like a dictionary context (value followed by colon)
    /// Whether the sign at the cursor opens a signed argument, such as `-1`,
    /// `+"text"` or `-offset`, rather than continuing an arithmetic
    /// expression.
    pub(crate) fn signed_literal_argument(&mut self) -> bool {
        matches!(self.peek().kind, TokenKind::Minus | TokenKind::Plus)
            && self.peek().had_leading_space
            && !self.peek_ahead(1).had_leading_space
            && matches!(
                self.peek_ahead(1).kind,
                TokenKind::Int(_)
                    | TokenKind::Float(_)
                    | TokenKind::BigInt(_)
                    | TokenKind::String(_)
                    | TokenKind::InterpolatedString(_)
                    | TokenKind::Ident(_)
            )
    }

    /// Whether the `*` or `**` at the cursor opens a splatted argument rather
    /// than multiplying. Ruby reads `name *list` and `name **options` as
    /// arguments, by the space before the operator and none after it.
    pub(crate) fn spaced_splat_argument(&mut self) -> bool {
        matches!(self.peek().kind, TokenKind::Star | TokenKind::StarStar)
            && self.peek().had_leading_space
            && !self.peek_ahead(1).had_leading_space
            // An operator that ends the line continues the expression onto
            // the next one.
            && !matches!(self.peek_ahead(1).kind, TokenKind::Newline | TokenKind::EOF)
    }

    /// Whether the `:` at the cursor opens a symbol argument. A name follows
    /// it either way, but an operator name only counts when it is glued to the
    /// colon, since `condition ? value : -1` puts one there too.
    pub(crate) fn colon_starts_symbol_argument(&mut self) -> bool {
        use crate::parser::expressions::primary::symbols;
        // A symbol never carries a space between its colon and its name, so
        // `flag ? held : "text"` is a ternary rather than a call passing the
        // symbol `:"text"`.
        let next = self.peek_ahead(1);
        if next.had_leading_space {
            return false;
        }
        symbols::starts_symbol_literal(&next.kind) || symbols::starts_operator_symbol(&next.kind)
    }

    /// `p [1, 2]` passes an array while `values[0]` indexes one. Ruby tells
    /// them apart by the space before the bracket and by whether the name is
    /// bound as a variable, which is what this repeats.
    pub(crate) fn bracket_starts_array_argument(&self, callee: &Expression) -> bool {
        let Expression::Identifier { name, .. } = callee else {
            return false;
        };
        self.peek().had_leading_space && !self.names_a_local(name)
    }

    /// `m (1)` passes what the parentheses hold as one argument, so
    /// `p (1..3).to_a` passes the Array and `m (1), (2)` passes two, where
    /// `m(1, 2)` is an argument list. Ruby tells them apart by the space
    /// before the parenthesis, and reads a local of the same name followed by
    /// one as a call all the same.
    pub(crate) fn spaced_paren_opens_argument(&mut self, callee: &Expression) -> bool {
        matches!(callee, Expression::Identifier { .. }) && self.peek().had_leading_space
    }

    /// Whether the brackets open a Hash rather than a subscript, which they do
    /// when the first thing inside is a `name:` pair.
    pub(crate) fn bracket_opens_hash(&mut self) -> bool {
        matches!(self.peek().kind, TokenKind::Ident(_))
            && matches!(self.peek_ahead(1).kind, TokenKind::Colon)
            && !self.peek_ahead(1).had_leading_space
    }

    /// One `name: value` pair inside brackets, or None when what follows is
    /// an ordinary subscript.
    pub(crate) fn parse_bracket_hash_pair(
        &mut self,
    ) -> Result<Option<(Expression, Expression)>, MetorexError> {
        if !self.bracket_opens_hash() {
            return Ok(None);
        }
        let position = self.peek().position;
        let TokenKind::Ident(name) = self.advance().kind else {
            unreachable!("the name was checked")
        };
        self.advance();
        self.skip_whitespace();
        // `Command[tag:, name: "IDLE"]` passes what `tag` names, the
        // shorthand a call's own arguments take.
        let value = if self.check(&[TokenKind::Comma, TokenKind::RBracket]) {
            Expression::Identifier {
                name: name.clone(),
                position,
            }
        } else {
            self.parse_expression()?
        };
        Ok(Some((
            Expression::Symbol {
                value: name,
                position,
            },
            value,
        )))
    }
}

/// The Symbol key a `name: value` argument is held under.
fn symbol_key(name: &str, position: crate::lexer::Position) -> Expression {
    Expression::Symbol {
        value: name.to_string(),
        position,
    }
}
