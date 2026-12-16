use std::os::raw::c_int;
use std::ptr;

use crate::deepcopy::{self, Borrowed, Donated};
use crate::memo::Memo;
use crate::py::{self, *};
use crate::py_obj;
use crate::py_str;

macro_rules! bail {
    ($e:expr) => {{
        let Some(pointer) = $e else {
            return ptr::null_mut();
        };
        pointer
    }};
}

// ── Error chaining ─────────────────────────────────────────

pub(crate) unsafe fn chain_type_error(msg: *mut PyObject) {
    unsafe {
        let (mut cause_type, mut cause_val, mut cause_tb) = py::err::fetch();

        if !cause_val.is_null() {
            py::err::normalize(&mut cause_type, &mut cause_val, &mut cause_tb);
        }

        let new_exc = PyExc_TypeError.call_one(msg);
        msg.decref();

        if new_exc.is_null() {
            py::err::restore(cause_type, cause_val, cause_tb);
            return;
        }

        if !cause_val.is_null() {
            py::err::set_cause(cause_val, new_exc);
            py::err::restore(cause_type, cause_val, cause_tb);
            return;
        }

        cause_type.decref_nullable();
        cause_tb.decref_nullable();

        py::err::set(PyExc_TypeError, new_exc);
        new_exc.decref();
    }
}

pub(crate) unsafe fn chain_typed_type_error<T: PyTypeInfo>(message: *mut T) {
    unsafe { chain_type_error(message.cast()) }
}

// ── Registry & reduce dispatch ─────────────────────────────

pub(crate) unsafe fn try_reduce_via_registry(
    obj: *mut PyObject,
    tp: *mut PyTypeObject,
) -> *mut PyObject {
    unsafe {
        let reducer = py_obj!(PyDictObject, "copyreg.dispatch_table").get_item(tp);
        if reducer.is_null() {
            return ptr::null_mut();
        }
        if !reducer.is_callable() {
            py::err::set_string(
                PyExc_TypeError,
                crate::cstr!("copyreg.dispatch_table value is not callable"),
            );
            return ptr::null_mut();
        }
        reducer.call_one(obj)
    }
}

pub(crate) unsafe fn call_reduce_method_preferring_ex(obj: *mut PyObject) -> *mut PyObject {
    unsafe {
        let mut reduce_ex: *mut PyObject = ptr::null_mut();
        let Some(has_reduce_ex) = obj
            .get_optional_attr(py_str!("__reduce_ex__"), &mut reduce_ex)
            .found()
        else {
            return ptr::null_mut();
        };
        if has_reduce_ex {
            let Some(four) = py::long::from_i64(4) else {
                reduce_ex.decref();
                return ptr::null_mut();
            };
            let res = reduce_ex.call_one(four);
            four.decref();
            reduce_ex.decref();
            return res;
        }
        let mut reduce: *mut PyObject = ptr::null_mut();
        let Some(has_reduce) = obj
            .get_optional_attr(py_str!("__reduce__"), &mut reduce)
            .found()
        else {
            return ptr::null_mut();
        };
        if has_reduce {
            let res = reduce.call();
            reduce.decref();
            return res;
        }
        py::err::set_string(
            py_obj!("copy.Error"),
            crate::cstr!("un(deep)copyable object (no reduce protocol)"),
        );
        ptr::null_mut()
    }
}

// ── Reduce result parsing ──────────────────────────────────

pub(crate) struct ReduceParts {
    pub(crate) callable: *mut PyObject,
    pub(crate) argument_tuple: *mut PyTupleObject,
    pub(crate) state: *mut PyObject,
    pub(crate) listitems: *mut PyObject,
    pub(crate) dictitems: *mut PyObject,
}

pub(crate) enum ReduceKind {
    Error,
    Tuple,
    String,
}

