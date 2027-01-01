use std::rc::Rc;

use super::Object;

/// The fewest elements a range slice shares with its source rather than
/// copies. Below it a copy costs less than the shared storage.
pub const SHARED_SLICE_MINIMUM: usize = 64;

/// The elements of an Array: its own, or, while `shared` is set, a range of
/// elements it shares with the arrays sliced from the same source until one
/// of them is written. `own` is empty while `shared` is set.
#[derive(Debug)]
pub struct ArrayItems {
    own: Vec<Object>,
    shared: Option<Box<SharedRange>>,
}

#[derive(Debug)]
struct SharedRange {
    elements: Rc<Vec<Object>>,
    start: usize,
    end: usize,
}

impl PartialEq for ArrayItems {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl ArrayItems {
    /// The elements this array's range is cut from, when it shares them.
    pub fn shared_elements(&self) -> Option<&Rc<Vec<Object>>> {
        self.shared.as_ref().map(|range| &range.elements)
    }

    /// The elements from `start` to `end`, as an array of their own. A range
    /// of at least `SHARED_SLICE_MINIMUM` elements shares this array's
    /// storage, which this array then also reads through.
    pub fn slice(&mut self, start: usize, end: usize) -> ArrayItems {
        if end - start < SHARED_SLICE_MINIMUM {
            return self[start..end].to_vec().into();
        }
        let (elements, from) = match &self.shared {
            Some(range) => (Rc::clone(&range.elements), range.start),
            None => {
                let elements = Rc::new(std::mem::take(&mut self.own));
                self.shared = Some(Box::new(SharedRange {
                    elements: Rc::clone(&elements),
                    start: 0,
                    end: elements.len(),
                }));
                (elements, 0)
            }
        };
        ArrayItems {
            own: Vec::new(),
            shared: Some(Box::new(SharedRange {
                elements,
                start: from + start,
                end: from + end,
            })),
        }
    }

    /// The elements as a Vec this array alone holds, copying its range out
    /// of shared storage the first time it is written.
    fn owned(&mut self) -> &mut Vec<Object> {
        if let Some(range) = self.shared.take() {
            self.own = match Rc::try_unwrap(range.elements) {
                Ok(mut alone) => {
                    alone.truncate(range.end);
                    alone.drain(..range.start);
                    alone
                }
                Err(shared) => shared[range.start..range.end].to_vec(),
            };
        }
        &mut self.own
    }

    /// The elements this array keeps room for, with storage it shares split
    /// evenly among the arrays sharing it.
    pub fn capacity(&self) -> usize {
        match &self.shared {
            Some(range) => range.elements.capacity() / Rc::strong_count(&range.elements),
            None => self.own.capacity(),
        }
    }

    pub fn push(&mut self, element: Object) {
        self.owned().push(element);
    }

    pub fn pop(&mut self) -> Option<Object> {
        self.owned().pop()
    }

    pub fn insert(&mut self, index: usize, element: Object) {
        self.owned().insert(index, element);
    }

    pub fn remove(&mut self, index: usize) -> Object {
        self.owned().remove(index)
    }

    pub fn truncate(&mut self, len: usize) {
        self.owned().truncate(len);
    }

    pub fn clear(&mut self) {
        self.shared = None;
        self.own.clear();
    }

    pub fn extend<I: IntoIterator<Item = Object>>(&mut self, elements: I) {
        self.owned().extend(elements);
    }

    pub fn extend_from_slice(&mut self, elements: &[Object]) {
        self.owned().extend_from_slice(elements);
    }

    pub fn retain<F: FnMut(&Object) -> bool>(&mut self, keep: F) {
        self.owned().retain(keep);
    }

    pub fn drain<R: std::ops::RangeBounds<usize>>(
        &mut self,
        range: R,
    ) -> std::vec::Drain<'_, Object> {
        self.owned().drain(range)
    }

    pub fn split_off(&mut self, at: usize) -> Vec<Object> {
        self.owned().split_off(at)
    }

    pub fn splice<R, I>(&mut self, range: R, replacement: I) -> Vec<Object>
    where
        R: std::ops::RangeBounds<usize>,
        I: IntoIterator<Item = Object>,
    {
        self.owned().splice(range, replacement).collect()
    }

    pub fn resize(&mut self, len: usize, filler: Object) {
        self.owned().resize(len, filler);
    }

    pub fn dedup_by_key<K: PartialEq, F: FnMut(&mut Object) -> K>(&mut self, key: F) {
        self.owned().dedup_by_key(key);
    }

    /// Lets go of the elements without freeing them, handing back what held
    /// them, for the collector to free once every array in a cycle has let go.
    pub fn release(&mut self) -> Released {
        match self.shared.take() {
            Some(range) => Released::Shared(range.elements),
            None => Released::Own(std::mem::take(&mut self.own)),
        }
    }
}

/// What an array let go of.
pub enum Released {
    Own(Vec<Object>),
    Shared(Rc<Vec<Object>>),
}

impl From<Vec<Object>> for ArrayItems {
    fn from(elements: Vec<Object>) -> Self {
        ArrayItems {
            own: elements,
            shared: None,
        }
    }
}

impl FromIterator<Object> for ArrayItems {
    fn from_iter<I: IntoIterator<Item = Object>>(elements: I) -> Self {
        Vec::from_iter(elements).into()
    }
}

impl std::ops::Deref for ArrayItems {
    type Target = [Object];

    fn deref(&self) -> &[Object] {
        match &self.shared {
            Some(range) => &range.elements[range.start..range.end],
            None => &self.own,
        }
    }
}

impl std::ops::DerefMut for ArrayItems {
    fn deref_mut(&mut self) -> &mut [Object] {
        self.owned()
    }
}
