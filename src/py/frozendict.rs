use pyo3_ffi::*;
use std::ptr::NonNull;

use super::{IntoPyPtr, PyFrozenDictObject};

pub unsafe trait PyFrozenDictPtr: Sized {
    unsafe fn size(self) -> Py_ssize_t;
    unsafe fn next_entry(
        self,
        position: &mut Py_ssize_t,
        key: &mut *mut PyObject,
        value: &mut *mut PyObject,
    ) -> bool;
}

unsafe impl PyFrozenDictPtr for *mut PyFrozenDictObject {
    #[inline(always)]
    unsafe fn size(self) -> Py_ssize_t {
        PyDict_Size(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn next_entry(
        self,
        position: &mut Py_ssize_t,
        key: &mut *mut PyObject,
        value: &mut *mut PyObject,
    ) -> bool {
        PyDict_Next(self.into_ptr(), position, key, value) != 0
    }
}

#[inline(always)]
pub unsafe fn from_dict(items: NonNull<PyDictObject>) -> super::PyResult<PyFrozenDictObject> {
    NonNull::new(PyFrozenDict_New(items.into_ptr()) as *mut PyFrozenDictObject)
}
