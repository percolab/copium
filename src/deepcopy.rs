use std::hint::{likely, unlikely};
use std::ptr;
use std::ptr::NonNull;

use crate::dict_iter::DictIter;
use crate::memo::Memo;
use crate::py::{self, *};
use crate::py_str;

trait PyDeepCopy {
    unsafe fn deepcopy<M: Memo>(self, memo: &mut M, probe: M::Probe) -> PyResult;
}

#[repr(transparent)]
#[derive(Clone, Copy)]
pub(crate) struct Borrowed(pub(crate) *mut PyObject);

#[repr(transparent)]
pub(crate) struct Donated(pub(crate) *mut PyObject);

pub(crate) unsafe trait PyRef {
    fn as_ptr(&self) -> *mut PyObject;
    unsafe fn into_atomic_return(self) -> NonNull<PyObject>;
    unsafe fn release(self);
}

unsafe impl PyRef for Borrowed {
    #[inline(always)]
    fn as_ptr(&self) -> *mut PyObject {
        self.0
    }

    #[inline(always)]
    unsafe fn into_atomic_return(self) -> NonNull<PyObject> {
        self.0.newref()
    }

    #[inline(always)]
    unsafe fn release(self) {}
}

unsafe impl PyRef for Donated {
    #[inline(always)]
    fn as_ptr(&self) -> *mut PyObject {
        self.0
    }

    #[inline(always)]
    unsafe fn into_atomic_return(self) -> NonNull<PyObject> {
        NonNull::new_unchecked(self.0)
    }

    #[inline(always)]
    unsafe fn release(self) {
        self.0.decref();
    }
}

macro_rules! protect_stack {
    ($expr:expr) => {{
        if unlikely(crate::recursion::enter() < 0) {
            return None;
        }
        let result = $expr;
        crate::recursion::leave();
        result
    }};
}

#[inline(always)]
unsafe fn is_prememo_atomic<M: Memo>(cls: *mut PyTypeObject) -> bool {
    // NativeMemo
    if !M::RECALL_CAN_ERROR {
        return cls.is_literal_immutable();
    }

    // AnyMemo or DictMemo

    // Python 3.14 checks atomics before checking memo, so we can do it here
    #[cfg(Py_3_14)]
    {
        cls.is_literal_immutable() || cls.is_builtin_immutable() || cls.is_type_subclass()
    }
    // Python < 3.14 doesn't check for atomic until it first checks memo
    // since AnyMemo/DiceMemo can error, in order to preserve the semantics
    // don't short circuit if it's atomic and let memo lookup potentially fail
    #[cfg(not(Py_3_14))]
    {
        let _ = cls;
        false
    }
}

#[inline(never)]
unsafe fn is_postmemo_atomic<M: Memo>(cls: *mut PyTypeObject) -> bool {
    if !M::RECALL_CAN_ERROR {
        return cls.is_type_subclass() || cls.is_builtin_immutable() || cls.is_stdlib_immutable();
    }

    #[cfg(Py_3_14)]
    {
        cls.is_stdlib_immutable()
    }

    #[cfg(not(Py_3_14))]
    {
        cls.is_atomic_immutable()
    }
}

#[inline(never)]
unsafe fn deepcopy_dispatch<M: Memo>(
    object_pointer: *mut PyObject,
    object_class: *mut PyTypeObject,
    memo: &mut M,
    probe: M::Probe,
) -> PyResult {
    unsafe {
        #[cfg(not(Py_GIL_DISABLED))]
        object_pointer.incref();
        let result = deepcopy_by_class(object_pointer, object_class, memo, probe);
        #[cfg(not(Py_GIL_DISABLED))]
        object_pointer.decref();
        result
    }
}

