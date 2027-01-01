//! Here is no package, so nothing is ever replaced.

use super::{Failure, Place};

pub struct Installed;

impl Installed {
    pub fn new() -> Self {
        Self
    }
}

impl Place for Installed {
    fn prepare(&self) -> Result<(), Failure> {
        Err(Failure::NoPackage)
    }
    fn unpack(&self, _: &[u8], _: &str) -> Result<(), Failure> {
        Err(Failure::NoPackage)
    }
    fn exchange(&self) -> Result<(), Failure> {
        Err(Failure::NoPackage)
    }
    fn clear(&self) {}
}
