use super::{KeepaliveVec, Memo, MemoCheckpoint, MemoTable, UndoLog};
use crate::py::{self, *};
use std::ffi::c_void;
use std::marker::PhantomPinned;
use std::mem;
use std::ptr;

#[repr(C)]
pub struct PyMemoObject {
    ob_base: PyObject,
    pub(super) table: MemoTable,
    pub(super) keepalive: KeepaliveVec,
    undo_log: UndoLog,
    pub(super) dict_proxy: *mut PyObject,
    changed_from_python: bool,
    aliased_from_python: PhantomPinned,
}

impl PyMemoObject {
    pub(super) unsafe fn init_in_place(memo: *mut Self) {
        unsafe {
            ptr::addr_of_mut!((*memo).table).write(MemoTable::new());
            ptr::addr_of_mut!((*memo).keepalive).write(KeepaliveVec::new());
            ptr::addr_of_mut!((*memo).undo_log).write(UndoLog::new());
            ptr::addr_of_mut!((*memo).dict_proxy).write(ptr::null_mut());
            ptr::addr_of_mut!((*memo).changed_from_python).write(false);
        }
    }

    pub(super) unsafe fn reset(&mut self) {
        unsafe {
            self.keepalive.reset();
            self.undo_log.reset();
            self.table.reset();
            self.changed_from_python = false;
            self.release_proxy();
        }
    }

    pub(super) unsafe fn clear(&mut self) {
        unsafe {
            self.table.remove_all();
            self.keepalive.clear();
            self.release_proxy();
        }
    }

    unsafe fn release_proxy(&mut self) {
        unsafe { mem::replace(&mut self.dict_proxy, ptr::null_mut()).decref_nullable() };
    }

    #[cold]
    pub(super) unsafe fn release_unused_proxy(memo: *mut Self) {
        unsafe {
            let proxy = (*memo).dict_proxy;
            let is_held_only_by_caller_and_proxy = memo.refcount() == 2;
            if is_held_only_by_caller_and_proxy && !proxy.is_null() && proxy.refcount() == 1 {
                (*memo).release_proxy();
            }
        }
    }

    pub(super) fn release_originals(&mut self) {
        self.changed_from_python = true;
        self.keepalive.clear();
    }

    pub(super) unsafe fn insert_from_python(
        &mut self,
        address: usize,
        copy: *mut PyObject,
    ) -> Status {
        self.changed_from_python = true;
        self.undo_log.append(address);
        unsafe { self.table.insert_since(0, address, copy) }
    }

    #[cold]
    pub unsafe fn rollback(&mut self, checkpoint: MemoCheckpoint) {
        for address in self.undo_log.split_off(checkpoint) {
            unsafe { self.table.remove_since(0, address) };
        }
    }

    #[cold]
    pub unsafe fn to_dict(&self) -> *mut PyDictObject {
        unsafe {
            let Some(dict) = py::dict::new_presized(0) else {
                return ptr::null_mut();
            };

            for (address, copy) in self.table.iter() {
                let key = py::long::from_ptr(address as *mut c_void);
                if key.is_null() {
                    dict.decref();
                    return ptr::null_mut();
                }
                let status = dict.set_item(key, copy);
                key.decref();
                if status.failed() {
                    dict.decref();
                    return ptr::null_mut();
                }
            }

            dict.as_ptr()
        }
    }

    #[cold]
    pub unsafe fn sync_from_dict(&mut self, dict: *mut PyDictObject, orig_size: Py_ssize_t) -> i32 {
        unsafe {
            let cur_size = dict.size();
            if cur_size <= orig_size {
                return 0;
            }

            let mut pos: Py_ssize_t = 0;
            let mut py_key: *mut PyObject = ptr::null_mut();
            let mut value: *mut PyObject = ptr::null_mut();
            let mut idx: Py_ssize_t = 0;
            self.changed_from_python = true;

            while dict.dict_next(&mut pos, &mut py_key, &mut value) {
                idx += 1;
                if idx <= orig_size {
                    continue;
                }
                if !py_key.is_long() {
                    continue;
                }
                let key = py_key.as_void_ptr() as usize;
                if key == 0 && !py::err::occurred().is_null() {
                    return -1;
                }
                if self.table.insert_since(0, key, value).failed() {
                    return -1;
                }
            }

            0
        }
    }

    #[inline(always)]
    unsafe fn cannot_hold<T: PyTypeInfo>(&self, object: *mut T) -> bool {
        let is_held_only_by_caller = unsafe { object.refcount() } == 1;
        cfg!(not(Py_GIL_DISABLED)) && is_held_only_by_caller && !self.changed_from_python
    }
}

impl Memo for PyMemoObject {
    type Probe = usize;
    const RECALL_CAN_ERROR: bool = false;

    #[inline(always)]
    fn may_remember_atomic(&self) -> bool {
        self.changed_from_python
    }

    #[inline(always)]
    fn is_indexed(&self) -> bool {
        self.table.is_indexed()
    }

    #[inline(always)]
    unsafe fn probe_if_unknown<T: PyTypeInfo>(&mut self, object: *mut T) -> Option<usize> {
        unsafe { self.cannot_hold(object) }.then(|| self.table.next_position())
    }

    #[inline(always)]
    unsafe fn recall<T: PyTypeInfo>(&mut self, object: *mut T) -> (usize, *mut T) {
        unsafe {
            let found = self.table.get(object as usize);
            if !found.is_null() {
                found.incref();
            }
            (self.table.next_position(), T::cast_unchecked(found))
        }
    }

    #[inline(always)]
    unsafe fn recall_indexed<T: PyTypeInfo>(&mut self, object: *mut T) -> (usize, *mut T) {
        unsafe {
            let found = self.table.get_indexed(object as usize);
            if !found.is_null() {
                found.incref();
            }
            (self.table.next_position(), T::cast_unchecked(found))
        }
    }

    #[inline(always)]
    unsafe fn recall_probed<T: PyTypeInfo>(&mut self, object: *mut T, position: &usize) -> *mut T {
        unsafe {
            let found = self.table.get_since(*position, object as usize);
            if !found.is_null() {
                found.incref();
            }
            T::cast_unchecked(found)
        }
    }

    #[inline(always)]
    unsafe fn memoize<T: PyTypeInfo, C: IntoPyPtr>(
        &mut self,
        original: *mut T,
        copy: C,
        position: &usize,
    ) -> Status {
        unsafe {
            self.keepalive.append(original);
            self.table
                .insert_since(*position, original as usize, copy.into_ptr().cast())
        }
    }

    #[cold]
    unsafe fn forget<T: PyTypeInfo>(&mut self, original: *mut T, position: &usize) {
        unsafe { self.table.remove_since(*position, original as usize) };
    }

    unsafe fn as_call_arg(&mut self) -> *mut PyObject {
        ptr::from_mut(self).cast()
    }

    unsafe fn checkpoint(&mut self) -> Option<MemoCheckpoint> {
        Some(self.undo_log.len())
    }

    unsafe fn as_native_memo(&mut self) -> *mut PyMemoObject {
        self
    }
}

impl Drop for PyMemoObject {
    fn drop(&mut self) {
        unsafe { self.reset() };
    }
}
