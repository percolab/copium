use pyo3_ffi::*;
use std::ffi::c_void;
use std::ptr::NonNull;

use super::{IntoPyPtr, PyTypeInfo};

pub unsafe trait PyLongPtr {
    unsafe fn as_i64(self) -> i64;
    unsafe fn as_void_ptr(self) -> *mut c_void;
}

unsafe impl<T: PyTypeInfo> PyLongPtr for *mut T {
    #[inline(always)]
    unsafe fn as_i64(self) -> i64 {
        pyo3_ffi::PyLong_AsLong(self.into_ptr()) as i64
    }

    #[inline(always)]
    unsafe fn as_void_ptr(self) -> *mut c_void {
        pyo3_ffi::PyLong_AsVoidPtr(self.into_ptr())
    }
}

unsafe impl PyLongPtr for NonNull<PyLongObject> {
    #[inline(always)]
    unsafe fn as_i64(self) -> i64 {
        pyo3_ffi::PyLong_AsLong(self.into_ptr()) as i64
    }

    #[inline(always)]
    unsafe fn as_void_ptr(self) -> *mut c_void {
        pyo3_ffi::PyLong_AsVoidPtr(self.into_ptr())
    }
}

#[inline(always)]
pub unsafe fn from_i64(value: i64) -> super::PyResult<PyLongObject> {
    NonNull::new(pyo3_ffi::PyLong_FromLong(value as libc::c_long) as *mut PyLongObject)
}

#[inline(always)]
pub unsafe fn from_ptr<T>(pointer: *mut T) -> *mut PyLongObject {
    pyo3_ffi::PyLong_FromVoidPtr(pointer as *mut c_void) as *mut PyLongObject
}
