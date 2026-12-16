use std::ptr;

use super::Memo;
use crate::py::{self, *};
#[cfg(not(Py_3_15))]
use crate::{py_cache, py_eval, py_str};

pub struct AnyMemo {
    pub object: *mut PyObject,
    keepalive: *mut PyListObject,
}

#[cfg(Py_3_15)]
unsafe fn look_up(memo: *mut PyObject, key: *mut PyLongObject) -> *mut PyObject {
    py::object::get_item_if_contained(memo, key)
}

#[cfg(not(Py_3_15))]
unsafe fn look_up(memo: *mut PyObject, key: *mut PyLongObject) -> *mut PyObject {
    unsafe {
        let missing = py_cache!(py_eval!("object()"));
        let found = py::call::method_obj_args!(memo, py_str!("get"), key, missing,);
        if found != missing {
            return found;
        }
        found.decref();
        ptr::null_mut()
    }
}

impl AnyMemo {
    pub fn new(object: *mut PyObject) -> Self {
        Self {
            object,
            keepalive: ptr::null_mut(),
        }
    }

    unsafe fn ensure_keepalive(&mut self) -> i32 {
        unsafe {
            if !self.keepalive.is_null() {
                return 0;
            }

            let pykey = self.object.id();
            if pykey.is_null() {
                return -1;
            }

            let existing = look_up(self.object, pykey);
            if existing.is_null() && !py::err::occurred().is_null() {
                pykey.decref();
                return -1;
            }

            if !existing.is_null() {
                if !existing.is_list() {
                    existing.decref();
                    pykey.decref();
                    py::err::set_string(
                        PyExc_TypeError,
                        crate::cstr!("memo keepalive slot must contain a list"),
                    );
                    return -1;
                }

                self.keepalive = PyListObject::cast_unchecked(existing);
                pykey.decref();
                return 0;
            }

            let Some(list) = py::list::new(0) else {
                pykey.decref();
                return -1;
            };

            if self.object.setitem(pykey, list).failed() {
                list.decref();
                pykey.decref();
                return -1;
            }

            self.keepalive = list.as_ptr();
            pykey.decref();
            0
        }
    }
}

impl Memo for AnyMemo {
    type Probe = ();
    const RECALL_CAN_ERROR: bool = true;

    unsafe fn recall<T: PyTypeInfo>(&mut self, object: *mut T) -> ((), *mut T) {
        unsafe {
            let pykey = object.id();
            if pykey.is_null() {
                return ((), ptr::null_mut());
            }

            let found = look_up(self.object, pykey);
            pykey.decref();
            ((), T::cast_unchecked(found))
        }
    }

    unsafe fn memoize<T: PyTypeInfo, C: IntoPyPtr>(
        &mut self,
        original: *mut T,
        copy: C,
        _probe: &Self::Probe,
    ) -> Status {
        unsafe {
            let pykey = original.id();
            if pykey.is_null() {
                return Status(-1);
            }

            let rc = self.object.setitem(pykey, copy);
            pykey.decref();
            if rc.failed() {
                return Status(-1);
            }

            if self.ensure_keepalive() < 0 {
                return Status(-1);
            }

            self.keepalive.append(original)
        }
    }

    unsafe fn forget<T: PyTypeInfo>(&mut self, _original: *mut T, _probe: &Self::Probe) {}

    #[inline(always)]
    unsafe fn as_call_arg(&mut self) -> *mut PyObject {
        self.object
    }

    unsafe fn ensure_memo_is_valid(&mut self) -> i32 {
        unsafe { self.ensure_keepalive() }
    }
}

impl Drop for AnyMemo {
    fn drop(&mut self) {
        if !self.keepalive.is_null() {
            unsafe { self.keepalive.decref() };
        }
    }
}