#[inline(always)]
unsafe fn deepcopy_by_class<M: Memo>(
    object_pointer: *mut PyObject,
    object_class: *mut PyTypeObject,
    memo: &mut M,
    probe: M::Probe,
) -> PyResult {
    unsafe {
        if let Some(tuple_object) = PyTupleObject::cast_exact(object_pointer, object_class) {
            return protect_stack!(tuple_object.deepcopy(memo, probe));
        }
        if let Some(dict_object) = PyDictObject::cast_exact(object_pointer, object_class) {
            return protect_stack!(dict_object.deepcopy(memo, probe));
        }
        if let Some(list_object) = PyListObject::cast_exact(object_pointer, object_class) {
            return protect_stack!(list_object.deepcopy(memo, probe));
        }
        if let Some(set_object) = PySetObject::cast_exact(object_pointer, object_class) {
            return protect_stack!(set_object.deepcopy(memo, probe));
        }

        if let Some(frozenset_object) = PyFrozensetObject::cast_exact(object_pointer, object_class)
        {
            return protect_stack!(frozenset_object.deepcopy(memo, probe));
        }
        #[cfg(Py_3_15)]
        if let Some(frozendict_object) =
            PyFrozenDictObject::cast_exact(object_pointer, object_class)
        {
            return protect_stack!(frozendict_object.deepcopy(memo, probe));
        }
        if let Some(byte_array_object) = PyByteArrayObject::cast_exact(object_pointer, object_class)
        {
            return byte_array_object.deepcopy(memo, probe);
        }
        if let Some(method_object) = PyMethodObject::cast_exact(object_pointer, object_class) {
            return method_object.deepcopy(memo, probe);
        }

        object_pointer.deepcopy(memo, probe)
    }
}

#[inline(always)]
unsafe fn deepcopy_unless_found<M: Memo>(
    (probe, found): (M::Probe, *mut PyObject),
    object_pointer: *mut PyObject,
    object_class: *mut PyTypeObject,
    is_atomic: bool,
    memo: &mut M,
) -> PyResult {
    unsafe {
        if !found.is_null() {
            return Some(NonNull::new_unchecked(found));
        }
        if M::RECALL_CAN_ERROR && unlikely(!py::err::occurred().is_null()) {
            return None;
        }
        if is_atomic {
            return Some(object_pointer.newref());
        }
        deepcopy_dispatch(object_pointer, object_class, memo, probe)
    }
}

#[inline(never)]
unsafe fn deepcopy_recall<M: Memo>(
    object_pointer: *mut PyObject,
    object_class: *mut PyTypeObject,
    is_atomic: bool,
    memo: &mut M,
) -> PyResult {
    unsafe {
        if let Some(probe) = memo.probe_if_unknown(object_pointer) {
            return deepcopy_dispatch(object_pointer, object_class, memo, probe);
        }
        if !memo.is_indexed() {
            return deepcopy_recall_unindexed(object_pointer, object_class, is_atomic, memo);
        }
        let recalled = memo.recall_indexed(object_pointer);
        deepcopy_unless_found(recalled, object_pointer, object_class, is_atomic, memo)
    }
}

#[inline(never)]
unsafe fn deepcopy_recall_unindexed<M: Memo>(
    object_pointer: *mut PyObject,
    object_class: *mut PyTypeObject,
    is_atomic: bool,
    memo: &mut M,
) -> PyResult {
    unsafe {
        if M::RECALL_CAN_ERROR {
            object_pointer.incref();
        }
        let recalled = memo.recall(object_pointer);
        let result = deepcopy_unless_found(recalled, object_pointer, object_class, is_atomic, memo);
        if M::RECALL_CAN_ERROR {
            object_pointer.decref();
        }
        result
    }
}

#[inline(always)]
pub unsafe fn deepcopy<R: PyRef, M: Memo>(object: R, memo: &mut M) -> PyResult {
    unsafe {
        let object_pointer = object.as_ptr();
        let object_class = object_pointer.class();

        if likely(is_prememo_atomic::<M>(object_class)) {
            return Some(object.into_atomic_return());
        }

        // We don't want to check all uncommon atomic types before the most likely
        // candidates like builtin containers. Checking issubclass flag is fast enough
        // to make sure that we won't.
        let is_atomic =
            !object_class.is_list_tuple_or_dict_subclass() && is_postmemo_atomic::<M>(object_class);
        if is_atomic && !memo.may_remember_atomic() {
            return Some(object.into_atomic_return());
        }

        let result = deepcopy_recall(object_pointer, object_class, is_atomic, memo);
        object.release();
        result
    }
}

#[cfg(Py_GIL_DISABLED)]
#[inline(always)]
unsafe fn item_at(list: *mut PyListObject, index: Py_ssize_t) -> Option<Donated> {
    unsafe {
        let item = list.get_owned_check_bounds(index);
        (!item.is_null()).then_some(Donated(item))
    }
}

#[cfg(not(Py_GIL_DISABLED))]
#[inline(always)]
unsafe fn item_at(list: *mut PyListObject, index: Py_ssize_t) -> Option<Borrowed> {
    unsafe { (index < list.length()).then(|| Borrowed(list.get_borrowed_unchecked(index))) }
}

