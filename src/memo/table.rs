use std::hint::unlikely;
use std::mem;
use std::ptr;

use crate::py::{self, PyObject, PyObjectPtr, PyTypeInfo, Status};

const RETAINED_ENTRY_COUNT: usize = 1 << 16;
const RETAINED_SLOT_COUNT: usize = 1 << 18;
const SCANNED_ENTRY_COUNT: usize = 8;
const SMALLEST_SLOT_COUNT: usize = 64;
const LARGEST_ENTRY_COUNT: usize = u32::MAX as usize;
const NOT_INDEXED: usize = usize::MAX;
const EVERY_OBJECT_IS_LOOKED_UP: bool = cfg!(Py_GIL_DISABLED);

/// https://en.wikipedia.org/wiki/Hash_function#Fibonacci_hashing
const FIBONACCI_MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Clone, Copy)]
pub(super) struct SlotHash {
    unused_bits: u32,
}

impl SlotHash {
    pub(super) const fn new(slot_count: usize) -> Self {
        Self {
            unused_bits: u64::BITS - slot_count.trailing_zeros(),
        }
    }

    #[inline(always)]
    pub(super) const fn slot_of(self, address: usize) -> usize {
        ((address as u64).wrapping_mul(FIBONACCI_MULTIPLIER) >> self.unused_bits) as usize
    }

    #[inline(always)]
    const fn slot_after(self, slot: usize) -> usize {
        (slot + 1) & (u64::MAX >> self.unused_bits) as usize
    }
}

pub(super) struct MemoEntry {
    address: usize,
    copy: *mut PyObject,
}

impl MemoEntry {
    #[inline(always)]
    fn is_removed(&self) -> bool {
        self.copy.is_null()
    }
}

/// ```ignore
/// let position = table.next_position();
/// table.insert_since(position, original as usize, copy);
/// assert_eq!(table.get(original as usize), copy);
/// table.remove_since(position, original as usize);
/// table.reset();
/// ```
pub struct MemoTable {
    entries: Vec<MemoEntry>,
    removed_count: usize,
    position_by_slot: Vec<u32>,
    slot_count: usize,
    slot_hash: SlotHash,
    indexed_count: usize,
}

