use smallvec::SmallVec;
use std::collections::HashMap;
use std::mem::size_of;
use std::num::NonZeroUsize;

#[derive(Default)]
pub(super) struct SlotTaint {
    pub(super) strings: HashMap<Box<[u8]>, usize>,
    pub(super) integers: HashMap<i64, usize>,
    sources: SmallVec<[Option<Source>; 1]>,
    payload_bytes: usize,
}

struct Source {
    name: Box<str>,
    references: NonZeroUsize,
}

impl SlotTaint {
    pub(super) fn source(&self, index: usize) -> Option<&str> {
        self.sources[index]
            .as_ref()
            .map(|source| source.name.as_ref())
    }

    pub(super) fn set_string(&mut self, key: &[u8], name: &str) {
        let old = self.strings.get(key).copied();
        if old.and_then(|index| self.source(index)) == Some(name) {
            return;
        }
        let source = self.acquire_source(name);
        if let Some(slot) = self.strings.get_mut(key) {
            *slot = source;
        } else {
            self.strings.insert(key.into(), source);
            self.payload_bytes += key.len();
        }
        if let Some(old) = old {
            self.release_source(old);
        }
    }

    pub(super) fn set_integer(&mut self, key: i64, name: &str) {
        let old = self.integers.get(&key).copied();
        if old.and_then(|index| self.source(index)) == Some(name) {
            return;
        }
        let source = self.acquire_source(name);
        self.integers.insert(key, source);
        if let Some(old) = old {
            self.release_source(old);
        }
    }

    pub(super) fn clear_string(&mut self, key: &[u8]) {
        if let Some(index) = self.strings.remove(key) {
            self.payload_bytes -= key.len();
            self.release_source(index);
        }
    }

    fn acquire_source(&mut self, name: &str) -> usize {
        let mut vacancy = None;
        for (index, entry) in self.sources.iter_mut().enumerate() {
            match entry {
                Some(source) if source.name.as_ref() == name => {
                    source.references = source.references.saturating_add(1);
                    return index;
                }
                None => {
                    vacancy.get_or_insert(index);
                }
                _ => {}
            }
        }
        self.payload_bytes += name.len();
        let source = Some(Source {
            name: name.into(),
            references: NonZeroUsize::MIN,
        });
        if let Some(index) = vacancy {
            self.sources[index] = source;
            index
        } else {
            let index = self.sources.len();
            self.sources.push(source);
            index
        }
    }

    fn release_source(&mut self, index: usize) {
        let entry = &mut self.sources[index];
        let source = entry.as_mut().expect("taint slot has a live source");
        if let Some(remaining) = NonZeroUsize::new(source.references.get() - 1) {
            source.references = remaining;
        } else {
            self.payload_bytes -= source.name.len();
            *entry = None;
        }
    }

    pub(super) fn allocated_bytes(&self) -> usize {
        size_of::<Self>()
            + self.strings.capacity() * (size_of::<(Box<[u8]>, usize)>() + 1)
            + self.integers.capacity() * (size_of::<(i64, usize)>() + 1)
            + usize::from(self.sources.spilled())
                * self.sources.capacity()
                * size_of::<Option<Source>>()
            + self.payload_bytes
    }
}
