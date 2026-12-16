use std::ffi::c_void;
use std::hint::{likely, unlikely};
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

use super::native::PyMemoObject;
use super::pytype::Memo_Type;
#[cfg(Py_GIL_DISABLED)]
use super::table::SlotHash;
use crate::py::{self, PyObjectPtr};

#[cfg(not(Py_GIL_DISABLED))]
const IDLE_SLOT_COUNT: usize = 1;
#[cfg(Py_GIL_DISABLED)]
const IDLE_SLOT_COUNT: usize = 64;

#[repr(align(128))]
struct IdleSlot(AtomicPtr<PyMemoObject>);

static IDLE_SLOTS: [IdleSlot; IDLE_SLOT_COUNT] =
    [const { IdleSlot(AtomicPtr::new(ptr::null_mut())) }; IDLE_SLOT_COUNT];

#[cfg(not(Py_GIL_DISABLED))]
impl IdleSlot {
    #[inline(always)]
    fn of_current_thread() -> &'static Self {
        &IDLE_SLOTS[0]
    }

    #[inline(always)]
    fn take(&self) -> *mut PyMemoObject {
        let memo = self.0.load(Ordering::Relaxed);
        self.0.store(ptr::null_mut(), Ordering::Relaxed);
        memo
    }

    #[inline(always)]
    fn put(&self, memo: *mut PyMemoObject) -> bool {
        let is_empty = self.0.load(Ordering::Relaxed).is_null();
        if likely(is_empty) {
            self.0.store(memo, Ordering::Relaxed);
        }
        is_empty
    }
}

#[cfg(Py_GIL_DISABLED)]
impl IdleSlot {
    #[inline(always)]
    fn of_current_thread() -> &'static Self {
        #[thread_local]
        static THREAD_MARKER: u8 = 0;

        let thread_address = ptr::addr_of!(THREAD_MARKER) as usize;
        &IDLE_SLOTS[SlotHash::new(IDLE_SLOT_COUNT).slot_of(thread_address)]
    }

    #[inline(always)]
    fn take(&self) -> *mut PyMemoObject {
        self.0.swap(ptr::null_mut(), Ordering::Acquire)
    }

    #[inline(always)]
    fn put(&self, memo: *mut PyMemoObject) -> bool {
        self.0
            .compare_exchange(ptr::null_mut(), memo, Ordering::Release, Ordering::Relaxed)
            .is_ok()
    }
}

unsafe fn new_memo() -> *mut PyMemoObject {
    unsafe {
        let memo = py::gc::new::<PyMemoObject>(ptr::addr_of_mut!(Memo_Type));
        if memo.is_null() {
            return ptr::null_mut();
        }

        PyMemoObject::init_in_place(memo);
        memo
    }
}

#[inline(always)]
pub unsafe fn acquire_memo() -> *mut PyMemoObject {
    unsafe {
        let idle = IdleSlot::of_current_thread().take();
        if likely(!idle.is_null()) {
            return idle;
        }
        new_memo()
    }
}

#[inline(always)]
pub unsafe fn release_memo(memo: *mut PyMemoObject) {
    unsafe {
        if unlikely(memo.refcount() != 1) {
            PyMemoObject::release_unused_proxy(memo);
        }
        if likely(memo.refcount() == 1) {
            (*memo).reset();
            if likely(IdleSlot::of_current_thread().put(memo)) {
                return;
            }
        }

        py::gc::track(memo as *mut c_void);
        memo.decref();
    }
}