impl MemoTable {
    pub(super) fn new() -> Self {
        Self {
            entries: Vec::new(),
            removed_count: 0,
            position_by_slot: Vec::new(),
            slot_count: 0,
            slot_hash: SlotHash::new(SMALLEST_SLOT_COUNT),
            indexed_count: NOT_INDEXED,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.entries.len() - self.removed_count
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (usize, *mut PyObject)> + '_ {
        self.entries
            .iter()
            .filter(|entry| !entry.is_removed())
            .map(|entry| (entry.address, entry.copy))
    }

    #[inline(always)]
    pub(super) fn next_position(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn get(&mut self, address: usize) -> *mut PyObject {
        if self.entries.is_empty() {
            return ptr::null_mut();
        }
        self.index_new_entries();
        self.get_indexed(address)
    }

    #[inline(always)]
    pub(super) fn get_indexed(&self, address: usize) -> *mut PyObject {
        self.copy_at(self.find_indexed(address))
    }

    #[inline(always)]
    pub(super) fn get_since(&mut self, position: usize, address: usize) -> *mut PyObject {
        let found = self.find_since(position, address);
        self.copy_at(found)
    }

    #[inline(always)]
    fn copy_at(&self, position: Option<usize>) -> *mut PyObject {
        match position {
            Some(position) => unsafe { self.entries.get_unchecked(position).copy },
            None => ptr::null_mut(),
        }
    }

    #[inline(always)]
    pub(super) unsafe fn insert_since(
        &mut self,
        position: usize,
        address: usize,
        copy: *mut PyObject,
    ) -> Status {
        unsafe {
            copy.incref();
            if let Some(found) = self.find_since(position, address) {
                mem::replace(&mut self.entries.get_unchecked_mut(found).copy, copy).decref();
                return Status(0);
            }
            if unlikely(self.entries.len() == LARGEST_ENTRY_COUNT) {
                copy.decref();
                return py::err::no_memory();
            }
            let can_stay_indexed =
                EVERY_OBJECT_IS_LOOKED_UP && self.is_indexed() && self.has_free_slots();
            self.entries.push(MemoEntry { address, copy });
            if can_stay_indexed {
                self.index_entry(self.indexed_count);
                self.indexed_count += 1;
            }
            Status(0)
        }
    }

    pub(super) unsafe fn remove_since(&mut self, position: usize, address: usize) -> bool {
        let Some(found) = self.find_since(position, address) else {
            return false;
        };
        unsafe { self.remove_at(found) };
        true
    }

    unsafe fn remove_at(&mut self, position: usize) {
        let copy = mem::replace(&mut self.entries[position].copy, ptr::null_mut());
        if !copy.is_null() {
            self.removed_count += 1;
            unsafe { copy.decref() };
        }
    }

    pub(super) unsafe fn remove_all(&mut self) {
        for position in 0..self.entries.len() {
            unsafe { self.remove_at(position) };
        }
    }

    pub(super) unsafe fn reset(&mut self) {
        for entry in &self.entries {
            unsafe { entry.copy.decref_nullable() };
        }
        self.entries.clear();
        self.entries.shrink_to(RETAINED_ENTRY_COUNT);
        self.removed_count = 0;
        self.position_by_slot.truncate(RETAINED_SLOT_COUNT);
        self.position_by_slot.shrink_to(RETAINED_SLOT_COUNT);
        self.slot_count = 0;
        self.indexed_count = NOT_INDEXED;
    }

    #[inline(always)]
    fn find_since(&mut self, position: usize, address: usize) -> Option<usize> {
        if position == self.entries.len() {
            None
        } else {
            self.find_among_recent(position, address)
        }
    }

    #[inline(never)]
    fn find_among_recent(&mut self, position: usize, address: usize) -> Option<usize> {
        let entry_count = self.entries.len();
        if entry_count - position <= SCANNED_ENTRY_COUNT {
            (position..entry_count).find(|&candidate| self.remembers(candidate, address))
        } else {
            self.index_new_entries();
            self.find_indexed(address)
        }
    }

    #[inline(always)]
    fn remembers(&self, position: usize, address: usize) -> bool {
        let entry = unsafe { self.entries.get_unchecked(position) };
        entry.address == address && !entry.is_removed()
    }

    #[inline(always)]
    pub(super) fn is_indexed(&self) -> bool {
        self.indexed_count == self.entries.len()
    }

    #[inline(always)]
    fn find_indexed(&self, address: usize) -> Option<usize> {
        let mut slot = self.slot_hash.slot_of(address);
        loop {
            let position = unsafe { *self.position_by_slot.get_unchecked(slot) } as usize;
            if position == 0 {
                return None;
            }
            if self.remembers(position - 1, address) {
                return Some(position - 1);
            }
            slot = self.slot_hash.slot_after(slot);
        }
    }

    #[inline(always)]
    fn has_free_slots(&self) -> bool {
        self.entries.len() * 2 < self.slot_count
    }

    #[inline(never)]
    fn index_new_entries(&mut self) {
        if !self.has_free_slots() {
            self.empty_slots((self.entries.len() * 4).next_power_of_two());
        }
        for position in self.indexed_count..self.entries.len() {
            self.index_entry(position);
        }
        self.indexed_count = self.entries.len();
    }

    #[inline(always)]
    fn index_entry(&mut self, position: usize) {
        unsafe {
            let address = self.entries.get_unchecked(position).address;
            let mut slot = self.slot_hash.slot_of(address);
            while *self.position_by_slot.get_unchecked(slot) != 0 {
                slot = self.slot_hash.slot_after(slot);
            }
            *self.position_by_slot.get_unchecked_mut(slot) = position as u32 + 1;
        }
    }

    #[cold]
    fn empty_slots(&mut self, needed: usize) {
        self.slot_count = needed.max(SMALLEST_SLOT_COUNT);
        self.slot_hash = SlotHash::new(self.slot_count);
        self.indexed_count = 0;
        if self.position_by_slot.len() < self.slot_count {
            self.position_by_slot = vec![0; self.slot_count];
        } else {
            self.position_by_slot[..self.slot_count].fill(0);
        }
    }
}

impl Drop for MemoTable {
    fn drop(&mut self) {
        unsafe { self.reset() };
    }
}

pub struct KeepaliveVec {
    pub(super) items: Vec<*mut PyObject>,
}

impl KeepaliveVec {
    pub(super) fn new() -> Self {
        Self { items: Vec::new() }
    }

    #[inline(always)]
    pub(super) fn append<T: PyTypeInfo>(&mut self, object: *mut T) {
        unsafe { object.incref() };
        self.items.push(object.cast());
    }

    pub(super) fn clear(&mut self) {
        let released = Self {
            items: mem::take(&mut self.items),
        };
        drop(released);
    }

    pub(super) fn reset(&mut self) {
        for &item in &self.items {
            unsafe { item.decref() };
        }
        self.items.clear();
        self.items.shrink_to(RETAINED_ENTRY_COUNT);
    }
}

impl Drop for KeepaliveVec {
    fn drop(&mut self) {
        self.reset();
    }
}

pub struct UndoLog {
    addresses: Vec<usize>,
}

impl UndoLog {
    pub(super) fn new() -> Self {
        Self {
            addresses: Vec::new(),
        }
    }

    pub(super) fn len(&self) -> usize {
        self.addresses.len()
    }

    pub(super) fn append(&mut self, address: usize) {
        self.addresses.push(address);
    }

    pub(super) fn split_off(&mut self, length: usize) -> Vec<usize> {
        self.addresses.split_off(length)
    }

    pub(super) fn reset(&mut self) {
        self.addresses.clear();
        self.addresses.shrink_to(RETAINED_ENTRY_COUNT);
    }
}
