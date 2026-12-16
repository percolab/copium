use super::{ffi, Presence, PyTypeInfo, Status};
use crate::py;
use libc::c_ulong;
use pyo3_ffi::*;
use std::ffi::{c_void, CStr};
use std::os::raw::c_int;
use std::ptr::{self, NonNull};

pub unsafe trait IntoPyPtr {
    fn into_ptr(self) -> *mut PyObject;
}

unsafe impl<T: PyTypeInfo> IntoPyPtr for *mut T {
    #[inline(always)]
    fn into_ptr(self) -> *mut PyObject {
        self as *mut PyObject
    }
}

unsafe impl<T: PyTypeInfo> IntoPyPtr for NonNull<T> {
    #[inline(always)]
    fn into_ptr(self) -> *mut PyObject {
        self.as_ptr() as *mut PyObject
    }
}

pub unsafe trait PyObjectPtr: Sized {
    unsafe fn id(self) -> *mut PyLongObject;
    unsafe fn class(self) -> *mut PyTypeObject;
    unsafe fn refcount(self) -> Py_ssize_t;
    unsafe fn incref(self);
    unsafe fn decref(self);
    unsafe fn decref_nullable(self);
    unsafe fn newref(self) -> NonNull<PyObject>;

    unsafe fn getattr<N: IntoPyPtr>(self, name: N) -> *mut PyObject;
    unsafe fn getattr_cstr(self, name: &CStr) -> *mut PyObject;
    unsafe fn getattr_opt<N: PyTypeInfo>(
        self,
        name: *mut N,
        result: &mut *mut PyObject,
    ) -> Presence;
    #[inline(always)]
    unsafe fn get_optional_attr<N: PyTypeInfo>(
        self,
        name: *mut N,
        result: &mut *mut PyObject,
    ) -> Presence {
        self.getattr_opt(name, result)
    }
    unsafe fn set_attr<N: IntoPyPtr, V: IntoPyPtr>(self, name: N, value: V) -> Status;
    unsafe fn set_attr_cstr<V: PyTypeInfo>(self, name: &CStr, value: *mut V) -> Status;
    unsafe fn del_attr<N: PyTypeInfo>(self, name: *mut N) -> c_int;
    unsafe fn del_attr_cstr(self, name: &CStr) -> c_int;
    unsafe fn has_attr_cstr(self, name: &CStr) -> bool;

    unsafe fn call(self) -> *mut PyObject;
    unsafe fn call_one<A: IntoPyPtr>(self, argument: A) -> *mut PyObject;
    unsafe fn call_with<A: IntoPyPtr>(self, args: A) -> *mut PyObject;
    unsafe fn call_with_kwargs<A: IntoPyPtr, K: IntoPyPtr>(
        self,
        args: A,
        kwargs: K,
    ) -> *mut PyObject;

    unsafe fn setitem<K: IntoPyPtr, V: IntoPyPtr>(self, key: K, value: V) -> Status;
    unsafe fn getitem<K: IntoPyPtr>(self, key: K) -> *mut PyObject;
    unsafe fn get_iter(self) -> *mut PyObject;
    unsafe fn iter_next(self) -> *mut PyObject;
    unsafe fn fast_sequence(self, message: &CStr) -> *mut PyObject;
    unsafe fn fast_sequence_item_unchecked(self, index: Py_ssize_t) -> *mut PyObject;
    unsafe fn fast_sequence_length(self) -> Py_ssize_t;
    unsafe fn sequence_to_tuple(self) -> *mut PyTupleObject;
    unsafe fn sequence_to_list(self) -> *mut PyListObject;
    #[cfg(all(Py_3_14, Py_GIL_DISABLED))]
    unsafe fn iter_next_item(self, item: &mut *mut PyObject) -> i32;

    unsafe fn repr(self) -> *mut PyUnicodeObject;
    unsafe fn str_(self) -> *mut PyUnicodeObject;
    unsafe fn is_callable(self) -> bool;

    unsafe fn is_type(self) -> bool;
    unsafe fn is_tuple(self) -> bool;
    unsafe fn is_list(self) -> bool;
    unsafe fn is_dict(self) -> bool;
    unsafe fn is_long(self) -> bool;
    unsafe fn is_unicode(self) -> bool;
    unsafe fn is_bytes(self) -> bool;
    unsafe fn is_none(self) -> bool;
}

unsafe impl<T: PyTypeInfo> PyObjectPtr for *mut T {
    #[inline(always)]
    unsafe fn id(self) -> *mut PyLongObject {
        pyo3_ffi::PyLong_FromVoidPtr(self.into_ptr() as *mut c_void) as *mut PyLongObject
    }

    #[inline(always)]
    unsafe fn class(self) -> *mut PyTypeObject {
        (*self.into_ptr()).ob_type
    }

