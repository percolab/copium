mod any;
mod dict;
mod native;
mod pool;
mod pytype;
mod table;

use std::ptr;

use crate::py::{IntoPyPtr, PyObject, PyTypeInfo, Status};
pub use any::AnyMemo;
pub use dict::DictMemo;
pub use native::PyMemoObject;
pub use pool::{acquire_memo, release_memo};
pub use pytype::{memo_ready_type, Memo_Type};
pub use table::{KeepaliveVec, MemoTable, UndoLog};

pub type MemoCheckpoint = usize;

pub trait Memo: Sized {
    type Probe;

    const RECALL_CAN_ERROR: bool;

    #[inline(always)]
    fn may_remember_atomic(&self) -> bool {
        true
    }

    unsafe fn recall<T: PyTypeInfo>(&mut self, object: *mut T) -> (Self::Probe, *mut T);

    #[inline(always)]
    fn is_indexed(&self) -> bool {
        false
    }

    #[inline(always)]
    unsafe fn recall_indexed<T: PyTypeInfo>(&mut self, object: *mut T) -> (Self::Probe, *mut T) {
        self.recall(object)
    }

    #[inline(always)]
    unsafe fn probe_if_unknown<T: PyTypeInfo>(&mut self, _object: *mut T) -> Option<Self::Probe> {
        None
    }

    unsafe fn recall_probed<T: PyTypeInfo>(
        &mut self,
        object: *mut T,
        probe: &Self::Probe,
    ) -> *mut T {
        let _ = probe;
        self.recall(object).1
    }

    unsafe fn memoize<T: PyTypeInfo, C: IntoPyPtr>(
        &mut self,
        original: *mut T,
        copy: C,
        probe: &Self::Probe,
    ) -> Status;

    unsafe fn forget<T: PyTypeInfo>(&mut self, original: *mut T, probe: &Self::Probe);

    unsafe fn as_call_arg(&mut self) -> *mut PyObject;

    #[inline(always)]
    unsafe fn ensure_memo_is_valid(&mut self) -> i32 {
        0
    }

    #[inline(always)]
    unsafe fn checkpoint(&mut self) -> Option<MemoCheckpoint> {
        None
    }

    #[inline(always)]
    unsafe fn as_native_memo(&mut self) -> *mut PyMemoObject {
        ptr::null_mut()
    }
}
