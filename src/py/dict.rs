use pyo3_ffi::*;
use std::ffi::CStr;
use std::os::raw::c_int;
use std::ptr::NonNull;

use super::{ffi, IntoPyPtr, PyTypeInfo, Status};

#[cfg(all(Py_3_14, not(Py_GIL_DISABLED)))]
pub type PyDictWatchCallback = Option<
    unsafe extern "C" fn(
        event: i32,
        dict: *mut PyObject,
        key: *mut PyObject,
        new_value: *mut PyObject,
    ) -> i32,
>;

pub unsafe trait PyMapPtr: Sized {
    unsafe fn size(self) -> Py_ssize_t;
    #[inline(always)]
    unsafe fn len(self) -> Py_ssize_t {
        self.size()
    }

    unsafe fn set_item<K: IntoPyPtr, V: IntoPyPtr>(self, key: K, value: V) -> Status;
    unsafe fn set_item_steal_two<K: IntoPyPtr, V: IntoPyPtr>(self, key: K, value: V) -> Status;
    #[inline(always)]
    unsafe fn steal_item<K: IntoPyPtr, V: IntoPyPtr>(self, key: K, value: V) -> Status {
        self.set_item_steal_two(key, value)
    }
    unsafe fn get_item<K: IntoPyPtr>(self, key: K) -> *mut PyObject;
    unsafe fn borrow_item_cstr(self, key: &CStr) -> *mut PyObject;
    unsafe fn dict_copy(self) -> *mut PyDictObject;
    unsafe fn merge<T: IntoPyPtr>(self, other: T, override_existing: bool) -> Status;
    unsafe fn dict_next(
        self,
        position: &mut Py_ssize_t,
        key: &mut *mut PyObject,
        value: &mut *mut PyObject,
    ) -> bool;
    unsafe fn set_item_cstr<V: IntoPyPtr>(self, key: &CStr, value: V) -> c_int;
    unsafe fn watch(self, watcher_id: i32) -> c_int;
    unsafe fn unwatch(self, watcher_id: i32) -> c_int;
}

