use pyo3_ffi::*;
use std::ptr::NonNull;

#[inline(always)]
pub unsafe fn new(length: Py_ssize_t) -> super::PyResult<PyTupleObject> {
    NonNull::new(pyo3_ffi::PyTuple_New(length) as *mut PyTupleObject)
}