    #[inline(always)]
    unsafe fn refcount(self) -> Py_ssize_t {
        pyo3_ffi::Py_REFCNT(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn incref(self) {
        pyo3_ffi::Py_INCREF(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn decref(self) {
        pyo3_ffi::Py_DECREF(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn decref_nullable(self) {
        if !self.is_null() {
            self.decref();
        }
    }

    #[inline(always)]
    unsafe fn newref(self) -> NonNull<PyObject> {
        NonNull::new_unchecked(pyo3_ffi::Py_NewRef(self.into_ptr()))
    }

    #[inline(always)]
    unsafe fn getattr<N: IntoPyPtr>(self, name: N) -> *mut PyObject {
        pyo3_ffi::PyObject_GetAttr(self.into_ptr(), name.into_ptr())
    }

    #[inline(always)]
    unsafe fn getattr_cstr(self, name: &CStr) -> *mut PyObject {
        pyo3_ffi::PyObject_GetAttrString(self.into_ptr(), name.as_ptr())
    }

    #[inline(always)]
    unsafe fn getattr_opt<N: PyTypeInfo>(
        self,
        name: *mut N,
        result: &mut *mut PyObject,
    ) -> Presence {
        Presence(ffi::PyObject_GetOptionalAttr(
            self.into_ptr(),
            name as *mut PyObject,
            result,
        ))
    }

    #[inline(always)]
    unsafe fn set_attr<N: IntoPyPtr, V: IntoPyPtr>(self, name: N, value: V) -> Status {
        Status(pyo3_ffi::PyObject_SetAttr(
            self.into_ptr(),
            name.into_ptr(),
            value.into_ptr(),
        ))
    }

    #[inline(always)]
    unsafe fn set_attr_cstr<V: PyTypeInfo>(self, name: &CStr, value: *mut V) -> Status {
        Status(pyo3_ffi::PyObject_SetAttrString(
            self.into_ptr(),
            name.as_ptr(),
            value as *mut PyObject,
        ))
    }

    #[inline(always)]
    unsafe fn del_attr<N: PyTypeInfo>(self, name: *mut N) -> c_int {
        pyo3_ffi::PyObject_SetAttr(self.into_ptr(), name as *mut PyObject, ptr::null_mut())
    }

    #[inline(always)]
    unsafe fn del_attr_cstr(self, name: &CStr) -> c_int {
        pyo3_ffi::PyObject_DelAttrString(self.into_ptr(), name.as_ptr())
    }

    #[inline(always)]
    unsafe fn has_attr_cstr(self, name: &CStr) -> bool {
        pyo3_ffi::PyObject_HasAttrString(self.into_ptr(), name.as_ptr()) != 0
    }

    #[inline(always)]
    unsafe fn call(self) -> *mut PyObject {
        pyo3_ffi::PyObject_CallNoArgs(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn call_one<A: IntoPyPtr>(self, argument: A) -> *mut PyObject {
        pyo3_ffi::PyObject_CallOneArg(self.into_ptr(), argument.into_ptr())
    }

    #[inline(always)]
    unsafe fn call_with<A: IntoPyPtr>(self, args: A) -> *mut PyObject {
        pyo3_ffi::PyObject_CallObject(self.into_ptr(), args.into_ptr())
    }

    #[inline(always)]
    unsafe fn call_with_kwargs<A: IntoPyPtr, K: IntoPyPtr>(
        self,
        args: A,
        kwargs: K,
    ) -> *mut PyObject {
        pyo3_ffi::PyObject_Call(self.into_ptr(), args.into_ptr(), kwargs.into_ptr())
    }

    #[inline(always)]
    unsafe fn setitem<K: IntoPyPtr, V: IntoPyPtr>(self, key: K, value: V) -> Status {
        Status(pyo3_ffi::PyObject_SetItem(
            self.into_ptr(),
            key.into_ptr(),
            value.into_ptr(),
        ))
    }

    #[inline(always)]
    unsafe fn getitem<K: IntoPyPtr>(self, key: K) -> *mut PyObject {
        pyo3_ffi::PyObject_GetItem(self.into_ptr(), key.into_ptr())
    }

    #[inline(always)]
    unsafe fn get_iter(self) -> *mut PyObject {
        pyo3_ffi::PyObject_GetIter(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn iter_next(self) -> *mut PyObject {
        pyo3_ffi::PyIter_Next(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn fast_sequence(self, message: &CStr) -> *mut PyObject {
        ffi::PySequence_Fast(self.into_ptr(), message.as_ptr())
    }

    #[inline(always)]
    unsafe fn fast_sequence_item_unchecked(self, index: Py_ssize_t) -> *mut PyObject {
        ffi::PySequence_Fast_GET_ITEM(self.into_ptr(), index)
    }

    #[inline(always)]
    unsafe fn fast_sequence_length(self) -> Py_ssize_t {
        ffi::PySequence_Fast_GET_SIZE(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn sequence_to_tuple(self) -> *mut PyTupleObject {
        pyo3_ffi::PySequence_Tuple(self.into_ptr()) as *mut PyTupleObject
    }

    #[inline(always)]
    unsafe fn sequence_to_list(self) -> *mut PyListObject {
        pyo3_ffi::PySequence_List(self.into_ptr()) as *mut PyListObject
    }

    #[cfg(all(Py_3_14, Py_GIL_DISABLED))]
    #[inline(always)]
    unsafe fn iter_next_item(self, item: &mut *mut PyObject) -> i32 {
        ffi::PyIter_NextItem(self.into_ptr(), item)
    }

    #[inline(always)]
    unsafe fn repr(self) -> *mut PyUnicodeObject {
        pyo3_ffi::PyObject_Repr(self.into_ptr()) as *mut PyUnicodeObject
    }

    #[inline(always)]
    unsafe fn str_(self) -> *mut PyUnicodeObject {
        pyo3_ffi::PyObject_Str(self.into_ptr()) as *mut PyUnicodeObject
    }

    #[inline(always)]
    unsafe fn is_callable(self) -> bool {
        pyo3_ffi::PyCallable_Check(self.into_ptr()) != 0
    }

    #[inline(always)]
    unsafe fn is_type(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_TYPE_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_tuple(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_TUPLE_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_list(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_LIST_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_dict(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_DICT_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_long(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_LONG_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_unicode(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_UNICODE_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_bytes(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_BYTES_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_none(self) -> bool {
        self.into_ptr() == py::NoneObject
    }
}

unsafe impl<T: PyTypeInfo> PyObjectPtr for NonNull<T> {
    #[inline(always)]
    unsafe fn id(self) -> *mut PyLongObject {
        pyo3_ffi::PyLong_FromVoidPtr(self.into_ptr() as *mut c_void) as *mut PyLongObject
    }

    #[inline(always)]
    unsafe fn class(self) -> *mut PyTypeObject {
        (*self.into_ptr()).ob_type
    }

    #[inline(always)]
    unsafe fn refcount(self) -> Py_ssize_t {
        pyo3_ffi::Py_REFCNT(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn incref(self) {
        pyo3_ffi::Py_INCREF(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn decref(self) {
        pyo3_ffi::Py_DECREF(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn decref_nullable(self) {
        self.decref();
    }

    #[inline(always)]
    unsafe fn newref(self) -> NonNull<PyObject> {
        NonNull::new_unchecked(pyo3_ffi::Py_NewRef(self.into_ptr()))
    }

    #[inline(always)]
    unsafe fn getattr<N: IntoPyPtr>(self, name: N) -> *mut PyObject {
        pyo3_ffi::PyObject_GetAttr(self.into_ptr(), name.into_ptr())
    }

    #[inline(always)]
    unsafe fn getattr_cstr(self, name: &CStr) -> *mut PyObject {
        pyo3_ffi::PyObject_GetAttrString(self.into_ptr(), name.as_ptr())
    }

    #[inline(always)]
    unsafe fn getattr_opt<N: PyTypeInfo>(
        self,
        name: *mut N,
        result: &mut *mut PyObject,
    ) -> Presence {
        Presence(ffi::PyObject_GetOptionalAttr(
            self.into_ptr(),
            name as *mut PyObject,
            result,
        ))
    }

    #[inline(always)]
    unsafe fn set_attr<N: IntoPyPtr, V: IntoPyPtr>(self, name: N, value: V) -> Status {
        Status(pyo3_ffi::PyObject_SetAttr(
            self.into_ptr(),
            name.into_ptr(),
            value.into_ptr(),
        ))
    }

    #[inline(always)]
    unsafe fn set_attr_cstr<V: PyTypeInfo>(self, name: &CStr, value: *mut V) -> Status {
        Status(pyo3_ffi::PyObject_SetAttrString(
            self.into_ptr(),
            name.as_ptr(),
            value as *mut PyObject,
        ))
    }

    #[inline(always)]
    unsafe fn del_attr<N: PyTypeInfo>(self, name: *mut N) -> c_int {
        pyo3_ffi::PyObject_SetAttr(self.into_ptr(), name as *mut PyObject, ptr::null_mut())
    }

    #[inline(always)]
    unsafe fn del_attr_cstr(self, name: &CStr) -> c_int {
        pyo3_ffi::PyObject_DelAttrString(self.into_ptr(), name.as_ptr())
    }

    #[inline(always)]
    unsafe fn has_attr_cstr(self, name: &CStr) -> bool {
        pyo3_ffi::PyObject_HasAttrString(self.into_ptr(), name.as_ptr()) != 0
    }

    #[inline(always)]
    unsafe fn call(self) -> *mut PyObject {
        pyo3_ffi::PyObject_CallNoArgs(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn call_one<A: IntoPyPtr>(self, argument: A) -> *mut PyObject {
        pyo3_ffi::PyObject_CallOneArg(self.into_ptr(), argument.into_ptr())
    }

    #[inline(always)]
    unsafe fn call_with<A: IntoPyPtr>(self, args: A) -> *mut PyObject {
        pyo3_ffi::PyObject_CallObject(self.into_ptr(), args.into_ptr())
    }

    #[inline(always)]
    unsafe fn call_with_kwargs<A: IntoPyPtr, K: IntoPyPtr>(
        self,
        args: A,
        kwargs: K,
    ) -> *mut PyObject {
        pyo3_ffi::PyObject_Call(self.into_ptr(), args.into_ptr(), kwargs.into_ptr())
    }

    #[inline(always)]
    unsafe fn setitem<K: IntoPyPtr, V: IntoPyPtr>(self, key: K, value: V) -> Status {
        Status(pyo3_ffi::PyObject_SetItem(
            self.into_ptr(),
            key.into_ptr(),
            value.into_ptr(),
        ))
    }

    #[inline(always)]
    unsafe fn getitem<K: IntoPyPtr>(self, key: K) -> *mut PyObject {
        pyo3_ffi::PyObject_GetItem(self.into_ptr(), key.into_ptr())
    }

    #[inline(always)]
    unsafe fn get_iter(self) -> *mut PyObject {
        pyo3_ffi::PyObject_GetIter(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn iter_next(self) -> *mut PyObject {
        pyo3_ffi::PyIter_Next(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn fast_sequence(self, message: &CStr) -> *mut PyObject {
        ffi::PySequence_Fast(self.into_ptr(), message.as_ptr())
    }

    #[inline(always)]
    unsafe fn fast_sequence_item_unchecked(self, index: Py_ssize_t) -> *mut PyObject {
        ffi::PySequence_Fast_GET_ITEM(self.into_ptr(), index)
    }

    #[inline(always)]
    unsafe fn fast_sequence_length(self) -> Py_ssize_t {
        ffi::PySequence_Fast_GET_SIZE(self.into_ptr())
    }

    #[inline(always)]
    unsafe fn sequence_to_tuple(self) -> *mut PyTupleObject {
        pyo3_ffi::PySequence_Tuple(self.into_ptr()) as *mut PyTupleObject
    }

    #[inline(always)]
    unsafe fn sequence_to_list(self) -> *mut PyListObject {
        pyo3_ffi::PySequence_List(self.into_ptr()) as *mut PyListObject
    }

    #[cfg(all(Py_3_14, Py_GIL_DISABLED))]
    #[inline(always)]
    unsafe fn iter_next_item(self, item: &mut *mut PyObject) -> i32 {
        ffi::PyIter_NextItem(self.into_ptr(), item)
    }

    #[inline(always)]
    unsafe fn repr(self) -> *mut PyUnicodeObject {
        pyo3_ffi::PyObject_Repr(self.into_ptr()) as *mut PyUnicodeObject
    }

    #[inline(always)]
    unsafe fn str_(self) -> *mut PyUnicodeObject {
        pyo3_ffi::PyObject_Str(self.into_ptr()) as *mut PyUnicodeObject
    }

    #[inline(always)]
    unsafe fn is_callable(self) -> bool {
        pyo3_ffi::PyCallable_Check(self.into_ptr()) != 0
    }

    #[inline(always)]
    unsafe fn is_type(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_TYPE_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_tuple(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_TUPLE_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_list(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_LIST_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_dict(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_DICT_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_long(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_LONG_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_unicode(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_UNICODE_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_bytes(self) -> bool {
        (ffi::tp_flags_of(self.class()) & (Py_TPFLAGS_BYTES_SUBCLASS as c_ulong)) != 0
    }

    #[inline(always)]
    unsafe fn is_none(self) -> bool {
        self.into_ptr() == py::NoneObject
    }
}

pub unsafe trait PyObjectSlotPtr {
    unsafe fn clear(self);
}

unsafe impl<T: PyTypeInfo> PyObjectSlotPtr for *mut *mut T {
    #[inline(always)]
    unsafe fn clear(self) {
        if self.is_null() {
            return;
        }

        let old_value = *self;
        *self = ptr::null_mut();
        old_value.decref_nullable();
    }
}

#[cfg(Py_3_15)]
#[inline(always)]
pub unsafe fn get_item_if_contained<C: IntoPyPtr, K: IntoPyPtr>(
    container: C,
    key: K,
) -> *mut PyObject {
    let (container, key) = (container.into_ptr(), key.into_ptr());
    if pyo3_ffi::PySequence_Contains(container, key) <= 0 {
        return std::ptr::null_mut();
    }
    pyo3_ffi::PyObject_GetItem(container, key)
}
