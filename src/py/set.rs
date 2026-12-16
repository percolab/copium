use pyo3_ffi::*;
use std::os::raw::c_int;
use std::ptr::{self, NonNull};

use super::{ffi, IntoPyPtr, PyFrozensetObject, PyTypeInfo, Status};

pub unsafe trait PySetPtr: Sized {
    unsafe fn size(self) -> Py_ssize_t;
    #[inline(always)]
    unsafe fn len(self) -> Py_ssize_t {
        self.size()
    }

    unsafe fn next_entry(
        self,
        position: &mut Py_ssize_t,
        key: &mut *mut PyObject,
        hash: &mut Py_hash_t,
    ) -> bool;
}

pub unsafe trait PyMutSetPtr: Sized {
    unsafe fn add<T: IntoPyPtr>(self, item: T) -> Status;
    #[inline(always)]
    unsafe fn add_item<T: IntoPyPtr>(self, item: T) -> Status {
        self.add(item)
    }
}

unsafe impl PySetPtr for *mut PySetObject {
    #[inline(always)]
    unsafe fn size(self) -> Py_ssize_t {
        pyo3_ffi::PySet_Size(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn next_entry(
        self,
        position: &mut Py_ssize_t,
        key: &mut *mut PyObject,
        hash: &mut Py_hash_t,
    ) -> bool {
        ffi::_PySet_NextEntry(self.into_ptr(), position, key, hash) != 0
    }
}

unsafe impl PySetPtr for *mut PyFrozensetObject {
    #[inline(always)]
    unsafe fn size(self) -> Py_ssize_t {
        pyo3_ffi::PySet_Size(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn next_entry(
        self,
        position: &mut Py_ssize_t,
        key: &mut *mut PyObject,
        hash: &mut Py_hash_t,
    ) -> bool {
        ffi::_PySet_NextEntry(self.into_ptr(), position, key, hash) != 0
    }
}

unsafe impl PyMutSetPtr for *mut PySetObject {
    #[inline(always)]
    unsafe fn add<T: IntoPyPtr>(self, item: T) -> Status {
        Status(pyo3_ffi::PySet_Add(self.into_ptr(), item.into_ptr()))
    }
}

unsafe impl PySetPtr for NonNull<PySetObject> {
    #[inline(always)]
    unsafe fn size(self) -> Py_ssize_t {
        pyo3_ffi::PySet_Size(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn next_entry(
        self,
        position: &mut Py_ssize_t,
        key: &mut *mut PyObject,
        hash: &mut Py_hash_t,
    ) -> bool {
        ffi::_PySet_NextEntry(self.into_ptr(), position, key, hash) != 0
    }
}

unsafe impl PySetPtr for NonNull<PyFrozensetObject> {
    #[inline(always)]
    unsafe fn size(self) -> Py_ssize_t {
        pyo3_ffi::PySet_Size(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn next_entry(
        self,
        position: &mut Py_ssize_t,
        key: &mut *mut PyObject,
        hash: &mut Py_hash_t,
    ) -> bool {
        ffi::_PySet_NextEntry(self.into_ptr(), position, key, hash) != 0
    }
}

unsafe impl PyMutSetPtr for NonNull<PySetObject> {
    #[inline(always)]
    unsafe fn add<T: IntoPyPtr>(self, item: T) -> Status {
        Status(pyo3_ffi::PySet_Add(self.into_ptr(), item.into_ptr()))
    }
}

#[inline(always)]
pub unsafe fn new() -> super::PyResult<PySetObject> {
    NonNull::new(pyo3_ffi::PySet_New(ptr::null_mut()) as *mut PySetObject)
}

#[inline(always)]
pub unsafe fn from<T: IntoPyPtr>(iterable: T) -> super::PyResult<PySetObject> {
    NonNull::new(pyo3_ffi::PySet_New(iterable.into_ptr()) as *mut PySetObject)
}

#[inline(always)]
pub unsafe fn frozen_from<T: IntoPyPtr>(iterable: T) -> super::PyResult<PyFrozensetObject> {
    NonNull::new(pyo3_ffi::PyFrozenSet_New(iterable.into_ptr()) as *mut PyFrozensetObject)
}
