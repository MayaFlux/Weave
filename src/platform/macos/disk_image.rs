//! Refusing to run from a place that goes away: a disk image, or the hidden
//! copy macOS makes of a downloaded app.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

#[derive(Clone, Copy)]
struct Volume {
    read_only: bool,
    system: bool,
}

/// Both passing places are mounted read only, wherever they are mounted. The
/// system volume is read only too, and permanent.
fn is_temporary(volume: Volume) -> bool {
    volume.read_only && !volume.system
}

fn volume_of(path: &Path) -> Option<Volume> {
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut found = std::mem::MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: the path is a C string and `found` is a statfs to fill.
    if unsafe { libc::statfs(path.as_ptr(), found.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: statfs succeeded, so it filled the structure.
    let flags = unsafe { found.assume_init() }.f_flags;
    Some(Volume {
        read_only: flags & libc::MNT_RDONLY as u32 != 0,
        system: flags & libc::MNT_ROOTFS as u32 != 0,
    })
}

pub(crate) fn running_from_one() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|executable| volume_of(&executable))
        .is_some_and(is_temporary)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(read_only: bool, system: bool) -> Volume {
        Volume { read_only, system }
    }

    #[test]
    fn only_a_read_only_volume_that_is_not_the_system_one_is_passing() {
        assert!(
            is_temporary(volume(true, false)),
            "a disk image or translocation"
        );
        assert!(
            !is_temporary(volume(false, false)),
            "Applications or an external drive"
        );
        assert!(
            !is_temporary(volume(true, true)),
            "the sealed system volume"
        );
    }

    #[test]
    fn a_build_on_this_machine_is_not_refused() {
        assert!(!running_from_one());
    }
}
