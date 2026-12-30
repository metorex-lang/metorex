//! Walking a pattern over a subject, giving back what it read when a piece
//! further on cannot carry on.

use super::classes::in_class;
use super::node::{Greed, Node, Target};

/// What is left to match once the piece in hand has matched. Each frame sits
/// on the stack of the call that built it and points at the one built before
/// it, so giving back what a piece read is returning from that call.
///
/// `'a` is how long the pattern lives and `'r` how long the chain of frames
/// does, which is only as long as the call that is matching.
enum Rest<'a, 'r> {
    /// Nothing is left, so the match ends here.
    Done,
    /// These pieces in order, then whatever follows them.
    Seq {
        pieces: &'a [Node],
        next: &'r Rest<'a, 'r>,
    },
    /// A group closes here, taking what was read since `from`.
    Close {
        index: usize,
        from: usize,
        next: &'r Rest<'a, 'r>,
    },
    /// One turn of a repetition ended here.
    Again {
        node: &'a Node,
        least: u32,
        most: Option<u32>,
        greed: Greed,
        clears: Option<usize>,
        done: u32,
        from: usize,
        /// What the groups held when the turn began, which says whether a
        /// turn that read nothing still left the match somewhere new.
        writes: u64,
        next: &'r Rest<'a, 'r>,
    },
    /// A call to a group's body ends here, so what follows it is read at the
    /// level the call was written at rather than at the one inside it.
    Leave { next: &'r Rest<'a, 'r> },
    /// The match has to end at this position and nowhere else, which is how a
    /// lookbehind pins what it reads to where it was written.
    EndsAt(usize),
    /// The match has to stop no later than this position, which bounds what a
    /// piece read inside an absent group may cover.
    NoFurtherThan(usize),
}

/// Where a group's text sits in the subject, counted in characters.
pub type Slot = Option<(usize, usize)>;

/// What a whole match read.
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub slots: Vec<Slot>,
}

/// How many pieces one match may try before the engine gives up.
const STEP_BUDGET: u64 = 20_000_000;

/// How many pieces a match tries, past eight for each character of the
/// subject, before it starts remembering where it failed. A match that
/// finishes sooner does not pay for keeping the record.
const STEPS_BEFORE_REMEMBERING: u64 = 4096;

/// How many pieces deep one match may go. Each sits on a stack frame, and a
/// pattern that would nest further than this is one no answer is waiting for.
const NESTING_LIMIT: u32 = 2_000_000;

/// How many pieces deep a match goes on one stack before it moves on to a
/// fresh one, and how large each fresh one is. A stack's pages are only
/// taken as they are reached.
const NESTING_PER_STACK: u32 = 10_000;
const STACK_SEGMENT_BYTES: usize = 64 * 1024 * 1024;

/// A hasher for the places a match failed at, whose keys are two digests and
/// a position the engine worked out itself, so mixing a word at a time keeps
/// them apart without the work SipHash does.
#[derive(Default)]
pub struct PlaceHasher(u64);

impl std::hash::Hasher for PlaceHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_usize(&mut self, word: usize) {
        self.write_u64(word as u64);
    }
}

type PlaceHashing = std::hash::BuildHasherDefault<PlaceHasher>;

pub struct Matcher<'a> {
    letters: &'a [char],
    /// Where the search began, which `\G` stands for.
    search_start: usize,
    slots: Vec<Slot>,
    /// What each group took at each call level it matched at, so a reference
    /// written with a level reads the one belonging to its own turn. It is
    /// empty until a group first closes.
    levelled: Vec<Vec<(u32, (usize, usize))>>,
    /// The body of each group by number, so `\g<name>` can match it again.
    /// It is empty until a call first reads it.
    bodies: Vec<Option<&'a Node>>,
    root: &'a Node,
    names: &'a [Option<String>],
    /// Where `\K` said the reported match begins.
    keep: Option<usize>,
    steps: u64,
    depth: u32,
    /// When the match has to be given up on, for a pattern that was written
    /// with a time limit. None where it may take as long as it takes.
    deadline: Option<std::time::Instant>,
    /// Whether the match was given up on rather than failing on its own.
    pub timed_out: bool,
    /// How many pieces deep the match is. Each one sits on a stack frame, so
    /// a pattern that would nest further than this is given up on rather
    /// than run out of stack.
    nesting: u32,

    /// Whether the pattern captures anything, which decides whether a branch
    /// has to copy the slots before trying it.
    captures: bool,

    /// Whether the pattern is one whose failures can be remembered, and the
    /// places it failed to carry on from: what was left to match, and where.
    can_remember: bool,
    failures: std::collections::HashSet<(u64, u64, usize), PlaceHashing>,
}