impl PyDeepCopy for *mut PyListObject {
    #[inline(never)]
    unsafe fn deepcopy<M: Memo>(self, memo: &mut M, probe: M::Probe) -> PyResult {
        unsafe {
            let sz = self.length();
            let copied = py::list::new(sz)?;

            let ellipsis = py::EllipsisObject;
            for i in 0..sz {
                #[cfg(not(Py_3_12))]
                ellipsis.incref();
                copied.steal_item_unchecked(i, ellipsis);
            }

            if memo.memoize(self, copied, &probe).failed() {
                copied.decref();
                return None;
            }

            for i in 0..sz {
                let Some(item) = item_at(self, i) else {
                    py::err::set_string(
                        PyExc_RuntimeError,
                        crate::cstr!("list changed size during iteration"),
                    );
                    memo.forget(self, &probe);
                    copied.decref();
                    return None;
                };

                let item_copy = deepcopy(item, memo);

                let Some(item_copy) = item_copy else {
                    memo.forget(self, &probe);
                    copied.decref();
                    return None;
                };

                let raw = item_copy;
                let mut size_changed = false;
                py::critical_section::enter(copied, || {
                    if unlikely(copied.length() != sz) {
                        size_changed = true;
                    } else {
                        #[cfg(not(Py_3_12))]
                        let old_item = copied.get_borrowed_unchecked(i);
                        copied.steal_item_unchecked(i, raw);
                        #[cfg(not(Py_3_12))]
                        old_item.decref();
                    }
                });
                if unlikely(size_changed) {
                    raw.decref();
                    py::err::set_string(
                        PyExc_RuntimeError,
                        crate::cstr!("list changed size during iteration"),
                    );
                    memo.forget(self, &probe);
                    copied.decref();
                    return None;
                }
            }

            ok(copied)
        }
    }
}

impl PyDeepCopy for *mut PyTupleObject {
    #[inline(never)]
    unsafe fn deepcopy<M: Memo>(self, memo: &mut M, probe: M::Probe) -> PyResult {
        unsafe {
            let sz = self.length();
            let copied = py::tuple::new(sz)?;

            let mut all_same = true;
            for i in 0..sz {
                let item = self.get_borrowed_unchecked(i);
                let item_copy = deepcopy(Borrowed(item), memo);
                let Some(item_copy) = item_copy else {
                    copied.decref();
                    return None;
                };
                let raw = item_copy;
                if raw.into_ptr() != item {
                    all_same = false;
                }
                copied.steal_item_unchecked(i, raw);
            }

            if all_same {
                copied.decref();
                return Some(self.newref());
            }

            let existing = memo.recall_probed(self, &probe);
            if unlikely(!existing.is_null()) {
                copied.decref();
                return ok(NonNull::new_unchecked(existing));
            }

            if memo.memoize(self, copied, &probe).failed() {
                copied.decref();
                return None;
            }

            ok(copied)
        }
    }
}

#[inline(always)]
unsafe fn deepcopy_pair<K: PyRef, V: PyRef, M: Memo>(
    key: K,
    value: V,
    memo: &mut M,
) -> Option<(NonNull<PyObject>, NonNull<PyObject>)> {
    unsafe {
        let Some(key_copy) = deepcopy(key, memo) else {
            value.release();
            return None;
        };
        let Some(value_copy) = deepcopy(value, memo) else {
            key_copy.decref();
            return None;
        };
        Some((key_copy, value_copy))
    }
}

#[cfg(Py_GIL_DISABLED)]
#[inline(always)]
unsafe fn deepcopy_dict_item<M: Memo>(
    key: *mut PyObject,
    value: *mut PyObject,
    memo: &mut M,
) -> Option<(NonNull<PyObject>, NonNull<PyObject>)> {
    unsafe { deepcopy_pair(Donated(key), Donated(value), memo) }
}

#[cfg(not(Py_GIL_DISABLED))]
#[inline(always)]
unsafe fn deepcopy_dict_item<M: Memo>(
    key: *mut PyObject,
    value: *mut PyObject,
    memo: &mut M,
) -> Option<(NonNull<PyObject>, NonNull<PyObject>)> {
    unsafe {
        let copying_key_runs_no_code = !M::RECALL_CAN_ERROR && key.class().is_literal_immutable();
        if likely(copying_key_runs_no_code) {
            deepcopy_pair(Borrowed(key), Borrowed(value), memo)
        } else {
            value.incref();
            deepcopy_pair(Borrowed(key), Donated(value), memo)
        }
    }
}

