// Class definition parsing

use crate::ast::{Expression, Statement};
use crate::error::MetorexError;
use crate::lexer::{Position, TokenKind};
use crate::parser::Parser;

impl Parser<'_> {
    /// Parse a class definition, whose body is a scope of its own that sees
    /// no local written outside it.
    pub(crate) fn parse_class_def(&mut self) -> Result<Statement, MetorexError> {
        self.open_method_scope();
        let parsed = self.parse_class_def_in_scope();
        self.close_method_scope();
        parsed
    }

    fn parse_class_def_in_scope(&mut self) -> Result<Statement, MetorexError> {
        let start_pos = self.expect(TokenKind::Class, "Expected 'class'")?.position;
        self.skip_whitespace();

        // `class << <target>` — singleton class. Always parsed as an expression
        // so it composes with both statement and rvalue contexts.
        if self.check(&[TokenKind::Shovel]) {
            self.advance(); // consume <<
            self.skip_whitespace();
            let expr = self.parse_singleton_class_after_shovel(start_pos)?;
            return Ok(Statement::Expression {
                expression: expr,
                position: start_pos,
            });
        }

        // `class ::Name` opens the top-level constant `Name` regardless of
        // lexical nesting. Encoded as a `::` prefix on the name; the VM
        // strips it and skips the lexical-scope fallback.
        let top_level = if self.check(&[TokenKind::ColonColon]) {
            self.advance();
            true
        } else {
            false
        };

        // `class NS::Name` — NS is a dynamic expression (local variable,
        // constant, method call, etc.) whose class_vars we install Name on.
        // `class Name` — simple form, installed in the current lexical scope.
        let first_ident = match self.advance().kind {
            TokenKind::Ident(name) => name,
            // `class nil::Foo` names no module to hold the class, which is
            // read here and refused when the class is opened.
            TokenKind::Nil => "nil".to_string(),
            TokenKind::True => "true".to_string(),
            TokenKind::False => "false".to_string(),
            _ => return Err(self.error_at_previous("Expected class name")),
        };
        let mut namespace_expr: Option<Box<Expression>> = None;
        let mut name = first_ident;
        if self.check(&[TokenKind::ColonColon]) {
            let first_pos = self.previous().position;
            let mut ns_expr = Expression::Identifier {
                name: name.clone(),
                position: first_pos,
            };
            while self.match_token(&[TokenKind::ColonColon]) {
                let segment = match self.advance().kind {
                    TokenKind::Ident(part) => part,
                    _ => {
                        return Err(self
                            .error_at_previous("Expected constant name after '::' in class path"));
                    }
                };
                // If another `::` follows, this segment is another namespace
                // level; otherwise it's the final class name.
                if self.check(&[TokenKind::ColonColon]) {
                    ns_expr = Expression::ScopeResolution {
                        namespace: Box::new(ns_expr),
                        name: segment,
                        position: first_pos,
                    };
                } else {
                    name = segment;
                    namespace_expr = Some(Box::new(ns_expr));
                    break;
                }
            }
        }

        self.skip_whitespace();

        // Check for superclass — allow an arbitrary primary expression (e.g.
        // a local variable) so `class parent::C < parent` works, plus
        // `::`-qualified names like `Outer::Inner`.
        let mut superclass_expression = None;
        let superclass = if self.match_token(&[TokenKind::Less]) {
            self.skip_whitespace();
            // A superclass written as a call rather than a name, such as
            // `class Point < Struct.new(:x)` or `class M < Migration[5.2]`,
            // is kept as an expression and evaluated when the class is
            // defined.
            // A leading `::` only says the name starts at the top level, so
            // look past it when deciding which of the two forms follows.
            let named_from_root = matches!(self.peek().kind, TokenKind::ColonColon);
            let name_at = usize::from(named_from_root);
            // The name may be qualified, as `Core::Event.new(:entity)` is.
            let mut name_end = name_at + 1;
            while matches!(self.peek_ahead(name_end).kind, TokenKind::ColonColon)
                && matches!(self.peek_ahead(name_end + 1).kind, TokenKind::Ident(_))
            {
                name_end += 2;
            }
            let call_form = matches!(self.peek_ahead(name_at).kind, TokenKind::Ident(_))
                && matches!(
                    self.peek_ahead(name_end).kind,
                    TokenKind::Dot | TokenKind::LParen | TokenKind::LBracket
                );
            // A superclass that is not written as a name at all, such as
            // `class Held < ""`, is an expression too. Whether it answers a
            // class is settled where the definition runs.
            let named_form = matches!(self.peek_ahead(name_at).kind, TokenKind::Ident(_));
            // A superclass has to be written where the `<` stands. A line
            // ending there, or a definition opening on the next one, names
            // nothing for the class to inherit from.
            let names_nothing = matches!(
                self.peek().kind,
                TokenKind::Newline
                    | TokenKind::Semicolon
                    | TokenKind::EOF
                    | TokenKind::Def
                    | TokenKind::Class
                    | TokenKind::Module
                    | TokenKind::End
            );
            if names_nothing {
                return Err(self.error_at_current("Expected superclass name"));
            }
            // A leading `::` starts the lookup at the top level, past a
            // module of the same name open here, which the expression form
            // does.
            if call_form || !named_form || named_from_root {
                superclass_expression = Some(Box::new(self.parse_expression()?));
                None
            } else {
                let mut parent = match self.advance().kind {
                    TokenKind::Ident(parent) => parent,
                    _ => return Err(self.error_at_previous("Expected superclass name")),
                };
                while self.check(&[TokenKind::ColonColon]) {
                    self.advance();
                    match self.advance().kind {
                        TokenKind::Ident(segment) => {
                            parent.push_str("::");
                            parent.push_str(&segment);
                        }
                        _ => {
                            return Err(self.error_at_previous(
                                "Expected constant name after '::' in superclass",
                            ));
                        }
                    }
                }
                Some(parent)
            }
        } else {
            None
        };

        self.skip_whitespace();

        // Parse class body - set flag to indicate we're inside a class
        let was_in_class = self.in_class_body;
        self.in_class_body = true;
        self.class_body_def_depths.push(self.def_body_depth);
        // A loop or block around the definition is not one its body can
        // jump out of.
        let enclosing_jump_targets = std::mem::take(&mut self.jump_target_depth);
        let redo_scope_start = self.peek().position.offset;

        // A class body takes `rescue` and `ensure` clauses of its own, the
        // way a method body does.
        self.skip_whitespace();
        let body = self.parse_block_body_with_optional_rescue_ensure(self.peek().position);

        // Restore the previous state
        self.in_class_body = was_in_class;
        self.class_body_def_depths.pop();
        self.jump_target_depth = enclosing_jump_targets;
        let refused = self.refuse_unlooped_jumps_after(redo_scope_start);
        let body = body?;

        self.note_closing_line(start_pos);
        self.expect(TokenKind::End, "Expected 'end' after class body")?;
        refused?;

        if top_level && namespace_expr.is_none() {
            name = format!("::{}", name);
        }

        Ok(Statement::ClassDef {
            superclass_expression,
            name,
            namespace: namespace_expr,
            superclass,
            body: body.into(),
            position: start_pos,
        })
    }

    /// Parse the tail of `class << <target>; body; end` after the `<<` has been
    /// consumed. Used both from statement parsing and from primary-expression
    /// parsing (so `(class << a; self; end)` works as an rvalue).
    /// Parse `class << target ... end` after the `<<`.
    pub(crate) fn parse_singleton_class_after_shovel(
        &mut self,
        start_pos: Position,
    ) -> Result<Expression, MetorexError> {
        self.open_method_scope();
        let parsed = self.parse_singleton_class_in_scope(start_pos);
        self.close_method_scope();
        parsed
    }

    fn parse_singleton_class_in_scope(
        &mut self,
        start_pos: Position,
    ) -> Result<Expression, MetorexError> {
        self.skip_whitespace();
        let target = self.parse_expression()?;
        self.skip_whitespace();

        // `class << @receiver = Object.new` assigns first, then opens the
        // singleton class of what was assigned. Assignment is a statement in
        // metorex, so the pair is recorded here and emitted by the caller.
        let assigned_value = if self.check(&[TokenKind::Equal]) {
            self.advance(); // consume =
            self.skip_whitespace();
            Some(self.parse_expression()?)
        } else {
            None
        };
        self.skip_whitespace();

        // A class body takes `rescue` and `ensure` clauses of its own, the
        // way a method body does.
        self.skip_whitespace();
        self.class_body_def_depths.push(self.def_body_depth);
        let body = self.parse_block_body_with_optional_rescue_ensure(self.peek().position);
        self.class_body_def_depths.pop();
        let body = body?;
        self.note_closing_line(start_pos);
        self.expect(TokenKind::End, "Expected 'end' after 'class << ...' body")?;

        // With an assignment the value is what gets a singleton class, and
        // the name it was written to is where that value is stored.
        Ok(match assigned_value {
            Some(value) => Expression::SingletonClass {
                target: Box::new(value),
                assign_to: Some(Box::new(target)),
                body: body.into(),
                position: start_pos,
            },
            None => Expression::SingletonClass {
                target: Box::new(target),
                assign_to: None,
                body: body.into(),
                position: start_pos,
            },
        })
    }

    /// Parse a module definition, whose body is a scope of its own that sees
    /// no local written outside it.
    pub(crate) fn parse_module_def(&mut self) -> Result<Statement, MetorexError> {
        self.open_method_scope();
        let parsed = self.parse_module_def_in_scope();
        self.close_method_scope();
        parsed
    }

    fn parse_module_def_in_scope(&mut self) -> Result<Statement, MetorexError> {
        let start_pos = self
            .expect(TokenKind::Module, "Expected 'module'")?
            .position;
        self.skip_whitespace();

        // `module ::Name` opens the top-level constant `Name` regardless of
        // lexical nesting. Encoded as a `::` prefix on the name; the VM
        // strips it and skips the lexical-scope fallback.
        let top_level = if self.check(&[TokenKind::ColonColon]) {
            self.advance();
            true
        } else {
            false
        };

        let first_ident = match self.advance().kind {
            TokenKind::Ident(name) => name,
            _ => return Err(self.error_at_previous("Expected module name")),
        };

        // `module NS::Name` — same approach as `class NS::Name`. The leading
        // segments form a dynamic namespace expression; the trailing one is
        // the module's own name.
        let mut namespace_expr: Option<Box<Expression>> = None;
        let mut name = first_ident;
        if self.check(&[TokenKind::ColonColon]) {
            let first_pos = self.previous().position;
            let mut ns_expr = Expression::Identifier {
                name: name.clone(),
                position: first_pos,
            };
            while self.match_token(&[TokenKind::ColonColon]) {
                let segment = match self.advance().kind {
                    TokenKind::Ident(part) => part,
                    _ => {
                        return Err(self.error_at_previous(
                            "Expected constant name after '::' in module path",
                        ));
                    }
                };
                if self.check(&[TokenKind::ColonColon]) {
                    ns_expr = Expression::ScopeResolution {
                        namespace: Box::new(ns_expr),
                        name: segment,
                        position: first_pos,
                    };
                } else {
                    name = segment;
                    namespace_expr = Some(Box::new(ns_expr));
                    break;
                }
            }
        }

        self.skip_whitespace();

        let was_in_class = self.in_class_body;
        self.in_class_body = true;
        self.class_body_def_depths.push(self.def_body_depth);
        // A loop or block around the definition is not one its body can
        // jump out of.
        let enclosing_jump_targets = std::mem::take(&mut self.jump_target_depth);
        let redo_scope_start = self.peek().position.offset;

        // A class body takes `rescue` and `ensure` clauses of its own, the
        // way a method body does.
        self.skip_whitespace();
        let body = self.parse_block_body_with_optional_rescue_ensure(self.peek().position);

        self.in_class_body = was_in_class;
        self.class_body_def_depths.pop();
        self.jump_target_depth = enclosing_jump_targets;
        let refused = self.refuse_unlooped_jumps_after(redo_scope_start);
        let body = body?;
        self.note_closing_line(start_pos);
        self.expect(TokenKind::End, "Expected 'end' after module body")?;
        refused?;

        if top_level && namespace_expr.is_none() {
            name = format!("::{}", name);
        }

        Ok(Statement::ModuleDef {
            name,
            namespace: namespace_expr,
            body: body.into(),
            position: start_pos,
        })
    }

    /// Parse an include statement
    pub(crate) fn parse_include(&mut self) -> Result<Statement, MetorexError> {
        let start_pos = self
            .expect(TokenKind::Include, "Expected 'include'")?
            .position;

        // A bare `include` with no argument is an ArgumentError at runtime,
        // not a syntax error, so hand it to the `include(...)` call path with
        // an empty argument list. Checked before whitespace is skipped, since
        // skipping would consume the newline that ends the statement.
        if matches!(
            self.peek().kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Comment(_) | TokenKind::EOF
        ) {
            return Ok(self.include_call_statement(Vec::new(), start_pos));
        }
        self.skip_whitespace();

        // `include(Mod)` / `include(Mod.dup, Other)` — a parenthesized
        // argument list. Parse the arguments and dispatch through a regular
        // `include(...)` call so each evaluated module value is mixed in.
        if self.check(&[TokenKind::LParen]) {
            self.advance();
            let arguments = self.parse_arguments()?;
            return Ok(self.include_call_statement(arguments, start_pos));
        }

        // Anything but a bare constant name, as `include ::Kernel` or
        // `include self`, is an expression evaluated where the call is made.
        // A name that is not a constant's, as `include forking? ? A : B`, is
        // one too.
        let names_a_constant = matches!(
            &self.peek().kind,
            TokenKind::Ident(name) if name.starts_with(|first: char| first.is_uppercase())
        );
        if !names_a_constant {
            let arguments = self.parse_arguments_without_parens()?;
            return Ok(self.include_call_statement(arguments, start_pos));
        }
        let name_start = self.stream.current_position();
        let mut module_name = match self.advance().kind {
            TokenKind::Ident(name) => name,
            _ => return Err(self.error_at_previous("Expected module name after 'include'")),
        };
        // Support qualified names: `include Foo::Bar::Baz`
        while self.check(&[TokenKind::ColonColon]) {
            self.advance();
            match self.advance().kind {
                TokenKind::Ident(part) => {
                    module_name.push_str("::");
                    module_name.push_str(&part);
                }
                _ => {
                    return Err(self.error_at_previous("Expected constant name after '::'"));
                }
            }
        }

        // `include <constant>.method(...)` — the argument is a runtime
        // expression (e.g. `include Mod.dup`), not a bare constant name.
        // Continue parsing the postfix chain and dispatch through a regular
        // `include(arg)` call so the evaluated module value is mixed in.
        if self.calls_the_named_method() {
            self.stream.restore_position(name_start);
            let arguments = self.parse_arguments_without_parens()?;
            return Ok(self.include_call_statement(arguments, start_pos));
        }
        if self.check(&[TokenKind::Dot, TokenKind::LBracket]) {
            let base = self.constant_expression(&module_name, start_pos);
            let argument = self.parse_postfix_calls(base)?;
            return Ok(self.include_call_statement(vec![argument], start_pos));
        }

        // `include A, B, C` — dispatch through the same `include(...)` call
        // path the parenthesized form uses.
        if self.check(&[TokenKind::Comma]) {
            self.advance();
            let mut arguments = vec![self.constant_expression(&module_name, start_pos)];
            arguments.extend(self.parse_arguments_without_parens()?);
            return Ok(self.include_call_statement(arguments, start_pos));
        }

        Ok(Statement::Include {
            module_name,
            position: start_pos,
        })
    }

    /// Whether a `(` against the capitalized name just read makes it a
    /// method call, as `Kernel::Integer("12")` is.
    fn calls_the_named_method(&self) -> bool {
        self.check(&[TokenKind::LParen]) && !self.peek().had_leading_space
    }

    /// Build the expression for a possibly qualified constant name such as
    /// `Foo::Bar::Baz`.
    pub(crate) fn constant_expression(
        &self,
        qualified_name: &str,
        position: Position,
    ) -> Expression {
        let mut parts = qualified_name.split("::");
        let mut base = Expression::Identifier {
            name: parts.next().unwrap_or_default().to_string(),
            position,
        };
        for part in parts {
            base = Expression::ScopeResolution {
                namespace: Box::new(base),
                name: part.to_string(),
                position,
            };
        }
        base
    }

    /// Build an `include(...)` method-call statement so a runtime expression
    /// argument (e.g. `include Mod.dup` or `include(Mod)`) is evaluated and
    /// mixed in, rather than resolved by bare constant name.
    pub(crate) fn include_call_statement(
        &self,
        arguments: Vec<Expression>,
        position: Position,
    ) -> Statement {
        mixin_call_statement("include", arguments, position)
    }

    /// Parse an extend statement
    pub(crate) fn parse_extend(&mut self) -> Result<Statement, MetorexError> {
        let start_pos = self
            .expect(TokenKind::Extend, "Expected 'extend'")?
            .position;
        // A bare `extend` is an ArgumentError at runtime, as a bare
        // `include` is, and the newline after it ends the statement.
        if matches!(
            self.peek().kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Comment(_) | TokenKind::EOF
        ) {
            return Ok(mixin_call_statement("extend", Vec::new(), start_pos));
        }
        self.skip_whitespace();

        // `extend(Mod)` is a call with its arguments in parentheses, which
        // each name a module evaluated where the call is made.
        if self.check(&[TokenKind::LParen]) {
            self.advance();
            let arguments = self.parse_arguments()?;
            return Ok(mixin_call_statement("extend", arguments, start_pos));
        }

        // Anything but a bare constant name, as `extend ::Mod` or
        // `extend self`, is an expression evaluated where the call is made,
        // and so is a name that is not a constant's.
        let names_a_constant = matches!(
            &self.peek().kind,
            TokenKind::Ident(name) if name.starts_with(|first: char| first.is_uppercase())
        );
        if !names_a_constant {
            let arguments = self.parse_arguments_without_parens()?;
            return Ok(mixin_call_statement("extend", arguments, start_pos));
        }
        let name_start = self.stream.current_position();
        let mut module_name = match self.advance().kind {
            TokenKind::Ident(name) => name,
            _ => return Err(self.error_at_previous("Expected module name after 'extend'")),
        };
        // Support qualified names: `extend Foo::Bar::Baz`
        while self.check(&[TokenKind::ColonColon]) {
            self.advance();
            match self.advance().kind {
                TokenKind::Ident(part) => {
                    module_name.push_str("::");
                    module_name.push_str(&part);
                }
                _ => {
                    return Err(self.error_at_previous("Expected constant name after '::'"));
                }
            }
        }

        if self.calls_the_named_method() {
            self.stream.restore_position(name_start);
            let arguments = self.parse_arguments_without_parens()?;
            return Ok(mixin_call_statement("extend", arguments, start_pos));
        }

        // `extend Mod.dup` and `extend A, B` name modules evaluated where the
        // call is made, the way the parenthesized form does.
        if self.check(&[TokenKind::Dot, TokenKind::LBracket]) {
            let base = self.constant_expression(&module_name, start_pos);
            let argument = self.parse_postfix_calls(base)?;
            return Ok(mixin_call_statement("extend", vec![argument], start_pos));
        }
        if self.check(&[TokenKind::Comma]) {
            self.advance();
            let mut arguments = vec![self.constant_expression(&module_name, start_pos)];
            arguments.extend(self.parse_arguments_without_parens()?);
            return Ok(mixin_call_statement("extend", arguments, start_pos));
        }

        Ok(Statement::Extend {
            module_name,
            position: start_pos,
        })
    }

    /// Parse an alias statement: `alias new_name old_name` or `alias :new :old`.
    pub(crate) fn parse_alias(&mut self) -> Result<Statement, MetorexError> {
        let start_pos = self.expect(TokenKind::Alias, "Expected 'alias'")?.position;
        self.skip_whitespace();

        let new_name = self.parse_alias_name_expression()?;
        self.skip_whitespace();
        let old_name = self.parse_alias_name_expression()?;

        let statement =
            if let (Expression::Symbol { value: new, .. }, Expression::Symbol { value: old, .. }) =
                (&new_name, &old_name)
            {
                Statement::Alias {
                    new_name: new.clone(),
                    old_name: old.clone(),
                    position: start_pos,
                }
            } else {
                // A name spelled out by an interpolated symbol is only known once
                // the interpolation runs, which is what `alias_method` takes.
                Statement::Expression {
                    expression: Expression::Call {
                        callee: Box::new(Expression::Identifier {
                            name: "alias_method".to_string(),
                            position: start_pos,
                        }),
                        arguments: vec![new_name, old_name],
                        trailing_block: None,
                        position: start_pos,
                    },
                    position: start_pos,
                }
            };
        // `alias bb debugger if ENV["DEBUG"]` aliases only when the condition
        // holds.
        self.wrap_with_modifier(statement)
    }

    /// One name given to `alias` or `undef`, as the expression that spells it
    /// out. A plain name is a symbol; an interpolated symbol is the string it
    /// builds, turned into a symbol when it runs.
    pub(crate) fn parse_alias_name_expression(&mut self) -> Result<Expression, MetorexError> {
        let position = self.peek().position;
        if self.check(&[TokenKind::Colon])
            && let TokenKind::InterpolatedString(parts) = self.peek_ahead(1).kind.clone()
        {
            self.advance();
            self.advance();
            let built = self.primary_interpolated_string(parts, position)?;
            return Ok(Expression::MethodCall {
                receiver: Box::new(built),
                method: "to_sym".to_string(),
                arguments: Vec::new(),
                trailing_block: None,
                position,
            });
        }
        let name = self.parse_alias_method_name()?;
        Ok(Expression::Symbol {
            value: name,
            position,
        })
    }

    /// Parse `undef name, :other` into a call of `__undef__`, which runs
    /// `undef_method` on the class a `def` written there would define in.
    pub(crate) fn parse_undef(&mut self) -> Result<Statement, MetorexError> {
        let start_pos = self.advance().position;
        self.skip_whitespace();

        let mut arguments = Vec::new();
        loop {
            arguments.push(self.parse_alias_name_expression()?);
            self.skip_whitespace();
            if !self.match_token(&[TokenKind::Comma]) {
                break;
            }
            self.skip_whitespace();
        }

        Ok(Statement::Expression {
            expression: Expression::Call {
                callee: Box::new(Expression::Identifier {
                    name: "__undef__".to_string(),
                    position: start_pos,
                }),
                arguments,
                trailing_block: None,
                position: start_pos,
            },
            position: start_pos,
        })
    }

    /// The `@` written against a unary operator's name, read past, or
    /// nothing where none follows.
    fn unary_operator_at(&mut self) -> &'static str {
        if matches!(&self.peek().kind, TokenKind::InstanceVar(name) if name.is_empty()) {
            self.advance();
            "@"
        } else {
            ""
        }
    }

    /// Parse a method name accepted by `alias`: a bare identifier or a
    /// symbol literal (`:name`). Certain keywords are accepted because they
    /// are valid Ruby method names.
    pub(crate) fn parse_alias_method_name(&mut self) -> Result<String, MetorexError> {
        if self.check(&[TokenKind::Colon]) {
            self.advance();
        }
        let named = self.advance();
        match named.kind {
            // A setter's `=` is written against its name: `alias range= set_range`.
            TokenKind::Ident(name) => {
                let name_ends = named.position.offset as usize + name.len();
                if self.check(&[TokenKind::Equal])
                    && self.peek().position.offset as usize == name_ends
                {
                    self.advance();
                    return Ok(format!("{name}="));
                }
                Ok(name)
            }
            // `alias $ERROR_INFO $!` renames a global rather than a method,
            // which the leading `$` is what marks it out as.
            TokenKind::GlobalVar(name) => Ok(format!("${}", name)),
            // `alias :'a' :'b'` names its methods with quoted symbols.
            TokenKind::String(name) => Ok(name),
            TokenKind::Include => Ok("include".to_string()),
            TokenKind::Extend => Ok("extend".to_string()),
            TokenKind::Class => Ok("class".to_string()),
            TokenKind::Module => Ok("module".to_string()),
            TokenKind::Def => Ok("def".to_string()),
            TokenKind::End => Ok("end".to_string()),
            TokenKind::If => Ok("if".to_string()),
            TokenKind::Else => Ok("else".to_string()),
            TokenKind::Do => Ok("do".to_string()),
            TokenKind::Continue => Ok("next".to_string()),
            TokenKind::Redo => Ok("redo".to_string()),
            TokenKind::Retry => Ok("retry".to_string()),
            TokenKind::For => Ok("for".to_string()),
            TokenKind::Raise => Ok("raise".to_string()),
            TokenKind::Begin => Ok("begin".to_string()),
            TokenKind::Lambda => Ok("lambda".to_string()),
            TokenKind::Yield => Ok("yield".to_string()),
            TokenKind::Return => Ok("return".to_string()),
            TokenKind::Break => Ok("break".to_string()),
            TokenKind::True => Ok("true".to_string()),
            TokenKind::False => Ok("false".to_string()),
            TokenKind::Nil => Ok("nil".to_string()),
            TokenKind::KeywordAnd => Ok("and".to_string()),
            TokenKind::KeywordOr => Ok("or".to_string()),
            TokenKind::Unless => Ok("unless".to_string()),
            TokenKind::While => Ok("while".to_string()),
            TokenKind::Until => Ok("until".to_string()),
            TokenKind::In => Ok("in".to_string()),
            TokenKind::Elsif => Ok("elsif".to_string()),
            TokenKind::Rescue => Ok("rescue".to_string()),
            TokenKind::Ensure => Ok("ensure".to_string()),
            TokenKind::Super => Ok("super".to_string()),
            TokenKind::Case => Ok("case".to_string()),
            TokenKind::When => Ok("when".to_string()),
            TokenKind::Then => Ok("then".to_string()),
            TokenKind::Alias => Ok("alias".to_string()),
            TokenKind::Defined => Ok("defined?".to_string()),
            // An operator is a method name too, so `alias old <=>` names one.
            // `-@` and `+@` name the unary ones, with the `@` read as an
            // instance variable with no name of its own.
            TokenKind::Plus => Ok(format!("+{}", self.unary_operator_at())),
            TokenKind::Minus => Ok(format!("-{}", self.unary_operator_at())),
            TokenKind::Star => Ok("*".to_string()),
            TokenKind::StarStar => Ok("**".to_string()),
            TokenKind::Slash => Ok("/".to_string()),
            TokenKind::Percent => Ok("%".to_string()),
            TokenKind::EqualEqual => Ok("==".to_string()),
            TokenKind::TripleEqual => Ok("===".to_string()),
            TokenKind::BangEqual => Ok("!=".to_string()),
            TokenKind::Less => Ok("<".to_string()),
            TokenKind::Greater => Ok(">".to_string()),
            TokenKind::LessEqual => Ok("<=".to_string()),
            TokenKind::GreaterEqual => Ok(">=".to_string()),
            TokenKind::Spaceship => Ok("<=>".to_string()),
            TokenKind::Shovel => Ok("<<".to_string()),
            TokenKind::RightShift => Ok(">>".to_string()),
            // `~@` and `!@` name the same methods as `~` and `!`.
            TokenKind::Tilde => {
                self.unary_operator_at();
                Ok("~".to_string())
            }
            TokenKind::Caret => Ok("^".to_string()),
            TokenKind::Ampersand => Ok("&".to_string()),
            TokenKind::Pipe => Ok("|".to_string()),
            TokenKind::Bang => {
                self.unary_operator_at();
                Ok("!".to_string())
            }
            TokenKind::NotKeyword => Ok("!".to_string()),
            TokenKind::Match => Ok("=~".to_string()),
            TokenKind::NotMatch => Ok("!~".to_string()),
            TokenKind::LBracket => {
                self.expect(TokenKind::RBracket, "Expected ']' after '[' in method name")?;
                if self.match_token(&[TokenKind::Equal]) {
                    Ok("[]=".to_string())
                } else {
                    Ok("[]".to_string())
                }
            }
            _ => Err(self.error_at_previous("Expected method name after 'alias'")),
        }
    }
}

/// A call to `include` or `extend` with the modules given, evaluated where
/// the call is made.
fn mixin_call_statement(name: &str, arguments: Vec<Expression>, position: Position) -> Statement {
    Statement::Expression {
        expression: Expression::Call {
            callee: Box::new(Expression::Identifier {
                name: name.to_string(),
                position,
            }),
            arguments,
            trailing_block: None,
            position,
        },
        position,
    }
}