pub(crate) unsafe fn validate_reduce_tuple(
    reduce_result: *mut PyObject,
    reducing_type: *mut PyTypeObject,
) -> (ReduceKind, ReduceParts) {
    unsafe {
        let empty = ReduceParts {
            callable: ptr::null_mut(),
            argument_tuple: ptr::null_mut(),
            state: ptr::null_mut(),
            listitems: ptr::null_mut(),
            dictitems: ptr::null_mut(),
        };

        if !reduce_result.is_tuple() {
            if reduce_result.is_unicode() || reduce_result.is_bytes() {
                return (ReduceKind::String, empty);
            }
            py::err::set_string(
                PyExc_TypeError,
                crate::cstr!("__reduce__ must return a tuple or str"),
            );
            return (ReduceKind::Error, empty);
        }

        let reduce_tuple = PyTupleObject::cast_unchecked(reduce_result);
        let size = reduce_tuple.length();
        if size < 2 || size > 5 {
            py::err::set_string(
                PyExc_TypeError,
                crate::cstr!("tuple returned by __reduce__ must contain 2 through 5 elements"),
            );
            return (ReduceKind::Error, empty);
        }

        let callable = reduce_tuple.get_borrowed_unchecked(0);
        let argument_tuple_object = reduce_tuple.get_borrowed_unchecked(1);
        let none = py::NoneObject;
        let state_raw = if size >= 3 {
            reduce_tuple.get_borrowed_unchecked(2)
        } else {
            none
        };
        let list_raw = if size >= 4 {
            reduce_tuple.get_borrowed_unchecked(3)
        } else {
            none
        };
        let dict_raw = if size == 5 {
            reduce_tuple.get_borrowed_unchecked(4)
        } else {
            none
        };

        let argument_tuple = if argument_tuple_object.is_tuple() {
            argument_tuple_object.cast::<PyTupleObject>()
        } else {
            let coerced = argument_tuple_object.sequence_to_tuple();
            if coerced.is_null() {
                let msg = py::unicode::from_format!(
                    crate::cstr!(
                        "second element of the tuple returned by %s.__reduce__ must be a tuple, not %.200s"
                    ),
                    (*reducing_type).tp_name,
                    (*argument_tuple_object.class()).tp_name,
                );
                if !msg.is_null() {
                    chain_typed_type_error(msg);
                }
                return (ReduceKind::Error, empty);
            }
            let old = argument_tuple_object;
            reduce_tuple.steal_item_unchecked(1, coerced);
            old.decref();
            coerced
        };

        (
            ReduceKind::Tuple,
            ReduceParts {
                callable,
                argument_tuple,
                state: if state_raw == none {
                    ptr::null_mut()
                } else {
                    state_raw
                },
                listitems: if list_raw == none {
                    ptr::null_mut()
                } else {
                    list_raw
                },
                dictitems: if dict_raw == none {
                    ptr::null_mut()
                } else {
                    dict_raw
                },
            },
        )
    }
}

// ── Instance reconstruction ────────────────────────────────

unsafe fn call_tp_new(
    cls: *mut PyTypeObject,
    args: *mut PyObject,
    kwargs: *mut PyObject,
) -> *mut PyObject {
    unsafe {
        match (*cls).tp_new {
            Some(f) => f(cls, args, kwargs),
            None => {
                py::err::format!(
                    PyExc_TypeError,
                    crate::cstr!("cannot create '%.200s' instances: tp_new is NULL"),
                    (*cls).tp_name,
                );
                ptr::null_mut()
            }
        }
    }
}

unsafe fn reconstruct_newobj<M: Memo>(
    argument_tuple: *mut PyTupleObject,
    memo: &mut M,
) -> *mut PyObject {
    unsafe {
        let tuple = argument_tuple;
        let argument_count = tuple.length();
        if argument_count < 1 {
            py::err::set_string(
                PyExc_TypeError,
                crate::cstr!("__newobj__ requires at least 1 argument"),
            );
            return ptr::null_mut();
        }

        let class_object = tuple.get_borrowed_unchecked(0);
        if !class_object.is_type() {
            py::err::format!(
                PyExc_TypeError,
                crate::cstr!("__newobj__ arg 1 must be a type, not %.200s"),
                (*class_object.class()).tp_name,
            );
            return ptr::null_mut();
        }
        let class_pointer = class_object.cast::<PyTypeObject>();

        let arguments = bail!(py::tuple::new(argument_count - 1));

        for argument_index in 1..argument_count {
            let argument = tuple.get_borrowed_unchecked(argument_index);
            let copied = deepcopy::deepcopy(Borrowed(argument), memo);
            let Some(copied) = copied else {
                arguments.decref();
                return ptr::null_mut();
            };
            arguments.steal_item_unchecked(argument_index - 1, copied);
        }

        let instance = call_tp_new(class_pointer, arguments.into_ptr(), ptr::null_mut());
        arguments.decref();
        instance
    }
}

