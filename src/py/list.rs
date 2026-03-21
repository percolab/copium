use pyo3_ffi::*;
use std::os::raw::c_int;
use std::ptr::NonNull;

use super::{IntoPyPtr, Status};

pub unsafe trait PyMutSeqPtr: Sized {
    unsafe fn append<T: IntoPyPtr>(self, item: T) -> Status;
    unsafe fn insert<T: IntoPyPtr>(self, index: Py_ssize_t, item: T) -> Status;
    unsafe fn to_tuple(self) -> *mut PyTupleObject;
}

unsafe impl PyMutSeqPtr for *mut PyListObject {
    #[inline(always)]
    unsafe fn append<T: IntoPyPtr>(self, item: T) -> Status {
        Status(pyo3_ffi::PyList_Append(self.into_ptr(), item.into_ptr()))
    }

    #[inline(always)]
    unsafe fn insert<T: IntoPyPtr>(self, index: Py_ssize_t, item: T) -> Status {
        Status(pyo3_ffi::PyList_Insert(
            self.into_ptr(),
            index,
            item.into_ptr(),
        ))
    }

    #[inline(always)]
    unsafe fn to_tuple(self) -> *mut PyTupleObject {
        pyo3_ffi::PyList_AsTuple(self.into_ptr()) as *mut PyTupleObject
    }
}

unsafe impl PyMutSeqPtr for NonNull<PyListObject> {
    #[inline(always)]
    unsafe fn append<T: IntoPyPtr>(self, item: T) -> Status {
        Status(pyo3_ffi::PyList_Append(self.into_ptr(), item.into_ptr()))
    }

    #[inline(always)]
    unsafe fn insert<T: IntoPyPtr>(self, index: Py_ssize_t, item: T) -> Status {
        Status(pyo3_ffi::PyList_Insert(
            self.into_ptr(),
            index,
            item.into_ptr(),
        ))
    }

    #[inline(always)]
    unsafe fn to_tuple(self) -> *mut PyTupleObject {
        pyo3_ffi::PyList_AsTuple(self.into_ptr()) as *mut PyTupleObject
    }
}

#[inline(always)]
pub unsafe fn new(length: Py_ssize_t) -> super::PyResult<PyListObject> {
    NonNull::new(pyo3_ffi::PyList_New(length) as *mut PyListObject)
}
