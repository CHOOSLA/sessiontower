//! Current resident set, sampled after the terminal is idle.

const MB: f64 = 1_000_000.0;

#[cfg(target_os = "linux")]
pub(super) fn rss_mb() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kb = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?;
    Some(kb as f64 * 1024.0 / MB)
}

#[cfg(windows)]
pub(super) fn rss_mb() -> Option<f64> {
    use windows_sys::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let bytes = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: bytes,
        ..Default::default()
    };
    // The current process pseudo-handle needs no close. The output points to a live buffer
    // of exactly the size passed to PSAPI.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, bytes) };
    (ok != 0).then_some(counters.WorkingSetSize as f64 / MB)
}

#[cfg(target_os = "macos")]
#[allow(deprecated)]
pub(super) fn rss_mb() -> Option<f64> {
    let mut info = std::mem::MaybeUninit::<libc::mach_task_basic_info>::uninit();
    let mut count = libc::MACH_TASK_BASIC_INFO_COUNT;
    // task_info writes the MACH_TASK_BASIC_INFO layout to the appropriately sized buffer.
    // A successful call returns the count of natural_t words written.
    let status = unsafe {
        libc::task_info(
            libc::mach_task_self(),
            libc::MACH_TASK_BASIC_INFO,
            info.as_mut_ptr().cast(),
            &mut count,
        )
    };
    if status == libc::KERN_SUCCESS && count == libc::MACH_TASK_BASIC_INFO_COUNT {
        Some(unsafe { info.assume_init() }.resident_size as f64 / MB)
    } else {
        None
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub(super) fn rss_mb() -> Option<f64> {
    None
}

#[cfg(target_os = "macos")]
pub(super) fn release_unused_heap() {
    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut libc::c_void, goal: libc::size_t)
        -> libc::size_t;
    }
    unsafe {
        malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn release_unused_heap() {}