unsafe fn reconstruct_newobj_ex<M: Memo>(
    argument_tuple: *mut PyTupleObject,
    memo: &mut M,
    reducing_type: *mut PyTypeObject,
) -> *mut PyObject {
    unsafe {
        if argument_tuple.length() != 3 {
            py::err::format!(
                PyExc_TypeError,
                crate::cstr!("__newobj_ex__ requires 3 arguments, got %zd"),
                argument_tuple.length(),
            );
            return ptr::null_mut();
        }

        let class_object = argument_tuple.get_borrowed_unchecked(0);
        let mut arguments_object = argument_tuple.get_borrowed_unchecked(1);
        let mut keyword_arguments_object = argument_tuple.get_borrowed_unchecked(2);

        if !class_object.is_type() {
            py::err::format!(
                PyExc_TypeError,
                crate::cstr!("__newobj_ex__ arg 1 must be a type, not %.200s"),
                (*class_object.class()).tp_name,
            );
            return ptr::null_mut();
        }
        let class_pointer = class_object.cast::<PyTypeObject>();

        let mut coerced_arguments: *mut PyTupleObject = ptr::null_mut();
        let mut coerced_kwargs: *mut PyDictObject = ptr::null_mut();

        if !arguments_object.is_tuple() {
            coerced_arguments = arguments_object.sequence_to_tuple();
            if coerced_arguments.is_null() {
                let msg = py::unicode::from_format!(
                    crate::cstr!(
                        "__newobj_ex__ args in %s.__reduce__ result must be a tuple, not %.200s"
                    ),
                    (*reducing_type).tp_name,
                    (*arguments_object.class()).tp_name,
                );
                if !msg.is_null() {
                    chain_typed_type_error(msg);
                }
                return ptr::null_mut();
            }
            arguments_object = coerced_arguments.cast();
        }

        if !keyword_arguments_object.is_dict() {
            let Some(new_dictionary) = py::dict::new_presized(0) else {
                coerced_arguments.decref_nullable();
                return ptr::null_mut();
            };
            coerced_kwargs = new_dictionary.into_ptr().cast();
            if coerced_kwargs
                .merge(keyword_arguments_object, true)
                .failed()
            {
                let msg = py::unicode::from_format!(
                    crate::cstr!(
                        "__newobj_ex__ kwargs in %s.__reduce__ result must be a dict, not %.200s"
                    ),
                    (*reducing_type).tp_name,
                    (*keyword_arguments_object.class()).tp_name,
                );
                if !msg.is_null() {
                    chain_typed_type_error(msg);
                }
                coerced_arguments.decref_nullable();
                coerced_kwargs.decref();
                return ptr::null_mut();
            }
            keyword_arguments_object = coerced_kwargs.cast();
        }

        let copied_args = if coerced_arguments.is_null() {
            deepcopy::deepcopy(Borrowed(arguments_object), memo)
        } else {
            deepcopy::deepcopy(Donated(arguments_object), memo)
        };
        let Some(copied_args) = copied_args else {
            coerced_kwargs.decref_nullable();
            return ptr::null_mut();
        };

        let copied_kwargs = if coerced_kwargs.is_null() {
            deepcopy::deepcopy(Borrowed(keyword_arguments_object), memo)
        } else {
            deepcopy::deepcopy(Donated(keyword_arguments_object), memo)
        };
        let Some(copied_kwargs) = copied_kwargs else {
            copied_args.decref();
            return ptr::null_mut();
        };

        let ca = copied_args.into_ptr();
        let ck = copied_kwargs.into_ptr();
        let instance = call_tp_new(class_pointer, ca, ck);
        ca.decref();
        ck.decref();
        instance
    }
}

unsafe fn reconstruct_callable<M: Memo>(
    callable: *mut PyObject,
    argument_tuple: *mut PyTupleObject,
    memo: &mut M,
) -> *mut PyObject {
    unsafe {
        let argument_count = argument_tuple.length();

        if argument_count == 0 {
            return callable.call();
        }

        let copied_args = bail!(py::tuple::new(argument_count));

        for argument_index in 0..argument_count {
            let argument = argument_tuple.get_borrowed_unchecked(argument_index);
            let copied = deepcopy::deepcopy(Borrowed(argument), memo);
            let Some(copied) = copied else {
                copied_args.decref();
                return ptr::null_mut();
            };
            copied_args.steal_item_unchecked(argument_index, copied);
        }

        let instance = callable.call_with(copied_args);
        copied_args.decref();
        instance
    }
}

