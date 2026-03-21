use pyo3_ffi::*;
use std::ptr::NonNull;

use super::{ffi, IntoPyPtr, PyTypeInfo};

pub unsafe trait PyBoundMethodPtr {
    unsafe fn function(self) -> *mut PyObject;
    unsafe fn self_obj(self) -> *mut PyObject;
}

unsafe impl PyBoundMethodPtr for *mut ffi::PyMethodObject {
    #[inline(always)]
    unsafe fn function(self) -> *mut PyObject {
        ffi::PyMethod_GET_FUNCTION(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn self_obj(self) -> *mut PyObject {
        ffi::PyMethod_GET_SELF(self.into_ptr())
    }
}

unsafe impl PyBoundMethodPtr for NonNull<ffi::PyMethodObject> {
    #[inline(always)]
    unsafe fn function(self) -> *mut PyObject {
        ffi::PyMethod_GET_FUNCTION(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn self_obj(self) -> *mut PyObject {
        ffi::PyMethod_GET_SELF(self.into_ptr())
    }
}

#[inline(always)]
pub unsafe fn new<F: PyTypeInfo, S: PyTypeInfo>(
    function: *mut F,
    self_object: *mut S,
) -> *mut ffi::PyMethodObject {
    ffi::PyMethod_New(function as *mut PyObject, self_object as *mut PyObject)
        as *mut ffi::PyMethodObject
}
