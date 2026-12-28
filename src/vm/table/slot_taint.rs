use super::{LuaString, Val, number_to_int_key};
use crate::vm::gc::arena::Arena;
use crate::vm::string::StringData;
use std::collections::HashMap;
use std::mem::size_of;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum SlotKey {
    String(StringData),
    Integer(i64),
}

impl SlotKey {
    pub(crate) fn from_lua(key: Val, strings: &Arena<LuaString>) -> Option<Self> {
        match key {
            Val::Str(key) => Some(Self::String(strings.get(key)?.shared_data())),
            Val::Num(key) => Some(Self::Integer(number_to_int_key(key)?)),
            _ => None,
        }
    }
}

pub(super) enum SlotTaint {
    One(SlotKey, StringData),
    Many(HashMap<SlotKey, StringData>),
}

impl SlotTaint {
    pub(super) fn get(&self, key: &SlotKey) -> Option<&str> {
        let source = match self {
            Self::One(slot, source) => (slot == key).then_some(source)?,
            Self::Many(slots) => slots.get(key)?,
        };
        std::str::from_utf8(source).ok()
    }

    pub(super) fn set(&mut self, key: SlotKey, source: StringData) {
        match self {
            Self::One(slot, old_source) if *slot == key => *old_source = source,
            Self::One(slot, old_source) => {
                let entries = [(slot.clone(), old_source.clone()), (key, source)];
                *self = Self::Many(HashMap::from(entries));
            }
            Self::Many(slots) => {
                slots.insert(key, source);
            }
        }
    }

    /// Returns whether clearing the slot leaves the table entirely secure.
    pub(super) fn clear(&mut self, key: &SlotKey) -> bool {
        match self {
            Self::One(slot, _) => slot == key,
            Self::Many(slots) => {
                slots.remove(key);
                if slots.len() == 1 {
                    let (key, source) = slots.drain().next().expect("one tainted slot");
                    *self = Self::One(key, source);
                }
                false
            }
        }
    }

    pub(super) fn allocated_bytes(&self) -> usize {
        // String payloads already belong to the string allocator. A tag holds
        // a shared reference to each payload rather than copying its bytes.
        size_of::<Self>()
            + match self {
                Self::One(..) => 0,
                Self::Many(slots) => slots.capacity() * (size_of::<(SlotKey, StringData)>() + 1),
            }
    }
}