// ── State application ──────────────────────────────────────

unsafe fn apply_setstate<M: Memo>(
    instance: *mut PyObject,
    state: *mut PyObject,
    memo: &mut M,
) -> c_int {
    unsafe {
        let mut setstate: *mut PyObject = ptr::null_mut();
        let Some(has_setstate) = instance
            .get_optional_attr(py_str!("__setstate__"), &mut setstate)
            .found()
        else {
            return -1;
        };
        if !has_setstate {
            return 0;
        }

        let copied = deepcopy::deepcopy(Borrowed(state), memo);
        let Some(copied) = copied else {
            setstate.decref();
            return -1;
        };

        let result = setstate.call_one(copied);
        copied.decref();
        setstate.decref();

        if result.is_null() {
            return -1;
        }
        result.decref();
        1
    }
}

unsafe fn apply_dict_state<M: Memo>(
    instance: *mut PyObject,
    dict_state: *mut PyObject,
    memo: &mut M,
) -> c_int {
    unsafe {
        if dict_state.is_null() || dict_state.is_none() {
            return 0;
        }

        let copied = deepcopy::deepcopy(Borrowed(dict_state), memo);
        let Some(copied) = copied else {
            return -1;
        };

        if !copied.is_dict() {
            let instance_dict = instance.getattr(py_str!("__dict__"));
            if instance_dict.is_null() {
                copied.decref();
                return -1;
            }
            let instance_dictionary = PyDictObject::cast_unchecked(instance_dict);
            let ret = instance_dictionary.merge(copied, true);
            instance_dict.decref();
            if ret.failed() {
                let msg = py::unicode::from_format!(
                    crate::cstr!(
                        "dict state from %s.__reduce__ must be a dict or mapping, got %.200s"
                    ),
                    (*instance.class()).tp_name,
                    (*copied.class()).tp_name,
                );
                if !msg.is_null() {
                    chain_typed_type_error(msg);
                }
                copied.decref();
                return -1;
            }
            copied.decref();
            return 0;
        }

        let copied_dictionary = PyDictObject::cast_unchecked(copied.into_ptr());
        let instance_dict = instance.getattr(py_str!("__dict__"));
        if instance_dict.is_null() {
            copied.decref();
            return -1;
        }

        let mut key: *mut PyObject = ptr::null_mut();
        let mut value: *mut PyObject = ptr::null_mut();
        let mut pos: Py_ssize_t = 0;
        let mut ret: c_int = 0;

        while copied_dictionary.dict_next(&mut pos, &mut key, &mut value) {
            if instance_dict.setitem(key, value).failed() {
                ret = -1;
                break;
            }
        }

        instance_dict.decref();
        copied.decref();
        ret
    }
}

unsafe fn apply_slot_state<M: Memo>(
    instance: *mut PyObject,
    slotstate: *mut PyObject,
    memo: &mut M,
) -> c_int {
    unsafe {
        if slotstate.is_null() || slotstate.is_none() {
            return 0;
        }

        let copied = deepcopy::deepcopy(Borrowed(slotstate), memo);
        let Some(copied) = copied else {
            return -1;
        };

        if !copied.is_dict() {
            let items_attr = copied.getattr_cstr(crate::cstr!("items"));
            if items_attr.is_null() {
                let msg = py::unicode::from_format!(
                    crate::cstr!(
                        "slot state from %s.__reduce__ must be a dict or have an items() method, got %.200s"
                    ),
                    (*instance.class()).tp_name,
                    (*copied.class()).tp_name,
                );
                if !msg.is_null() {
                    chain_typed_type_error(msg);
                }
                copied.decref();
                return -1;
            }
            let items = items_attr.call();
            items_attr.decref();
            copied.decref();
            if items.is_null() {
                return -1;
            }

            let iterator = items.get_iter();
            items.decref();
            if iterator.is_null() {
                return -1;
            }

            let mut ret: c_int = 0;
            loop {
                let pair = iterator.iter_next();
                if pair.is_null() {
                    break;
                }
                let seq = pair.fast_sequence(crate::cstr!("items() must return pairs"));
                pair.decref();
                if seq.is_null() {
                    ret = -1;
                    break;
                }
                if seq.fast_sequence_length() != 2 {
                    seq.decref();
                    if py::err::occurred().is_null() {
                        py::err::set_string(
                            PyExc_ValueError,
                            crate::cstr!("not enough values to unpack"),
                        );
                    }
                    ret = -1;
                    break;
                }
                let k = seq.fast_sequence_item_unchecked(0);
                let v = seq.fast_sequence_item_unchecked(1);
                let rc = instance.set_attr(k, v);
                seq.decref();
                if rc.failed() {
                    ret = -1;
                    break;
                }
            }
            if ret == 0 && !py::err::occurred().is_null() {
                ret = -1;
            }
            iterator.decref();
            return ret;
        }

        let mut key: *mut PyObject = ptr::null_mut();
        let mut value: *mut PyObject = ptr::null_mut();
        let mut pos: Py_ssize_t = 0;
        let mut ret: c_int = 0;

        let copied_dictionary = PyDictObject::cast_unchecked(copied.into_ptr());

        while copied_dictionary.dict_next(&mut pos, &mut key, &mut value) {
            if instance.set_attr(key, value).failed() {
                ret = -1;
                break;
            }
        }

        copied.decref();
        ret
    }
}