unsafe impl PyMapPtr for *mut PyDictObject {
    #[inline(always)]
    unsafe fn size(self) -> Py_ssize_t {
        pyo3_ffi::PyDict_Size(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn set_item<K: IntoPyPtr, V: IntoPyPtr>(self, key: K, value: V) -> Status {
        Status(pyo3_ffi::PyDict_SetItem(
            self.into_ptr(),
            key.into_ptr(),
            value.into_ptr(),
        ))
    }

    #[inline(always)]
    unsafe fn set_item_steal_two<K: IntoPyPtr, V: IntoPyPtr>(self, key: K, value: V) -> Status {
        Status(ffi::_PyDict_SetItem_Take2(
            self.into_ptr(),
            key.into_ptr(),
            value.into_ptr(),
        ))
    }

    #[inline(always)]
    unsafe fn get_item<K: IntoPyPtr>(self, key: K) -> *mut PyObject {
        pyo3_ffi::PyDict_GetItemWithError(self.into_ptr(), key.into_ptr())
    }

    #[inline(always)]
    unsafe fn borrow_item_cstr(self, key: &CStr) -> *mut PyObject {
        pyo3_ffi::PyDict_GetItemString(self.into_ptr(), key.as_ptr())
    }

    #[inline(always)]
    unsafe fn dict_copy(self) -> *mut PyDictObject {
        pyo3_ffi::PyDict_Copy(self.into_ptr()) as *mut PyDictObject
    }

    #[inline(always)]
    unsafe fn merge<T: IntoPyPtr>(self, other: T, override_existing: bool) -> Status {
        Status(pyo3_ffi::PyDict_Merge(
            self.into_ptr(),
            other.into_ptr(),
            override_existing as c_int,
        ))
    }

    #[inline(always)]
    unsafe fn dict_next(
        self,
        position: &mut Py_ssize_t,
        key: &mut *mut PyObject,
        value: &mut *mut PyObject,
    ) -> bool {
        pyo3_ffi::PyDict_Next(self.into_ptr(), position, key, value) != 0
    }

    #[inline(always)]
    unsafe fn set_item_cstr<V: IntoPyPtr>(self, key: &CStr, value: V) -> c_int {
        pyo3_ffi::PyDict_SetItemString(self.into_ptr(), key.as_ptr(), value.into_ptr())
    }

    #[cfg(all(Py_3_14, not(Py_GIL_DISABLED)))]
    #[inline(always)]
    unsafe fn watch(self, watcher_id: i32) -> c_int {
        ffi::PyDict_Watch(watcher_id, self.into_ptr())
    }

    #[cfg(not(all(Py_3_14, not(Py_GIL_DISABLED))))]
    #[inline(always)]
    unsafe fn watch(self, watcher_id: i32) -> c_int {
        let _ = self;
        let _ = watcher_id;
        -1
    }

    #[cfg(all(Py_3_14, not(Py_GIL_DISABLED)))]
    #[inline(always)]
    unsafe fn unwatch(self, watcher_id: i32) -> c_int {
        ffi::PyDict_Unwatch(watcher_id, self.into_ptr())
    }

    #[cfg(not(all(Py_3_14, not(Py_GIL_DISABLED))))]
    #[inline(always)]
    unsafe fn unwatch(self, watcher_id: i32) -> c_int {
        let _ = self;
        let _ = watcher_id;
        -1
    }
}

unsafe impl PyMapPtr for NonNull<PyDictObject> {
    #[inline(always)]
    unsafe fn size(self) -> Py_ssize_t {
        pyo3_ffi::PyDict_Size(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn set_item<K: IntoPyPtr, V: IntoPyPtr>(self, key: K, value: V) -> Status {
        Status(pyo3_ffi::PyDict_SetItem(
            self.into_ptr(),
            key.into_ptr(),
            value.into_ptr(),
        ))
    }

    #[inline(always)]
    unsafe fn set_item_steal_two<K: IntoPyPtr, V: IntoPyPtr>(self, key: K, value: V) -> Status {
        Status(ffi::_PyDict_SetItem_Take2(
            self.into_ptr(),
            key.into_ptr(),
            value.into_ptr(),
        ))
    }

    #[inline(always)]
    unsafe fn get_item<K: IntoPyPtr>(self, key: K) -> *mut PyObject {
        pyo3_ffi::PyDict_GetItemWithError(self.into_ptr(), key.into_ptr())
    }

    #[inline(always)]
    unsafe fn borrow_item_cstr(self, key: &CStr) -> *mut PyObject {
        pyo3_ffi::PyDict_GetItemString(self.into_ptr(), key.as_ptr())
    }

    #[inline(always)]
    unsafe fn dict_copy(self) -> *mut PyDictObject {
        pyo3_ffi::PyDict_Copy(self.into_ptr()) as *mut PyDictObject
    }

    #[inline(always)]
    unsafe fn merge<T: IntoPyPtr>(self, other: T, override_existing: bool) -> Status {
        Status(pyo3_ffi::PyDict_Merge(
            self.into_ptr(),
            other.into_ptr(),
            override_existing as c_int,
        ))
    }

    #[inline(always)]
    unsafe fn dict_next(
        self,
        position: &mut Py_ssize_t,
        key: &mut *mut PyObject,
        value: &mut *mut PyObject,
    ) -> bool {
        pyo3_ffi::PyDict_Next(self.into_ptr(), position, key, value) != 0
    }

    #[inline(always)]
    unsafe fn set_item_cstr<V: IntoPyPtr>(self, key: &CStr, value: V) -> c_int {
        pyo3_ffi::PyDict_SetItemString(self.into_ptr(), key.as_ptr(), value.into_ptr())
    }

    #[cfg(all(Py_3_14, not(Py_GIL_DISABLED)))]
    #[inline(always)]
    unsafe fn watch(self, watcher_id: i32) -> c_int {
        ffi::PyDict_Watch(watcher_id, self.into_ptr())
    }

    #[cfg(not(all(Py_3_14, not(Py_GIL_DISABLED))))]
    #[inline(always)]
    unsafe fn watch(self, watcher_id: i32) -> c_int {
        let _ = self;
        let _ = watcher_id;
        -1
    }

    #[cfg(all(Py_3_14, not(Py_GIL_DISABLED)))]
    #[inline(always)]
    unsafe fn unwatch(self, watcher_id: i32) -> c_int {
        ffi::PyDict_Unwatch(watcher_id, self.into_ptr())
    }

    #[cfg(not(all(Py_3_14, not(Py_GIL_DISABLED))))]
    #[inline(always)]
    unsafe fn unwatch(self, watcher_id: i32) -> c_int {
        let _ = self;
        let _ = watcher_id;
        -1
    }
}

#[inline(always)]
pub unsafe fn new() -> super::PyResult<PyDictObject> {
    NonNull::new(pyo3_ffi::PyDict_New() as *mut PyDictObject)
}

#[inline(always)]
pub unsafe fn new_presized(length: Py_ssize_t) -> super::PyResult<PyDictObject> {
    NonNull::new(ffi::_PyDict_NewPresized(length) as *mut PyDictObject)
}

#[cfg(all(Py_3_14, not(Py_GIL_DISABLED)))]
#[inline(always)]
pub unsafe fn add_watcher(callback: PyDictWatchCallback) -> i32 {
    ffi::PyDict_AddWatcher(callback)
}

#[cfg(not(all(Py_3_14, not(Py_GIL_DISABLED))))]
#[inline(always)]
pub unsafe fn add_watcher(
    callback: Option<
        unsafe extern "C" fn(
            event: i32,
            dict: *mut PyObject,
            key: *mut PyObject,
            new_value: *mut PyObject,
        ) -> i32,
    >,
) -> i32 {
    let _ = callback;
    -1
}

#[cfg(all(Py_3_14, not(Py_GIL_DISABLED)))]
#[inline(always)]
pub unsafe fn clear_watcher(watcher_id: i32) {
    let _ = ffi::PyDict_ClearWatcher(watcher_id);
}

#[cfg(not(all(Py_3_14, not(Py_GIL_DISABLED))))]
#[inline(always)]
pub unsafe fn clear_watcher(watcher_id: i32) {
    let _ = watcher_id;
}
