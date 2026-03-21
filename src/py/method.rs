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
pub unsafe fn new<F: IntoPyPtr, S: IntoPyPtr>(
    function: F,
    self_object: S,
) -> super::PyResult<ffi::PyMethodObject> {
    NonNull::new(
        ffi::PyMethod_New(function.into_ptr(), self_object.into_ptr()) as *mut ffi::PyMethodObject,
    )
}