unsafe fn apply_state_tuple<M: Memo>(
    instance: *mut PyObject,
    state: *mut PyObject,
    memo: &mut M,
) -> c_int {
    unsafe {
        let mut dict_state = state;
        let mut slotstate: *mut PyObject = ptr::null_mut();

        if state.is_tuple() {
            let tuple_state = PyTupleObject::cast_unchecked(state);
            if tuple_state.length() == 2 {
                dict_state = tuple_state.get_borrowed_unchecked(0);
                slotstate = tuple_state.get_borrowed_unchecked(1);
            }
        }

        if apply_dict_state(instance, dict_state, memo) < 0 {
            return -1;
        }
        if apply_slot_state(instance, slotstate, memo) < 0 {
            return -1;
        }
        0
    }
}

unsafe fn apply_listitems<M: Memo>(
    instance: *mut PyObject,
    listitems: *mut PyObject,
    memo: &mut M,
) -> c_int {
    unsafe {
        if listitems.is_null() {
            return 0;
        }

        let append = instance.getattr(py_str!("append"));
        if append.is_null() {
            return -1;
        }

        let iterator = listitems.get_iter();
        if iterator.is_null() {
            append.decref();
            return -1;
        }

        let mut ret: c_int = 0;
        loop {
            let item = iterator.iter_next();
            if item.is_null() {
                break;
            }
            let copied = deepcopy::deepcopy(Donated(item), memo);
            let Some(copied) = copied else {
                ret = -1;
                break;
            };
            let result = append.call_one(copied);
            copied.decref();
            if result.is_null() {
                ret = -1;
                break;
            }
            result.decref();
        }

        if ret == 0 && !py::err::occurred().is_null() {
            ret = -1;
        }
        iterator.decref();
        append.decref();
        ret
    }
}

