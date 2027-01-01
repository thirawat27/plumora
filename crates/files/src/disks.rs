//! How full the disks are.

use std::path::PathBuf;

use crate::mounts::{Mount, mounts};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    pub place: PathBuf,
    pub kind: String,
    pub size: u64,
    pub used: u64,
    /// For everybody. Some of the rest can be kept for the system.
    pub free: u64,
}

pub fn disks() -> Vec<Disk> {
    let full = |Mount { place, kind, .. }| {
        let is = rustix::fs::statvfs(&place).ok()?;
        let [size, rest, free] =
            [is.f_blocks, is.f_bfree, is.f_bavail].map(|blocks| blocks.checked_mul(is.f_frsize).unwrap_or(0));
        (size > 0).then(|| Disk { place, kind, size, used: size.saturating_sub(rest), free })
    };
    mounts().into_iter().filter_map(full).collect()
}
