use std::hint::unlikely;
use std::ptr;

use crate::py::{self, *};

/// https://github.com/python/cpython/blob/v3.15.3/Objects/dictobject.c#L5989
///
/// ```ignore
/// for item in DictIter::over(dict) {
///     let Some((key, value)) = item else {
///         return None;
///     };
/// }
/// ```
pub struct DictIter {
    dict: *mut PyDictObject,
    position: Py_ssize_t,
    size: Py_ssize_t,
    remaining: Py_ssize_t,
}

enum Step {
    Item(*mut PyObject, *mut PyObject),
    Finished,
    SizeChanged,
    KeysChanged,
}

impl DictIter {
    #[inline(always)]
    pub unsafe fn over(dict: *mut PyDictObject) -> Self {
        let size = dict.len();
        Self {
            dict,
            position: 0,
            size,
            remaining: size,
        }
    }

    #[inline(always)]
    unsafe fn step(&mut self) -> Step {
        if unlikely((*self.dict).ma_used != self.size) {
            return Step::SizeChanged;
        }

        let mut position = self.position;
        let mut key: *mut PyObject = ptr::null_mut();
        let mut value: *mut PyObject = ptr::null_mut();
        if !self.dict.dict_next(&mut position, &mut key, &mut value) {
            return Step::Finished;
        }
        if unlikely(self.remaining == 0) {
            return Step::KeysChanged;
        }

        self.position = position;
        self.remaining -= 1;
        #[cfg(Py_GIL_DISABLED)]
        {
            key.incref();
            value.incref();
        }
        Step::Item(key, value)
    }
}

impl Iterator for DictIter {
    type Item = Option<(*mut PyObject, *mut PyObject)>;

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        match py::critical_section::enter(self.dict, || unsafe { self.step() }) {
            Step::Item(key, value) => Some(Some((key, value))),
            Step::Finished => None,
            Step::SizeChanged => Some(raise(crate::cstr!(
                "dictionary changed size during iteration"
            ))),
            Step::KeysChanged => Some(raise(crate::cstr!(
                "dictionary keys changed during iteration"
            ))),
        }
    }
}

#[cold]
#[inline(never)]
fn raise<T>(message: &std::ffi::CStr) -> Option<T> {
    unsafe { py::err::set_string(PyExc_RuntimeError, message) };
    None
}