unsafe fn apply_dictitems<M: Memo>(
    instance: *mut PyObject,
    dictitems: *mut PyObject,
    memo: &mut M,
) -> c_int {
    unsafe {
        if dictitems.is_null() {
            return 0;
        }

        let iterator = dictitems.get_iter();
        if iterator.is_null() {
            return -1;
        }

        let mut ret: c_int = 0;
        loop {
            let pair = iterator.iter_next();
            if pair.is_null() {
                break;
            }

            let (mut key, mut value);
            if pair.is_tuple() {
                let pair_tuple = PyTupleObject::cast_unchecked(pair);
                if pair_tuple.length() == 2 {
                    key = pair_tuple.get_borrowed_unchecked(0).newref().into_ptr();
                    value = pair_tuple.get_borrowed_unchecked(1).newref().into_ptr();
                } else {
                    let seq = pair.fast_sequence(crate::cstr!("cannot unpack non-sequence"));
                    if seq.is_null() {
                        pair.decref();
                        ret = -1;
                        break;
                    }
                    let n = seq.fast_sequence_length();
                    if n != 2 {
                        seq.decref();
                        pair.decref();
                        if n < 2 {
                            py::err::format!(
                                PyExc_ValueError,
                                crate::cstr!("not enough values to unpack (expected 2, got %zd)"),
                                n,
                            );
                        } else {
                            py::err::format!(
                                PyExc_ValueError,
                                crate::cstr!("too many values to unpack (expected 2, got %zd)"),
                                n,
                            );
                        }
                        ret = -1;
                        break;
                    }
                    key = seq.fast_sequence_item_unchecked(0).newref().into_ptr();
                    value = seq.fast_sequence_item_unchecked(1).newref().into_ptr();
                    seq.decref();
                }
            } else {
                let seq = pair.fast_sequence(crate::cstr!("cannot unpack non-sequence"));
                if seq.is_null() {
                    pair.decref();
                    ret = -1;
                    break;
                }
                let n = seq.fast_sequence_length();
                if n != 2 {
                    seq.decref();
                    pair.decref();
                    if n < 2 {
                        py::err::format!(
                            PyExc_ValueError,
                            crate::cstr!("not enough values to unpack (expected 2, got %zd)"),
                            n,
                        );
                    } else {
                        py::err::format!(
                            PyExc_ValueError,
                            crate::cstr!("too many values to unpack (expected 2, got %zd)"),
                            n,
                        );
                    }
                    ret = -1;
                    break;
                }
                key = seq.fast_sequence_item_unchecked(0).newref().into_ptr();
                value = seq.fast_sequence_item_unchecked(1).newref().into_ptr();
                seq.decref();
            }
            pair.decref();

            let Some(key_copy) = deepcopy::deepcopy(Donated(key), memo) else {
                value.decref();
                ret = -1;
                break;
            };
            key = key_copy.into_ptr();

            let Some(val_copy) = deepcopy::deepcopy(Donated(value), memo) else {
                key.decref();
                ret = -1;
                break;
            };
            value = val_copy.into_ptr();

            let status = instance.setitem(key, value);
            key.decref();
            value.decref();
            if status.failed() {
                ret = -1;
                break;
            }
        }

        if ret == 0 && !py::err::occurred().is_null() {
            ret = -1;
        }
        iterator.decref();
        ret
    }
}

// ── Main entry point ───────────────────────────────────────

pub unsafe fn reconstruct<M: Memo>(
    original: *mut PyObject,
    tp: *mut PyTypeObject,
    memo: &mut M,
    probe: M::Probe,
) -> *mut PyObject {
    unsafe {
        let mut reduce_result = try_reduce_via_registry(original, tp);
        if reduce_result.is_null() {
            if !py::err::occurred().is_null() {
                return ptr::null_mut();
            }
            reduce_result = call_reduce_method_preferring_ex(original);
            if reduce_result.is_null() {
                return ptr::null_mut();
            }
        }

        let (kind, parts) = validate_reduce_tuple(reduce_result, tp);

        match kind {
            ReduceKind::Error => {
                reduce_result.decref();
                return ptr::null_mut();
            }
            ReduceKind::String => {
                reduce_result.decref();
                return original.newref().into_ptr();
            }
            ReduceKind::Tuple => {}
        }

        let instance = if parts.callable == py_obj!("copyreg.__newobj__") {
            reconstruct_newobj(parts.argument_tuple, memo)
        } else if parts.callable == py_obj!("copyreg.__newobj_ex__") {
            reconstruct_newobj_ex(parts.argument_tuple, memo, tp)
        } else {
            reconstruct_callable(parts.callable, parts.argument_tuple, memo)
        };

        if instance.is_null() {
            reduce_result.decref();
            return ptr::null_mut();
        }

        if memo.memoize(original, instance, &probe).failed() {
            instance.decref();
            reduce_result.decref();
            return ptr::null_mut();
        }

        if !parts.state.is_null() {
            let applied = apply_setstate(instance, parts.state, memo);
            if applied < 0 {
                memo.forget(original, &probe);
                instance.decref();
                reduce_result.decref();
                return ptr::null_mut();
            }
            if applied == 0 && apply_state_tuple(instance, parts.state, memo) < 0 {
                memo.forget(original, &probe);
                instance.decref();
                reduce_result.decref();
                return ptr::null_mut();
            }
        }

        if apply_listitems(instance, parts.listitems, memo) < 0 {
            memo.forget(original, &probe);
            instance.decref();
            reduce_result.decref();
            return ptr::null_mut();
        }

        if apply_dictitems(instance, parts.dictitems, memo) < 0 {
            memo.forget(original, &probe);
            instance.decref();
            reduce_result.decref();
            return ptr::null_mut();
        }

        reduce_result.decref();
        instance
    }
}
