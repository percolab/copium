#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(unused_imports)]
#![allow(unused_unsafe)]

use crate::memo::{Memo_Type, PyMemoObject};
use std::ptr;
use std::ptr::addr_of_mut;
use std::ptr::NonNull;

pub mod boolean;
pub mod bytearray;
pub mod call;
pub mod capsule;
pub mod critical_section;
pub mod dict;
pub mod err;
pub mod eval;
pub mod ffi;
pub mod frame;
#[cfg(Py_3_15)]
pub mod frozendict;
pub mod gc;
pub mod list;
pub mod long;
pub mod method;
pub mod module;
pub mod object;
pub mod seq;
pub mod set;
pub mod status;
pub mod tuple;
pub mod type_object;
pub mod unicode;
pub mod vectorcall;

pub use bytearray::PyBufPtr;
pub use capsule::PyCapsulePtr;
pub use dict::PyMapPtr;
pub use ffi::*;
pub use frame::PyFramePtr;
#[cfg(Py_3_15)]
pub use frozendict::PyFrozenDictPtr;
pub use list::PyMutSeqPtr;
pub use long::PyLongPtr;
pub use method::PyBoundMethodPtr;
pub use module::PyModulePtr;
pub use object::{IntoPyPtr, PyObjectPtr, PyObjectSlotPtr};
pub use seq::PySeqPtr;
pub use set::{PyMutSetPtr, PySetPtr};
pub use status::{Predicate, Presence, Status};
pub use type_object::PyTypeObjectPtr;
pub use unicode::PyUnicodePtr;
pub use vectorcall::PyVectorcallPtr;

pub type PyResult<T = PyObject> = Option<NonNull<T>>;

#[inline(always)]
pub fn ok<T>(pointer: NonNull<T>) -> PyResult {
    Some(pointer.cast())
}

pub trait PyResultExt {
    fn into_raw(self) -> *mut PyObject;
}

impl<T> PyResultExt for Option<NonNull<T>> {
    #[inline(always)]
    fn into_raw(self) -> *mut PyObject {
        match self {
            Some(pointer) => pointer.as_ptr() as *mut PyObject,
            None => ptr::null_mut(),
        }
    }
}

pub unsafe trait PyTypeInfo: Sized {
    fn type_ptr() -> *mut PyTypeObject;

    #[inline(always)]
    fn is(type_pointer: *mut PyTypeObject) -> bool {
        type_pointer == Self::type_ptr()
    }

    #[inline(always)]
    unsafe fn cast_exact(object: *mut PyObject, class: *mut PyTypeObject) -> Option<*mut Self> {
        if Self::is(class) {
            Some(object as *mut Self)
        } else {
            None
        }
    }

    #[inline(always)]
    unsafe fn cast_unchecked(object: *mut PyObject) -> *mut Self {
        object as *mut Self
    }
}

macro_rules! pytype {
    ($($rust_type:ty => $ffi_type:path),+ $(,)?) => {$(
        unsafe impl PyTypeInfo for $rust_type {
            #[inline(always)]
            fn type_ptr() -> *mut PyTypeObject {
                std::ptr::addr_of_mut!($ffi_type)
            }
        }
    )+}
}

pub struct PyFrozensetObject;

#[cfg(Py_3_15)]
pub struct PyFrozenDictObject;

pytype! {
    PyObject => PyBaseObject_Type,
    PyUnicodeObject => PyUnicode_Type,
    PyListObject => PyList_Type,
    PyTupleObject => PyTuple_Type,
    PyDictObject => PyDict_Type,
    PySetObject => PySet_Type,
    PyByteArrayObject => PyByteArray_Type,
    PyFrozensetObject => PyFrozenSet_Type,
    ffi::PyMethodObject => ffi::PyMethod_Type,
    PyMemoObject => Memo_Type,
    PySliceObject => PySlice_Type,
    PyLongObject => PyLong_Type,
    PyCodeObject => PyCode_Type,
    PyFrameObject => PyFrame_Type,
    PyTypeObject => PyType_Type,
}

#[cfg(Py_3_15)]
pytype! {
    PyFrozenDictObject => pyo3_ffi::PyFrozenDict_Type,
}

#[allow(non_upper_case_globals)]
pub const NoneObject: *mut PyObject = unsafe { &raw const _Py_NoneStruct as *const _ as *mut _ };
#[allow(non_upper_case_globals)]
pub const EllipsisObject: *mut PyObject =
    unsafe { &raw const _Py_EllipsisObject as *const _ as *mut _ };
