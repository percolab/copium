use std::hint::{likely, unlikely};
use std::os::raw::c_int;

#[repr(transparent)]
#[must_use]
pub struct Status(pub c_int);

#[repr(transparent)]
#[must_use]
pub struct Predicate(pub c_int);

#[repr(transparent)]
#[must_use]
pub struct Presence(pub c_int);

impl Status {
    #[inline(always)]
    pub fn ok(self) -> Option<()> {
        if likely(self.0 >= 0) {
            Some(())
        } else {
            None
        }
    }

    #[inline(always)]
    pub fn failed(self) -> bool {
        unlikely(self.0 < 0)
    }
}

impl Predicate {
    #[inline(always)]
    pub fn yes(self) -> Option<bool> {
        if likely(self.0 >= 0) {
            Some(self.0 != 0)
        } else {
            None
        }
    }
}

impl Presence {
    #[inline(always)]
    pub fn found(self) -> Option<bool> {
        if likely(self.0 >= 0) {
            Some(self.0 != 0)
        } else {
            None
        }
    }
}