impl<'a> Matcher<'a> {
    pub fn new(letters: &'a [char], names: &'a [Option<String>], root: &'a Node) -> Self {
        Self {
            letters,
            search_start: 0,
            slots: vec![None; names.len()],
            levelled: Vec::new(),
            bodies: Vec::new(),
            root,
            names,
            keep: None,
            steps: 0,
            depth: 0,
            deadline: None,
            timed_out: false,
            nesting: 0,
            captures: names.len() > 1,
            can_remember: root.failures_can_be_remembered(),
            failures: std::collections::HashSet::default(),
        }
    }

    /// Give the match a time limit, after which it is given up on.
    pub fn give_up_after(&mut self, held: std::time::Duration) {
        self.deadline = Some(std::time::Instant::now() + held);
    }

    /// Whether the match has run past the time it was given. The clock is
    /// read once every so many pieces rather than on each one.
    fn out_of_time(&mut self) -> bool {
        let Some(deadline) = self.deadline else {
            return false;
        };
        if !self.steps.is_multiple_of(512) {
            return false;
        }
        if std::time::Instant::now() >= deadline {
            self.timed_out = true;
            return true;
        }
        false
    }

    /// The leftmost match at or after `from`, or None when there is none.
    pub fn search(&mut self, root: &'a Node, from: usize) -> Option<Found> {
        self.search_start = from;
        self.failures.clear();
        let beginnings = root.beginnings();
        let mut at = from;
        loop {
            self.reset();
            if self.timed_out {
                return None;
            }
            if let Some(end) = self.run(root, at, &Rest::Done) {
                return Some(Found {
                    start: self.keep.unwrap_or(at),
                    end,
                    slots: std::mem::take(&mut self.slots),
                });
            }
            if at >= self.letters.len() {
                return None;
            }
            at = match beginnings {
                crate::regexp::node::Beginnings::Anywhere => at + 1,
                crate::regexp::node::Beginnings::AtSearchStart => return None,
                crate::regexp::node::Beginnings::AtLineStarts => {
                    let offset = self.letters[at..]
                        .iter()
                        .position(|letter| *letter == '\n')?;
                    at + offset + 1
                }
            };
        }
    }

    /// The match that begins at `at` exactly, or None when there is none.
    pub fn match_at(&mut self, root: &'a Node, at: usize) -> Option<Found> {
        self.search_start = at;
        self.failures.clear();
        self.reset();
        let end = self.run(root, at, &Rest::Done)?;
        Some(Found {
            start: self.keep.unwrap_or(at),
            end,
            slots: std::mem::take(&mut self.slots),
        })
    }

    /// Whether a match begins at `at` exactly.
    pub fn matches_at(&mut self, root: &'a Node, at: usize) -> bool {
        self.search_start = at;
        self.failures.clear();
        self.reset();
        self.run(root, at, &Rest::Done).is_some()
    }

    fn reset(&mut self) {
        self.slots.iter_mut().for_each(|slot| *slot = None);
        self.keep = None;
        self.steps = 0;
        self.depth = 0;
        self.nesting = 0;
    }

    /// Whether the match was given up on rather than failing on its own.
    pub fn gave_up(&self) -> bool {
        self.timed_out
    }

    /// What every group holds right now, as one number. A turn of a
    /// repetition that reads nothing and leaves this unchanged has left the
    /// match where it already was, so the loop ends there.
    fn state_mark(&self) -> u64 {
        let mut mark: u64 = 0xcbf2_9ce4_8422_2325;
        for slot in &self.slots {
            let held = match slot {
                Some((from, to)) => (*from as u64) << 32 | (*to as u64) | 1 << 63,
                None => 0,
            };
            mark = (mark ^ held).wrapping_mul(0x100_0000_01b3);
        }
        mark
    }

    /// Forget what the groups written inside a repetition read, which is what
    /// keeps a backreference in one turn from reaching the turn before.
    fn forget(&mut self, clears: Option<usize>) {
        if let Some(index) = clears
            && let Some(slot) = self.slots.get_mut(index)
        {
            *slot = None;
        }
    }

    fn saved(&self) -> Vec<Slot> {
        if self.captures {
            return self.slots.clone();
        }
        Vec::new()
    }

    fn restore(&mut self, saved: Vec<Slot>) {
        if self.captures {
            self.slots = saved;
        }
    }

    fn word_at(&self, at: usize) -> bool {
        self.letters
            .get(at)
            .is_some_and(|held| held.is_alphanumeric() || *held == '_')
    }

