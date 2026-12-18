//! Process memory (working set, private commit) for the RAM measurements.

/// (working set bytes, private committed bytes) of this process.
#[cfg(windows)]
pub fn process_memory() -> (u64, u64) {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb);
        if ok.is_err() {
            return (0, 0);
        }
        (c.WorkingSetSize as u64, c.PrivateUsage as u64)
    }
}

#[cfg(not(windows))]
pub fn process_memory() -> (u64, u64) {
    (0, 0)
}