impl PyDeepCopy for *mut PyDictObject {
    #[inline(never)]
    unsafe fn deepcopy<M: Memo>(self, memo: &mut M, probe: M::Probe) -> PyResult {
        unsafe {
            let copied = py::dict::new_presized(self.len())?;

            if memo.memoize(self, copied, &probe).failed() {
                copied.decref();
                return None;
            }

            for item in DictIter::over(self) {
                let Some((key, value)) = item else {
                    memo.forget(self, &probe);
                    copied.decref();
                    return None;
                };

                let Some((key_copy, val_copy)) = deepcopy_dict_item(key, value, memo) else {
                    memo.forget(self, &probe);
                    copied.decref();
                    return None;
                };

                let rc = copied.set_item_steal_two(key_copy, val_copy);

                if rc.failed() {
                    memo.forget(self, &probe);
                    copied.decref();
                    return None;
                }
            }

            ok(copied)
        }
    }
}

impl PyDeepCopy for *mut PySetObject {
    #[inline(never)]
    unsafe fn deepcopy<M: Memo>(self, memo: &mut M, probe: M::Probe) -> PyResult {
        unsafe {
            let sz = self.len();
            if sz < 0 {
                return None;
            }
            let snapshot = py::tuple::new(sz)?;

            let mut i: Py_ssize_t = 0;
            py::critical_section::enter(self, || {
                let mut pos: Py_ssize_t = 0;
                let mut item: *mut PyObject = ptr::null_mut();
                let mut hash: Py_hash_t = 0;
                while self.next_entry(&mut pos, &mut item, &mut hash) {
                    item.incref();
                    snapshot.steal_item_unchecked(i, item);
                    i += 1;
                }
            });

            let Some(copied) = py::set::new() else {
                snapshot.decref();
                return None;
            };

            if memo.memoize(self, copied, &probe).failed() {
                snapshot.decref();
                copied.decref();
                return None;
            }

            for j in 0..i {
                let item = snapshot.get_borrowed_unchecked(j);
                let item_copy = deepcopy(Borrowed(item), memo);
                let Some(item_copy) = item_copy else {
                    snapshot.decref();
                    memo.forget(self, &probe);
                    copied.decref();
                    return None;
                };
                let raw = item_copy;
                let rc = copied.add_item(raw);
                raw.decref();
                if rc.failed() {
                    snapshot.decref();
                    memo.forget(self, &probe);
                    copied.decref();
                    return None;
                }
            }

            snapshot.decref();
            ok(copied)
        }
    }
}

impl PyDeepCopy for *mut PyFrozensetObject {
    #[inline(never)]
    unsafe fn deepcopy<M: Memo>(self, memo: &mut M, probe: M::Probe) -> PyResult {
        unsafe {
            let sz = self.len();
            if sz < 0 {
                return None;
            }

            // stdlib exercises memo usability before reconstructing frozenset
            // members via the reduce-style path, so malformed mappings must
            // fail here rather than later in nested copies.
            if memo.ensure_memo_is_valid() < 0 {
                return None;
            }

            let snapshot = py::tuple::new(sz)?;

            let mut pos: Py_ssize_t = 0;
            let mut item: *mut PyObject = ptr::null_mut();
            let mut hash: Py_hash_t = 0;
            let mut i: Py_ssize_t = 0;
            while self.next_entry(&mut pos, &mut item, &mut hash) {
                item.incref();
                snapshot.steal_item_unchecked(i, item);
                i += 1;
            }

            let Some(items) = py::tuple::new(i) else {
                snapshot.decref();
                return None;
            };

            for j in 0..i {
                let orig = snapshot.get_borrowed_unchecked(j);
                let item_copy = deepcopy(Borrowed(orig), memo);
                let Some(item_copy) = item_copy else {
                    snapshot.decref();
                    items.decref();
                    return None;
                };
                items.steal_item_unchecked(j, item_copy);
            }
            snapshot.decref();

            let copied = py::set::frozen_from(items);
            items.decref();
            let Some(copied) = copied else {
                return None;
            };

            if memo.memoize(self, copied, &probe).failed() {
                copied.decref();
                return None;
            }

            ok(copied)
        }
    }
}