    /// Match `node` at `at`, then whatever `rest` says follows.
    fn run<'r>(&mut self, node: &'a Node, at: usize, rest: &'r Rest<'a, 'r>) -> Option<usize> {
        self.steps += 1;
        if self.steps > STEP_BUDGET || self.out_of_time() {
            return None;
        }
        if self.nesting >= NESTING_LIMIT {
            self.timed_out = true;
            return None;
        }
        self.nesting += 1;
        let answer = if self.nesting.is_multiple_of(NESTING_PER_STACK) {
            match crate::corosensei::stack::DefaultStack::new(STACK_SEGMENT_BYTES) {
                Ok(stack) => crate::corosensei::on_stack(stack, || self.run_piece(node, at, rest)),
                Err(_) => {
                    self.timed_out = true;
                    None
                }
            }
        } else {
            self.run_piece(node, at, rest)
        };
        self.nesting -= 1;
        answer
    }

    fn run_piece<'r>(
        &mut self,
        node: &'a Node,
        at: usize,
        rest: &'r Rest<'a, 'r>,
    ) -> Option<usize> {
        match node {
            Node::Empty => self.carry_on(rest, at),
            Node::Letter(letter) => {
                if self.letters.get(at) == Some(letter) {
                    return self.carry_on(rest, at + 1);
                }
                None
            }
            Node::Letters(run) => {
                let stop = at + run.len();
                if stop > self.letters.len() || self.letters[at..stop] != run[..] {
                    return None;
                }
                self.carry_on(rest, stop)
            }
            Node::AnyChar { newline } => match self.letters.get(at) {
                Some('\n') if !newline => None,
                Some(_) => self.carry_on(rest, at + 1),
                None => None,
            },
            Node::Class(class) => match self.letters.get(at) {
                Some(letter) if in_class(class, *letter) => self.carry_on(rest, at + 1),
                _ => None,
            },
            Node::LineStart => {
                // A line starts at the beginning of the subject and after
                // every newline but one closing it, since there is no line
                // after that one.
                let opens =
                    at == 0 || (self.letters.get(at - 1) == Some(&'\n') && at < self.letters.len());
                if opens {
                    return self.carry_on(rest, at);
                }
                None
            }
            Node::LineEnd => {
                if at == self.letters.len() || self.letters.get(at) == Some(&'\n') {
                    return self.carry_on(rest, at);
                }
                None
            }
            Node::SubjectStart => {
                if at == 0 {
                    return self.carry_on(rest, at);
                }
                None
            }
            Node::SubjectEnd => {
                if at == self.letters.len() {
                    return self.carry_on(rest, at);
                }
                None
            }
            Node::SubjectEndBeforeNewline => {
                let length = self.letters.len();
                if at == length || (at + 1 == length && self.letters[at] == '\n') {
                    return self.carry_on(rest, at);
                }
                None
            }
            Node::SearchStart => {
                if at == self.search_start {
                    return self.carry_on(rest, at);
                }
                None
            }
            Node::WordBoundary { negated } => {
                let before = at > 0 && self.word_at(at - 1);
                let after = self.word_at(at);
                if (before != after) != *negated {
                    return self.carry_on(rest, at);
                }
                None
            }
            Node::KeepOut => {
                let held = self.keep;
                self.keep = Some(at);
                match self.carry_on(rest, at) {
                    Some(end) => Some(end),
                    None => {
                        self.keep = held;
                        None
                    }
                }
            }
            Node::Grapheme => match self.grapheme_end(at) {
                Some(end) => self.carry_on(rest, end),
                None => None,
            },
            Node::Concat(pieces) => self.sequence(pieces, at, rest),
            Node::Alternate(branches) => {
                for branch in branches {
                    let saved = self.saved();
                    if let Some(end) = self.run(branch, at, rest) {
                        return Some(end);
                    }
                    self.restore(saved);
                }
                None
            }
            Node::Repeat {
                node,
                least,
                most,
                greed,
                clears,
            } => self.repeat(node, *least, *most, *greed, *clears, 0, at, rest),
            Node::Capture { index, node } => {
                let saved = self.slots[*index];
                let frame = Rest::Close {
                    index: *index,
                    from: at,
                    next: rest,
                };
                match self.run(node, at, &frame) {
                    Some(end) => Some(end),
                    None => {
                        self.slots[*index] = saved;
                        None
                    }
                }
            }
            Node::Group(node) => self.run(node, at, rest),
            Node::Atomic(node) => {
                let saved = self.saved();
                match self.run(node, at, &Rest::Done) {
                    Some(end) => match self.carry_on(rest, end) {
                        Some(done) => Some(done),
                        None => {
                            self.restore(saved);
                            None
                        }
                    },
                    None => {
                        self.restore(saved);
                        None
                    }
                }
            }
            Node::Look {
                behind,
                negated,
                node,
            } => self.look(*behind, *negated, node, at, rest),
            Node::Backreference {
                target,
                folded,
                level,
            } => self.backreference(target, *folded, *level, at, rest),
            Node::Call(target) => {
                let index = self.slot_index(target)?;
                if self.bodies.is_empty() {
                    self.bodies = group_bodies(self.root, self.names.len());
                }
                let body = self.bodies.get(index).copied().flatten()?;
                if self.depth > 48 {
                    return None;
                }
                self.depth += 1;
                // A call reads the group's pattern again and the group takes
                // what that read, so the name holds the latest of them.
                let leave = Rest::Leave { next: rest };
                // The whole pattern called again takes no group of its own,
                // since what it matches is the match itself.
                if index == 0 {
                    let outcome = self.run(body, at, &leave);
                    self.depth -= 1;
                    return outcome;
                }
                let frame = Rest::Close {
                    index,
                    from: at,
                    next: &leave,
                };
                let saved = self.slots[index];
                let outcome = self.run(body, at, &frame);
                self.depth -= 1;
                if outcome.is_none() {
                    self.slots[index] = saved;
                }
                outcome
            }
            Node::Absent(node) => self.absent(node, at, rest),
            Node::Conditional {
                target,
                then_node,
                else_node,
            } => {
                let taken = self
                    .slot_index(target)
                    .and_then(|index| self.slots.get(index).copied().flatten())
                    .is_some();
                let branch = if taken { then_node } else { else_node };
                self.run(branch, at, rest)
            }
        }
    }

    /// Where the character a reader sees at `at` ends.
    fn grapheme_end(&self, at: usize) -> Option<usize> {
        let mut cursor = self.carried_end(at)?;
        // A run joined by a zero-width joiner reads as one character.
        while self.letters.get(cursor) == Some(&'\u{200d}') {
            match self.carried_end(cursor + 1) {
                Some(end) => cursor = end,
                None => return Some(cursor),
            }
        }
        Some(cursor)
    }

    /// Where one base together with everything carried on it ends.
    fn carried_end(&self, at: usize) -> Option<usize> {
        let base = *self.letters.get(at)?;
        let mut cursor = at + 1;
        // A carriage return and the newline after it are one character.
        if base == '\r' && self.letters.get(cursor) == Some(&'\n') {
            return Some(cursor + 1);
        }
        while self
            .letters
            .get(cursor)
            .is_some_and(|held| super::classes::is_carried(*held))
        {
            cursor += 1;
        }
        Some(cursor)
    }

    /// Match each piece of a sequence in turn, the frame for the remainder
    /// built as each piece is reached.
    fn sequence<'r>(
        &mut self,
        pieces: &'a [Node],
        at: usize,
        rest: &'r Rest<'a, 'r>,
    ) -> Option<usize> {
        let Some((first, others)) = pieces.split_first() else {
            return self.carry_on(rest, at);
        };
        if others.is_empty() {
            return self.run(first, at, rest);
        }
        let frame = Rest::Seq {
            pieces: others,
            next: rest,
        };
        self.run(first, at, &frame)
    }

    /// Carry on with whatever the frames say follows. Past a number of
    /// steps, a pattern whose failures can be remembered skips a place it
    /// already failed to carry on from, which keeps a pattern that would
    /// try the same places over and over to time in step with the subject.
    fn carry_on<'r>(&mut self, rest: &'r Rest<'a, 'r>, at: usize) -> Option<usize> {
        self.steps += 1;
        if self.steps > STEP_BUDGET || self.out_of_time() {
            return None;
        }
        if !self.remembering(rest) {
            return self.carry_on_frame(rest, at);
        }
        let (first, second) = remaining_signature(rest);
        let place = (first, second, at);
        if self.failures.contains(&place) {
            return None;
        }
        let answer = self.carry_on_frame(rest, at);
        if answer.is_none() && !self.timed_out && self.steps <= STEP_BUDGET {
            self.failures.insert(place);
        }
        answer
    }

    fn carry_on_frame<'r>(&mut self, rest: &'r Rest<'a, 'r>, at: usize) -> Option<usize> {
        match rest {
            Rest::Done => Some(at),
            Rest::Leave { next } => {
                self.depth -= 1;
                let answer = self.carry_on(next, at);
                self.depth += 1;
                answer
            }
            Rest::EndsAt(wanted) => {
                if at == *wanted {
                    return Some(at);
                }
                None
            }
            Rest::NoFurtherThan(limit) => {
                if at > *limit {
                    return None;
                }
                Some(at)
            }
            Rest::Seq { pieces, next } => self.sequence(pieces, at, next),
            Rest::Close { index, from, next } => {
                let saved = self.slots[*index];
                self.slots[*index] = Some((*from, at));
                // What the group took at this call level, which a reference
                // written with a level reads back.
                if self.levelled.len() <= *index {
                    self.levelled
                        .resize(self.names.len().max(*index + 1), Vec::new());
                }
                self.levelled[*index].push((self.depth, (*from, at)));
                match self.carry_on(next, at) {
                    Some(end) => Some(end),
                    None => {
                        self.levelled[*index].pop();
                        self.slots[*index] = saved;
                        None
                    }
                }
            }
            Rest::Again {
                node,
                least,
                most,
                greed,
                clears,
                done,
                from,
                writes,
                next,
            } => {
                // A turn that read nothing and wrote no group ends the
                // repetition, which is what keeps `(a?)*` from turning
                // forever. One that wrote a group left the loop somewhere it
                // has not been, so it carries on.
                if at == *from && self.state_mark() == *writes {
                    return self.carry_on(next, at);
                }
                self.repeat(node, *least, *most, *greed, *clears, *done, at, next)
            }
        }
    }

    /// Whether `node` reads the character at `at`, for a node that reads one
    /// character and nothing else, or None for any other node.
    fn reads_one_letter(&self, node: &Node, at: usize) -> Option<bool> {
        match node {
            Node::Letter(letter) => Some(self.letters.get(at) == Some(letter)),
            Node::AnyChar { newline } => Some(
                self.letters
                    .get(at)
                    .is_some_and(|held| *held != '\n' || *newline),
            ),
            Node::Class(class) => Some(
                self.letters
                    .get(at)
                    .is_some_and(|held| in_class(class, *held)),
            ),
            _ => None,
        }
    }

    /// A repetition of a node that reads one character, run as a loop over
    /// the characters it can read rather than a frame for each, so its
    /// length is not held to how deep a match may nest.
    #[allow(clippy::too_many_arguments)]
    fn repeat_letters<'r>(
        &mut self,
        node: &'a Node,
        least: u32,
        most: Option<u32>,
        greed: Greed,
        done: u32,
        at: usize,
        rest: &'r Rest<'a, 'r>,
    ) -> Option<usize> {
        let fewest = least.saturating_sub(done) as usize;
        let most_left = most.map(|counted| counted.saturating_sub(done) as usize);
        let mut run = 0;
        while most_left.is_none_or(|counted| run < counted)
            && self.reads_one_letter(node, at + run) == Some(true)
        {
            run += 1;
        }
        if run < fewest {
            return None;
        }
        let lengths: Box<dyn Iterator<Item = usize>> = match greed {
            Greed::Greedy => Box::new((fewest..=run).rev()),
            Greed::Lazy => Box::new(fewest..=run),
            Greed::Possessive => Box::new(std::iter::once(run)),
        };
        for taken in lengths {
            let saved = self.saved();
            if let Some(end) = self.carry_on(rest, at + taken) {
                return Some(end);
            }
            self.restore(saved);
            if self.timed_out || self.steps > STEP_BUDGET {
                return None;
            }
        }
        None
    }

    /// A greedy repetition of alternatives whose first reads one character.
    /// The turns that take the first alternative run as a loop, and from the
    /// furthest of them back, each place tries the other alternatives and
    /// then stopping there, which is the order a turn at a time would try
    /// them in.
    #[allow(clippy::too_many_arguments)]
    fn repeat_led_by_a_letter<'r>(
        &mut self,
        node: &'a Node,
        first: &'a Node,
        others: &'a [Node],
        least: u32,
        most: Option<u32>,
        done: u32,
        at: usize,
        rest: &'r Rest<'a, 'r>,
    ) -> Option<usize> {
        let room = |counted: u32| most.is_none_or(|limit| counted < limit);
        let mut run = 0;
        while room(done + run as u32) && self.reads_one_letter(first, at + run) == Some(true) {
            run += 1;
        }
        for taken in (0..=run).rev() {
            let counted = done + taken as u32;
            let place = at + taken;
            if room(counted) {
                for branch in others {
                    let saved = self.saved();
                    let frame = Rest::Again {
                        node,
                        least,
                        most,
                        greed: Greed::Greedy,
                        clears: None,
                        done: counted + 1,
                        from: place,
                        writes: self.state_mark(),
                        next: rest,
                    };
                    if let Some(end) = self.run(branch, place, &frame) {
                        return Some(end);
                    }
                    self.restore(saved);
                }
            }
            if counted >= least {
                let saved = self.saved();
                if let Some(end) = self.carry_on(rest, place) {
                    return Some(end);
                }
                self.restore(saved);
            }
            if self.timed_out || self.steps > STEP_BUDGET {
                return None;
            }
        }
        None
    }

    /// A lazy repetition of alternatives whose first reads one character.
    /// Each place the first alternative reaches tries what follows the
    /// repetition before taking another turn, as a loop. From the furthest
    /// place back, each then tries the other alternatives, which is the order
    /// a turn at a time would try them in.
    #[allow(clippy::too_many_arguments)]
    fn repeat_lazily_led_by_a_letter<'r>(
        &mut self,
        node: &'a Node,
        first: &'a Node,
        others: &'a [Node],
        least: u32,
        most: Option<u32>,
        done: u32,
        at: usize,
        rest: &'r Rest<'a, 'r>,
    ) -> Option<usize> {
        let room = |counted: u32| most.is_none_or(|limit| counted < limit);
        // What is left to match from a place the repetition reached after
        // some turns, as a failure there is remembered.
        let turned = |counted: u32| {
            let frame = Rest::Again {
                node,
                least,
                most,
                greed: Greed::Lazy,
                clears: None,
                done: counted,
                from: 0,
                writes: 0,
                next: rest,
            };
            remaining_signature(&frame)
        };
        let mut run = 0;
        // How many places from `at` on are left to try the other
        // alternatives at: every place reached, unless the last of them is
        // one the repetition already failed to carry on from.
        let mut reached = loop {
            let counted = done + run as u32;
            let place = at + run;
            self.steps += 1;
            if self.remembering(rest) {
                let (first_part, second_part) = turned(counted);
                if self.failures.contains(&(first_part, second_part, place)) {
                    break run;
                }
            }
            if counted >= least {
                let saved = self.saved();
                if let Some(end) = self.carry_on(rest, place) {
                    return Some(end);
                }
                self.restore(saved);
                if self.timed_out || self.steps > STEP_BUDGET {
                    return None;
                }
            }
            if !room(counted) || self.reads_one_letter(first, place) != Some(true) {
                break run + 1;
            }
            run += 1;
        };
        while reached > 0 {
            reached -= 1;
            let taken = reached;
            let counted = done + taken as u32;
            let place = at + taken;
            if !room(counted) {
                self.remember_failure(rest, turned(counted), place);
                continue;
            }
            for branch in others {
                let saved = self.saved();
                let frame = Rest::Again {
                    node,
                    least,
                    most,
                    greed: Greed::Lazy,
                    clears: None,
                    done: counted + 1,
                    from: place,
                    writes: self.state_mark(),
                    next: rest,
                };
                if let Some(end) = self.run(branch, place, &frame) {
                    return Some(end);
                }
                self.restore(saved);
            }
            if self.timed_out || self.steps > STEP_BUDGET {
                return None;
            }
            self.remember_failure(rest, turned(counted), place);
        }
        None
    }

    /// Whether a failure to carry on with `rest` is one to remember, which
    /// it is once a pattern whose failures can be remembered has tried more
    /// pieces than it would in step with the subject.
    fn remembering(&self, rest: &Rest<'a, '_>) -> bool {
        self.can_remember
            && !matches!(rest, Rest::Done)
            && self.steps > self.letters.len() as u64 * 8 + STEPS_BEFORE_REMEMBERING
    }

    /// Remember that what `signature` stands for failed at `place`, when the
    /// match is remembering failures and is still running.
    fn remember_failure(&mut self, rest: &Rest<'a, '_>, signature: (u64, u64), place: usize) {
        if self.remembering(rest) && !self.timed_out && self.steps <= STEP_BUDGET {
            self.failures.insert((signature.0, signature.1, place));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn repeat<'r>(
        &mut self,
        node: &'a Node,
        least: u32,
        most: Option<u32>,
        greed: Greed,
        clears: Option<usize>,
        done: u32,
        at: usize,
        rest: &'r Rest<'a, 'r>,
    ) -> Option<usize> {
        if clears.is_none() && self.reads_one_letter(node, at).is_some() {
            return self.repeat_letters(node, least, most, greed, done, at, rest);
        }
        if clears.is_none()
            && greed != Greed::Possessive
            && let Node::Alternate(branches) = without_groups(node)
            && let Some((first, others)) = branches.split_first()
            && self.reads_one_letter(first, at).is_some()
        {
            if greed == Greed::Lazy {
                return self.repeat_lazily_led_by_a_letter(
                    node, first, others, least, most, done, at, rest,
                );
            }
            return self.repeat_led_by_a_letter(node, first, others, least, most, done, at, rest);
        }
        let room = most.is_none_or(|counted| done < counted);
        if done < least {
            let frame = Rest::Again {
                node,
                least,
                most,
                greed,
                clears,
                done: done + 1,
                from: at,
                writes: self.state_mark(),
                next: rest,
            };
            self.forget(clears);
            return self.run(node, at, &frame);
        }
        match greed {
            Greed::Greedy => {
                if room {
                    let saved = self.saved();
                    let frame = Rest::Again {
                        node,
                        least,
                        most,
                        greed,
                        clears,
                        done: done + 1,
                        from: at,
                        writes: self.state_mark(),
                        next: rest,
                    };
                    self.forget(clears);
                    if let Some(end) = self.run(node, at, &frame) {
                        return Some(end);
                    }
                    self.restore(saved);
                }
                self.carry_on(rest, at)
            }
            Greed::Lazy => {
                let saved = self.saved();
                if let Some(end) = self.carry_on(rest, at) {
                    return Some(end);
                }
                self.restore(saved);
                if room {
                    let frame = Rest::Again {
                        node,
                        least,
                        most,
                        greed,
                        clears,
                        done: done + 1,
                        from: at,
                        writes: self.state_mark(),
                        next: rest,
                    };
                    self.forget(clears);
                    return self.run(node, at, &frame);
                }
                None
            }
            Greed::Possessive => {
                let mut cursor = at;
                let mut counted = done;
                while most.is_none_or(|limit| counted < limit) {
                    let Some(end) = self.run(node, cursor, &Rest::Done) else {
                        break;
                    };
                    if end == cursor {
                        break;
                    }
                    cursor = end;
                    counted += 1;
                }
                if counted < least {
                    return None;
                }
                self.carry_on(rest, cursor)
            }
        }
    }

    fn look<'r>(
        &mut self,
        behind: bool,
        negated: bool,
        node: &'a Node,
        at: usize,
        rest: &'r Rest<'a, 'r>,
    ) -> Option<usize> {
        let saved = self.saved();
        let found = if behind {
            // A lookbehind reads text ending where it is written, so every
            // place it could start is tried, nearest first, no further back
            // than the most it can read.
            let earliest = node
                .longest_reach()
                .map_or(0, |reach| at.saturating_sub(reach));
            (earliest..=at).rev().any(|from| {
                let taken = self.saved();
                if self.run(node, from, &Rest::EndsAt(at)).is_some() {
                    return true;
                }
                self.restore(taken);
                false
            })
        } else {
            self.run(node, at, &Rest::Done).is_some()
        };
        if found == negated {
            self.restore(saved);
            return None;
        }
        if negated {
            self.restore(saved.clone());
        }
        match self.carry_on(rest, at) {
            Some(end) => Some(end),
            None => {
                self.restore(saved);
                None
            }
        }
    }

    fn backreference<'r>(
        &mut self,
        target: &Target,
        folded: bool,
        level: Option<isize>,
        at: usize,
        rest: &'r Rest<'a, 'r>,
    ) -> Option<usize> {
        // A name written on more than one group stands for whichever of them
        // matched, so each is tried in turn.
        for index in self.slot_indexes(target) {
            let held = match level {
                // A reference naming a call level reads what the group took
                // at that level, which is what tells one turn of a recursive
                // pattern from the turns around it.
                Some(level) => {
                    let wanted = self.depth as isize + level;
                    self.levelled
                        .get(index)
                        .and_then(|held| {
                            held.iter()
                                .rev()
                                .find(|(depth, _)| *depth as isize == wanted)
                        })
                        .map(|(_, span)| *span)
                }
                None => self.slots.get(index).copied().flatten(),
            };
            let Some((from, to)) = held else {
                continue;
            };
            let width = to - from;
            if at + width > self.letters.len() {
                continue;
            }
            let same = (0..width).all(|step| {
                let wanted = self.letters[from + step];
                let held = self.letters[at + step];
                held == wanted || (folded && same_folded(held, wanted))
            });
            if same && let Some(end) = self.carry_on(rest, at + width) {
                return Some(end);
            }
        }
        None
    }

    /// `(?~x)` reads as far as it can without any of what it read holding a
    /// match for `x`.
    fn absent<'r>(&mut self, node: &'a Node, at: usize, rest: &'r Rest<'a, 'r>) -> Option<usize> {
        let mut end = self.letters.len();
        loop {
            if !self.holds_a_match(node, at, end) {
                let saved = self.saved();
                if let Some(done) = self.carry_on(rest, end) {
                    return Some(done);
                }
                self.restore(saved);
            }
            if end == at {
                return None;
            }
            end -= 1;
        }
    }

    /// Whether `node` matches anywhere inside the run from `from` to `to`.
    fn holds_a_match(&mut self, node: &'a Node, from: usize, to: usize) -> bool {
        for start in from..=to {
            let saved = self.saved();
            let found = self.run(node, start, &Rest::NoFurtherThan(to)).is_some();
            self.restore(saved);
            if found {
                return true;
            }
        }
        false
    }

    fn slot_index(&self, target: &Target) -> Option<usize> {
        self.slot_indexes(target).first().copied()
    }

    /// The group numbers a target names, the ones that matched first.
    fn slot_indexes(&self, target: &Target) -> Vec<usize> {
        match target {
            Target::Numbered(index) => vec![*index],
            Target::Relative(step) => {
                let counted = self.names.len() as isize - 1;
                let index = if *step < 0 { counted + 1 + step } else { *step };
                if index > 0 {
                    vec![index as usize]
                } else {
                    Vec::new()
                }
            }
            Target::Named(name) => {
                let mut found: Vec<usize> = self
                    .names
                    .iter()
                    .enumerate()
                    .filter(|(_, held)| held.as_deref() == Some(name.as_str()))
                    .map(|(index, _)| index)
                    .collect();
                found.sort_by_key(|index| self.slots[*index].is_none());
                found
            }
        }
    }
}

