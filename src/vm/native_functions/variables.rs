// The variables in scope where the call was written.

use super::*;

impl VirtualMachine {
    /// `catch(tag) { |tag| ... }` runs the block, answering a matching
    /// `throw`'s value or, absent one, the block's own value. Called
    /// with no tag it makes a fresh object and yields that.
    /// `global_variables` names every global variable, sigil included.
    pub(crate) fn global_variable_names(
        &mut self,
        arguments: Vec<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        if !arguments.is_empty() {
            return Err(MetorexError::runtime_error(
                format!(
                    "global_variables() expects 0 arguments, got {}",
                    arguments.len()
                ),
                crate::vm::utils::position_to_location(position),
            ));
        }
        // A global given a second name, such as `$>` for `$stdout`, is listed
        // under both.
        let mut aliases: Vec<String> = self.global_aliases.keys().cloned().collect();
        aliases.sort();
        let mut listed: Vec<String> = self
            .globals()
            .variable_names()
            .map(|name| name.to_string())
            .collect();
        for alias in aliases {
            if !listed.contains(&alias) {
                listed.push(alias);
            }
        }
        let names: Vec<Object> = listed
            .into_iter()
            .map(|name| Object::symbol(format!("${}", name)))
            .collect();
        Ok(Object::Array(std::rc::Rc::new(std::cell::RefCell::new(
            names,
        ))))
    }

    /// Kernel#local_variables — the names bound in the current scope
    /// chain, as Symbols. `self` is bound like a variable internally
    /// but is not a local, and a name rebound in an inner scope is
    /// reported once.
    pub(crate) fn local_variable_names(
        &mut self,
        arguments: Vec<Object>,
        position: Position,
    ) -> Result<Object, MetorexError> {
        if !arguments.is_empty() {
            return Err(MetorexError::runtime_error(
                format!(
                    "local_variables() expects 0 arguments, got {}",
                    arguments.len()
                ),
                crate::vm::utils::position_to_location(position),
            ));
        }
        let names: Vec<Object> = self
            .visible_local_names()
            .into_iter()
            .map(Object::symbol)
            .collect();
        Ok(Object::Array(std::rc::Rc::new(std::cell::RefCell::new(
            names,
        ))))
    }

    /// The locals the code running now sees, each once, in the order they
    /// were bound.
    pub(crate) fn visible_local_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .environment()
            .binding_variable_names()
            .into_iter()
            .filter(|name| self.lists_as_local(name))
            .collect();
        if names.len() <= NAMES_DEDUPLICATED_IN_ORDER {
            let mut unique: Vec<String> = Vec::with_capacity(names.len());
            for name in names {
                if !unique.contains(&name) {
                    unique.push(name);
                }
            }
            return unique;
        }
        let mut seen = crate::fast_hash::NameSet::default();
        names.retain(|name| seen.insert(crate::fast_hash::shared_name(name)));
        names
    }

    /// Whether `visible_local_names` lists `name` where a scope binds it.
    fn lists_as_local(&self, name: &str) -> bool {
        name != "self"
            // A builtin the root scope seeded is not a local, but a local of
            // the same name shadows it, and that one is reported like any
            // other.
            && !(self.seeded_global_names.contains(name)
                && self.globals().get(name) == self.environment().get(name))
            && !self
                .environment()
                .get(name)
                .is_some_and(|value| self.name_is_a_definition(name, &value))
    }

    /// Whether `visible_local_names` would answer `held`, told without
    /// listing the names. Answers false at the top level and for a long
    /// list, which it would search in order for each name.
    pub(crate) fn sees_the_locals(&self, held: &[String]) -> bool {
        let current = self.environment().current_scope();
        let scope = current.borrow();
        if scope.is_root() || held.len() > NAMES_DEDUPLICATED_IN_ORDER {
            return false;
        }
        let mut matched = 0;
        let mut matches = true;
        scope.visit_binding_variable_names(&mut |name| {
            if !matches
                || !self.lists_as_local(name)
                || held[..matched].iter().any(|seen| seen == name)
            {
                return;
            }
            matches = held.get(matched).is_some_and(|listed| listed == name);
            matched += 1;
        });
        matches && matched == held.len()
    }
}

/// How many local names are searched in order for one listed twice before a
/// set is kept of them instead.
const NAMES_DEDUPLICATED_IN_ORDER: usize = 16;