#[cfg(Py_3_15)]
impl PyDeepCopy for *mut PyFrozenDictObject {
    #[inline(never)]
    unsafe fn deepcopy<M: Memo>(self, memo: &mut M, probe: M::Probe) -> PyResult {
        unsafe {
            let items = py::dict::new_presized(self.size())?;

            let mut position: Py_ssize_t = 0;
            let mut key: *mut PyObject = ptr::null_mut();
            let mut value: *mut PyObject = ptr::null_mut();
            while self.next_entry(&mut position, &mut key, &mut value) {
                let Some(key_copy) = deepcopy(Borrowed(key), memo) else {
                    items.decref();
                    return None;
                };
                let Some(value_copy) = deepcopy(Borrowed(value), memo) else {
                    key_copy.decref();
                    items.decref();
                    return None;
                };
                if items.set_item_steal_two(key_copy, value_copy).failed() {
                    items.decref();
                    return None;
                }
            }

            let existing = memo.recall_probed(self, &probe);
            if unlikely(!existing.is_null()) {
                items.decref();
                return ok(NonNull::new_unchecked(existing));
            }

            let copied = py::frozendict::from_dict(items);
            items.decref();
            let copied = copied?;

            if memo.memoize(self, copied, &probe).failed() {
                copied.decref();
                return None;
            }

            ok(copied)
        }
    }
}

impl PyDeepCopy for *mut PyByteArrayObject {
    #[inline(never)]
    unsafe fn deepcopy<M: Memo>(self, memo: &mut M, probe: M::Probe) -> PyResult {
        unsafe {
            let sz = self.len();
            let copied = py::bytearray::new(sz)?;

            if sz > 0 {
                ptr::copy_nonoverlapping(self.as_ptr(), copied.as_mut_ptr(), sz as usize);
            }

            if memo.memoize(self, copied, &probe).failed() {
                copied.decref();
                return None;
            }

            ok(copied)
        }
    }
}

impl PyDeepCopy for *mut PyMethodObject {
    #[inline(never)]
    unsafe fn deepcopy<M: Memo>(self, memo: &mut M, probe: M::Probe) -> PyResult {
        unsafe {
            let func = self.function();
            let instance = self.self_obj();

            let copied_self = deepcopy(Borrowed(instance), memo);

            let Some(copied_self) = copied_self else {
                return None;
            };

            let copied = py::method::new(func, copied_self);
            copied_self.decref();

            let Some(copied) = copied else {
                return None;
            };

            if memo.memoize(self, copied, &probe).failed() {
                copied.decref();
                return None;
            }

            ok(copied)
        }
    }
}

impl PyDeepCopy for *mut PyObject {
    #[inline(never)]
    unsafe fn deepcopy<M: Memo>(self, memo: &mut M, probe: M::Probe) -> PyResult {
        unsafe {
            let mut custom_deepcopy_method: *mut PyObject = ptr::null_mut();
            let Some(has_custom_deepcopy_method) = self
                .get_optional_attr(py_str!("__deepcopy__"), &mut custom_deepcopy_method)
                .found()
            else {
                return None;
            };
            if has_custom_deepcopy_method {
                return deepcopy_custom(self, custom_deepcopy_method, memo, probe);
            }

            let result = crate::reduce::reconstruct(self, self.class(), memo, probe);
            if result.is_null() {
                None
            } else {
                ok(NonNull::new_unchecked(result))
            }
        }
    }
}

unsafe fn deepcopy_custom<M: Memo>(
    object: *mut PyObject,
    custom_deepcopy_method: *mut PyObject,
    memo: &mut M,
    probe: M::Probe,
) -> PyResult {
    unsafe {
        let checkpoint = memo.checkpoint();
        let mut copied = custom_deepcopy_method.call_one(memo.as_call_arg());

        if copied.is_null() {
            if let Some(saved_checkpoint) = checkpoint {
                let native_memo = memo.as_native_memo();
                if !native_memo.is_null() {
                    copied = crate::fallback::maybe_retry_with_dict_memo(
                        object,
                        custom_deepcopy_method,
                        &mut *native_memo,
                        saved_checkpoint,
                    );
                }
            }
        }

        custom_deepcopy_method.decref();

        if copied.is_null() {
            return None;
        }

        if copied != object {
            if memo.memoize(object, copied, &probe).failed() {
                copied.decref();
                return None;
            }
        }

        ok(NonNull::new_unchecked(copied))
    }
}