/// Whether two characters are the same once case is set aside.
/// Two numbers that together stand for what is left to match: each frame's
/// place in the pattern, and the turn count of a repetition whose count can
/// still decide anything. Where a group began and what the groups hold are
/// left out, since a pattern whose failures are remembered never reads them
/// to decide whether it can carry on.
fn remaining_signature(rest: &Rest<'_, '_>) -> (u64, u64) {
    let mut first: u64 = 0xcbf2_9ce4_8422_2325;
    let mut second: u64 = 0x8422_2325_cbf2_9ce4;
    let mut mix = |value: u64| {
        first = (first ^ value).wrapping_mul(0x100_0000_01b3);
        second = (second.rotate_left(5) ^ value).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    };
    let mut frame = rest;
    loop {
        match frame {
            Rest::Done => {
                mix(1);
                break;
            }
            Rest::EndsAt(place) => {
                mix(2);
                mix(*place as u64);
                break;
            }
            Rest::NoFurtherThan(place) => {
                mix(3);
                mix(*place as u64);
                break;
            }
            Rest::Leave { next } => {
                mix(4);
                frame = next;
            }
            Rest::Seq { pieces, next } => {
                mix(5);
                mix(pieces.as_ptr() as u64);
                mix(pieces.len() as u64);
                frame = next;
            }
            Rest::Close { index, next, .. } => {
                mix(6);
                mix(*index as u64);
                frame = next;
            }
            Rest::Again {
                node,
                least,
                most,
                done,
                next,
                ..
            } => {
                mix(7);
                mix(*node as *const Node as u64);
                let counted = match most {
                    None => (*done).min(*least),
                    Some(_) => *done,
                };
                mix(u64::from(counted));
                frame = next;
            }
        }
    }
    (first, second)
}

