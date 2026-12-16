use pyo3_ffi::*;
use std::ptr::NonNull;

use super::IntoPyPtr;

pub unsafe trait PyBufPtr: Sized {
    unsafe fn length(self) -> Py_ssize_t;
    unsafe fn as_mut_ptr(self) -> *mut u8;

    #[inline(always)]
    unsafe fn len(self) -> Py_ssize_t {
        self.length()
    }

    #[inline(always)]
    unsafe fn as_ptr(self) -> *mut u8 {
        self.as_mut_ptr()
    }
}

unsafe impl PyBufPtr for *mut PyByteArrayObject {
    #[inline(always)]
    unsafe fn length(self) -> Py_ssize_t {
        pyo3_ffi::PyByteArray_Size(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn as_mut_ptr(self) -> *mut u8 {
        pyo3_ffi::PyByteArray_AsString(self.into_ptr()) as *mut u8
    }
}

unsafe impl PyBufPtr for NonNull<PyByteArrayObject> {
    #[inline(always)]
    unsafe fn length(self) -> Py_ssize_t {
        pyo3_ffi::PyByteArray_Size(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn as_mut_ptr(self) -> *mut u8 {
        pyo3_ffi::PyByteArray_AsString(self.into_ptr()) as *mut u8
    }
}

#[inline(always)]
pub unsafe fn new(length: Py_ssize_t) -> super::PyResult<PyByteArrayObject> {
    NonNull::new(
        pyo3_ffi::PyByteArray_FromStringAndSize(std::ptr::null(), length) as *mut PyByteArrayObject,
    )
}