fn same_folded(held: char, wanted: char) -> bool {
    held.to_lowercase().eq(wanted.to_lowercase())
}

/// The body of each numbered group, so a call can match it again.
/// The body of each of a pattern's `count` groups by number, the whole
/// pattern standing as group zero, which `\g<0>` calls.
fn group_bodies(root: &Node, count: usize) -> Vec<Option<&Node>> {
    let mut bodies = vec![None; count];
    collect_bodies(root, &mut bodies);
    if let Some(whole) = bodies.first_mut() {
        *whole = Some(root);
    }
    bodies
}

fn collect_bodies<'a>(node: &'a Node, bodies: &mut Vec<Option<&'a Node>>) {
    match node {
        Node::Capture { index, node } => {
            if *index < bodies.len() {
                bodies[*index] = Some(node.as_ref());
            }
            collect_bodies(node, bodies);
        }
        Node::Concat(pieces) | Node::Alternate(pieces) => {
            for piece in pieces {
                collect_bodies(piece, bodies);
            }
        }
        Node::Repeat { node, .. }
        | Node::Group(node)
        | Node::Atomic(node)
        | Node::Look { node, .. }
        | Node::Absent(node) => collect_bodies(node, bodies),
        Node::Conditional {
            then_node,
            else_node,
            ..
        } => {
            collect_bodies(then_node, bodies);
            collect_bodies(else_node, bodies);
        }
        _ => {}
    }
}

/// What a node stands for under the groups that report nothing around it.
fn without_groups(node: &Node) -> &Node {
    match node {
        Node::Group(inner) => without_groups(inner),
        other => other,
    }
}
