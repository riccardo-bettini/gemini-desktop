use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

static MONITOR_ACTIVE: AtomicBool = AtomicBool::new(false);
static MONITOR_GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Default)]
pub struct PerfProcessInfo {
    pub pid: u32,
    pub name: String,
    pub label: String,
    pub category: String,
    pub private_mb: f64,
    pub shared_mb: f64,
    pub working_set_mb: f64,
    pub cpu_percent: f64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct PerfSnapshot {
    /// Total Private Working Set (same metric shown in Windows Task Manager).
    pub ram_mb: f64,
    /// Total Shared Working Set (system DLLs / shared WebView2 runtime pages).
    pub ram_shared_mb: f64,
    /// Total gross Working Set (private + shared).
    pub ram_working_set_mb: f64,
    /// Total installed physical RAM on the machine (MB).
    pub ram_total_mb: f64,
    /// Private Working Set as a percentage of total physical RAM.
    pub ram_percent: f64,
    pub cpu_percent: f64,
    pub gpu_percent: f64,
    pub gpu_available: bool,
    pub net_down_kbps: f64,
    pub net_up_kbps: f64,
    pub process_count: usize,
    pub processes: Vec<PerfProcessInfo>,
}

#[cfg(windows)]
mod win_impl {
    use super::{PerfProcessInfo, PerfSnapshot};
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::time::Instant;
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
    use windows::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
        PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
        PDH_MORE_DATA,
    };
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };
    use windows_core::{w, PWSTR};

    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
    const PROCESS_COMMAND_LINE_INFORMATION: u32 = 60;
    const STATUS_BUFFER_TOO_SMALL: i32 = 0xC000_0023u32 as i32;
    const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004u32 as i32;

    #[repr(C)]
    #[derive(Default)]
    #[allow(non_snake_case)]
    struct PROCESS_MEMORY_COUNTERS_EX2 {
        cb: u32,
        PageFaultCount: u32,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
        PrivateUsage: usize,
        PrivateWorkingSetSize: usize,
        SharedCommitUsage: u64,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    struct UNICODE_STRING {
        Length: u16,
        MaximumLength: u16,
        Buffer: *mut u16,
    }

    #[repr(C)]
    #[derive(Default)]
    #[allow(non_snake_case)]
    struct MEMORYSTATUSEX {
        dwLength: u32,
        dwMemoryLoad: u32,
        ullTotalPhys: u64,
        ullAvailPhys: u64,
        ullTotalPageFile: u64,
        ullAvailPageFile: u64,
        ullTotalVirtual: u64,
        ullAvailVirtual: u64,
        ullAvailExtendedVirtual: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MEMORYSTATUSEX) -> i32;
    }

    fn read_total_system_ram_mb() -> f64 {
        unsafe {
            let mut status = MEMORYSTATUSEX {
                dwLength: size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut status) != 0 && status.ullTotalPhys > 0 {
                return status.ullTotalPhys as f64 / (1024.0 * 1024.0);
            }
        }
        0.0
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn NtQueryInformationProcess(
            process_handle: *mut c_void,
            process_information_class: u32,
            process_information: *mut c_void,
            process_information_length: u32,
            return_length: *mut u32,
        ) -> i32;
    }

    fn round1(v: f64) -> f64 {
        (v * 10.0).round() / 10.0
    }

    fn filetime_to_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    fn collect_process_tree(root_pid: u32) -> HashSet<u32> {
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                let mut only = HashSet::new();
                only.insert(root_pid);
                return only;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut entry).is_ok() {
                loop {
                    children
                        .entry(entry.th32ParentProcessID)
                        .or_default()
                        .push(entry.th32ProcessID);
                    if Process32NextW(snap, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }

        let mut tree = HashSet::new();
        let mut queue = VecDeque::new();
        tree.insert(root_pid);
        queue.push_back(root_pid);

        while let Some(pid) = queue.pop_front() {
            if let Some(kids) = children.get(&pid) {
                for &kid in kids {
                    if tree.insert(kid) {
                        queue.push_back(kid);
                    }
                }
            }
        }
        tree
    }

    unsafe fn query_exe_name(handle: HANDLE) -> String {
        let mut buf = vec![0u16; 512];
        let mut size = buf.len() as u32;
        if QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR::from_raw(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok()
            && size > 0
        {
            let full = String::from_utf16_lossy(&buf[..size as usize]);
            if let Some(file_name) = full.rsplit(['\\', '/']).next() {
                return file_name.to_string();
            }
            return full;
        }
        String::new()
    }

    unsafe fn query_command_line(handle: HANDLE) -> String {
        let mut needed: u32 = 0;
        let status = NtQueryInformationProcess(
            handle.0,
            PROCESS_COMMAND_LINE_INFORMATION,
            std::ptr::null_mut(),
            0,
            &mut needed,
        );
        if status != STATUS_BUFFER_TOO_SMALL && status != STATUS_INFO_LENGTH_MISMATCH {
            return String::new();
        }
        if needed == 0 || needed > 65536 {
            return String::new();
        }

        let mut buf = vec![0u8; needed as usize];
        let status = NtQueryInformationProcess(
            handle.0,
            PROCESS_COMMAND_LINE_INFORMATION,
            buf.as_mut_ptr() as *mut c_void,
            needed,
            &mut needed,
        );
        if status != 0 {
            return String::new();
        }
        let us = &*(buf.as_ptr() as *const UNICODE_STRING);
        if us.Buffer.is_null() || us.Length == 0 {
            return String::new();
        }
        let char_len = (us.Length as usize) / 2;
        let slice = std::slice::from_raw_parts(us.Buffer, char_len);
        String::from_utf16_lossy(slice)
    }

    fn extract_flag_value<'a>(cmdline: &'a str, flag: &str) -> Option<&'a str> {
        let lower = cmdline.to_ascii_lowercase();
        let idx = lower.find(flag)?;
        let rest = &cmdline[idx + flag.len()..];
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '"')
            .unwrap_or(rest.len());
        Some(&rest[..end])
    }

    fn classify_process(pid: u32, root_pid: u32, exe_name: &str, cmdline: &str) -> (String, String) {
        let exe_lower = exe_name.to_ascii_lowercase();
        if pid == root_pid || exe_lower == "gemini-desktop.exe" {
            let label = if exe_name.is_empty() {
                "App nativa (gemini-desktop.exe)".to_string()
            } else {
                format!("App nativa ({exe_name})")
            };
            return ("app".to_string(), label);
        }

        if exe_lower.contains("msedgewebview2") {
            if let Some(ptype) = extract_flag_value(cmdline, "--type=") {
                let ptype_lower = ptype.to_ascii_lowercase();
                return match ptype_lower.as_str() {
                    "renderer" => ("renderer".to_string(), "Renderer (pagina web)".to_string()),
                    "gpu-process" => ("gpu".to_string(), "GPU".to_string()),
                    "crashpad-handler" => ("utility".to_string(), "Crashpad".to_string()),
                    "utility" => {
                        let sub = extract_flag_value(cmdline, "--utility-sub-type=")
                            .map(|s| s.to_ascii_lowercase())
                            .unwrap_or_default();
                        let label = if sub.contains("network") {
                            "Rete (Utility)"
                        } else if sub.contains("audio") {
                            "Audio (Utility)"
                        } else if sub.contains("storage") {
                            "Storage (Utility)"
                        } else if sub.contains("video") {
                            "Video (Utility)"
                        } else {
                            "Utility"
                        };
                        ("utility".to_string(), label.to_string())
                    }
                    _ => ("utility".to_string(), format!("WebView2 ({ptype})")),
                };
            }
            return ("browser".to_string(), "Browser (WebView2)".to_string());
        }

        let fallback = if exe_name.is_empty() {
            format!("Processo {pid}")
        } else {
            exe_name.to_string()
        };
        ("other".to_string(), fallback)
    }

    unsafe fn read_process_memory(handle: HANDLE) -> Option<(u64, u64)> {
        let mut ex2 = PROCESS_MEMORY_COUNTERS_EX2 {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
            ..Default::default()
        };
        let ok_ex2 = K32GetProcessMemoryInfo(
            handle,
            &mut ex2 as *mut PROCESS_MEMORY_COUNTERS_EX2 as *mut PROCESS_MEMORY_COUNTERS,
            ex2.cb,
        )
        .as_bool();

        if ok_ex2 {
            let ws = ex2.WorkingSetSize as u64;
            let priv_ws = if ex2.PrivateWorkingSetSize > 0 || ws == 0 {
                (ex2.PrivateWorkingSetSize as u64).min(ws)
            } else {
                // Defensive fallback if OS returns 0 for PrivateWorkingSetSize on non-empty WS
                ws
            };
            return Some((priv_ws, ws));
        }

        let mut pmc = PROCESS_MEMORY_COUNTERS {
            cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        if K32GetProcessMemoryInfo(handle, &mut pmc, pmc.cb).as_bool() {
            let ws = pmc.WorkingSetSize as u64;
            return Some((ws, ws));
        }
        None
    }

    struct RawProcSample {
        pid: u32,
        private_bytes: u64,
        working_set_bytes: u64,
        cpu_time_100ns: Option<u64>,
    }

    fn read_process_samples(pids: &HashSet<u32>) -> Vec<RawProcSample> {
        let mut out = Vec::with_capacity(pids.len());
        for &pid in pids {
            unsafe {
                let handle = OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                    false,
                    pid,
                )
                .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid));
                let Ok(handle) = handle else {
                    continue;
                };

                let (private_bytes, working_set_bytes) =
                    read_process_memory(handle).unwrap_or((0, 0));

                let mut creation = FILETIME::default();
                let mut exit = FILETIME::default();
                let mut kernel = FILETIME::default();
                let mut user = FILETIME::default();
                let cpu_time_100ns =
                    if GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user)
                        .is_ok()
                    {
                        Some(filetime_to_u64(kernel) + filetime_to_u64(user))
                    } else {
                        None
                    };

                let _ = CloseHandle(handle);

                out.push(RawProcSample {
                    pid,
                    private_bytes,
                    working_set_bytes,
                    cpu_time_100ns,
                });
            }
        }
        out
    }

    fn read_process_identity(pid: u32, root_pid: u32) -> (String, String, String) {
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                let (cat, label) = classify_process(pid, root_pid, "", "");
                return (String::new(), label, cat);
            };
            let exe = query_exe_name(handle);
            let cmd = if exe.to_ascii_lowercase().contains("msedgewebview2") {
                query_command_line(handle)
            } else {
                String::new()
            };
            let _ = CloseHandle(handle);
            let (cat, label) = classify_process(pid, root_pid, &exe, &cmd);
            (exe, label, cat)
        }
    }

    fn read_network_totals() -> (u64, u64) {
        let mut rx: u64 = 0;
        let mut tx: u64 = 0;
        unsafe {
            let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut table).is_ok() && !table.is_null() {
                let count = (*table).NumEntries as usize;
                let rows_ptr = (*table).Table.as_ptr() as *const MIB_IF_ROW2;
                let rows = std::slice::from_raw_parts(rows_ptr, count);
                for row in rows {
                    if row.Type == IF_TYPE_SOFTWARE_LOOPBACK {
                        continue;
                    }
                    if row.OperStatus != IfOperStatusUp {
                        continue;
                    }
                    rx = rx.saturating_add(row.InOctets);
                    tx = tx.saturating_add(row.OutOctets);
                }
                FreeMibTable(table as *const c_void);
            }
        }
        (rx, tx)
    }

    pub struct GpuCounter {
        query: PDH_HQUERY,
        counter: PDH_HCOUNTER,
        primed: bool,
    }

    impl GpuCounter {
        pub fn new() -> Option<Self> {
            unsafe {
                let mut query = PDH_HQUERY::default();
                if PdhOpenQueryW(None, 0, &mut query) != 0 {
                    return None;
                }
                let mut counter = PDH_HCOUNTER::default();
                let status = PdhAddEnglishCounterW(
                    query,
                    w!("\\GPU Engine(*)\\Utilization Percentage"),
                    0,
                    &mut counter,
                );
                if status != 0 {
                    let _ = PdhCloseQuery(query);
                    return None;
                }
                let _ = PdhCollectQueryData(query);
                Some(Self {
                    query,
                    counter,
                    primed: true,
                })
            }
        }

        pub fn sample_for_pids(&mut self, pids: &HashSet<u32>) -> (f64, bool) {
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return (0.0, false);
                }
                if !self.primed {
                    self.primed = true;
                    return (0.0, true);
                }

                let mut buf_size: u32 = 0;
                let mut item_count: u32 = 0;
                let status = PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_size,
                    &mut item_count,
                    None,
                );
                if status != PDH_MORE_DATA || buf_size == 0 || item_count == 0 {
                    return (0.0, true);
                }

                let mut buffer = vec![0u8; buf_size as usize];
                let status = PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_size,
                    &mut item_count,
                    Some(buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W),
                );
                if status != 0 {
                    return (0.0, false);
                }

                let items = std::slice::from_raw_parts(
                    buffer.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W,
                    item_count as usize,
                );

                let prefixes: Vec<String> = pids.iter().map(|p| format!("pid_{p}_")).collect();
                let mut total_gpu: f64 = 0.0;

                for item in items {
                    if item.FmtValue.CStatus != 0 {
                        continue;
                    }
                    let name = item.szName.to_string().unwrap_or_default().to_ascii_lowercase();
                    if prefixes.iter().any(|p| name.starts_with(p)) {
                        let val = item.FmtValue.Anonymous.doubleValue;
                        if val.is_finite() && val > 0.0 {
                            total_gpu += val;
                        }
                    }
                }

                (total_gpu.clamp(0.0, 100.0), true)
            }
        }
    }

    impl Drop for GpuCounter {
        fn drop(&mut self) {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
        }
    }

    pub struct PerfSampler {
        root_pid: u32,
        num_cpus: f64,
        total_ram_mb: f64,
        last_times: HashMap<u32, u64>,
        identity_cache: HashMap<u32, (String, String, String)>,
        last_net: (u64, u64),
        last_instant: Instant,
        gpu: Option<GpuCounter>,
    }

    impl PerfSampler {
        pub fn new() -> Self {
            let root_pid = unsafe { GetCurrentProcessId() };
            let num_cpus = std::thread::available_parallelism()
                .map(|n| n.get() as f64)
                .unwrap_or(1.0)
                .max(1.0);
            let total_ram_mb = read_total_system_ram_mb();
            let pids = collect_process_tree(root_pid);
            let samples = read_process_samples(&pids);
            let mut last_times = HashMap::with_capacity(samples.len());
            for s in samples {
                if let Some(t) = s.cpu_time_100ns {
                    last_times.insert(s.pid, t);
                }
            }
            let last_net = read_network_totals();
            Self {
                root_pid,
                num_cpus,
                total_ram_mb,
                last_times,
                identity_cache: HashMap::new(),
                last_net,
                last_instant: Instant::now(),
                gpu: GpuCounter::new(),
            }
        }

        pub fn sample(&mut self) -> PerfSnapshot {
            let now = Instant::now();
            let elapsed_secs = now.duration_since(self.last_instant).as_secs_f64().max(0.05);
            self.last_instant = now;

            let pids = collect_process_tree(self.root_pid);
            self.identity_cache.retain(|pid, _| pids.contains(pid));

            let raw_samples = read_process_samples(&pids);
            let process_count = pids.len();

            let mut total_priv_bytes: u64 = 0;
            let mut total_ws_bytes: u64 = 0;
            let mut total_cpu_delta_100ns: u64 = 0;
            let mut new_times: HashMap<u32, u64> = HashMap::with_capacity(raw_samples.len());
            let mut processes: Vec<PerfProcessInfo> = Vec::with_capacity(raw_samples.len());

            for s in raw_samples {
                total_priv_bytes = total_priv_bytes.saturating_add(s.private_bytes);
                total_ws_bytes = total_ws_bytes.saturating_add(s.working_set_bytes);

                let proc_cpu_pct = if let Some(cur_time) = s.cpu_time_100ns {
                    new_times.insert(s.pid, cur_time);
                    if let Some(prev_time) = self.last_times.get(&s.pid) {
                        if cur_time >= *prev_time {
                            let delta = cur_time - *prev_time;
                            total_cpu_delta_100ns = total_cpu_delta_100ns.saturating_add(delta);
                            let secs = delta as f64 * 1e-7;
                            ((secs / (elapsed_secs * self.num_cpus)) * 100.0).clamp(0.0, 100.0)
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };

                let (name, label, category) = self
                    .identity_cache
                    .entry(s.pid)
                    .or_insert_with(|| read_process_identity(s.pid, self.root_pid))
                    .clone();

                let priv_mb = s.private_bytes as f64 / (1024.0 * 1024.0);
                let ws_mb = s.working_set_bytes as f64 / (1024.0 * 1024.0);
                let shared_mb = (s.working_set_bytes.saturating_sub(s.private_bytes)) as f64
                    / (1024.0 * 1024.0);

                processes.push(PerfProcessInfo {
                    pid: s.pid,
                    name,
                    label,
                    category,
                    private_mb: round1(priv_mb),
                    shared_mb: round1(shared_mb),
                    working_set_mb: round1(ws_mb),
                    cpu_percent: round1(proc_cpu_pct),
                });
            }

            processes.sort_by(|a, b| {
                b.private_mb
                    .total_cmp(&a.private_mb)
                    .then_with(|| b.working_set_mb.total_cmp(&a.working_set_mb))
            });

            self.last_times = new_times;

            // 1 FILETIME tick = 100 nanoseconds = 1e-7 seconds
            let cpu_secs = total_cpu_delta_100ns as f64 * 1e-7;
            let cpu_percent =
                ((cpu_secs / (elapsed_secs * self.num_cpus)) * 100.0).clamp(0.0, 100.0);

            let (rx, tx) = read_network_totals();
            let rx_delta = rx.saturating_sub(self.last_net.0);
            let tx_delta = tx.saturating_sub(self.last_net.1);
            self.last_net = (rx, tx);

            let net_down_kbps = (rx_delta as f64 / 1024.0) / elapsed_secs;
            let net_up_kbps = (tx_delta as f64 / 1024.0) / elapsed_secs;

            let (gpu_percent, gpu_available) = if let Some(gpu) = self.gpu.as_mut() {
                gpu.sample_for_pids(&pids)
            } else {
                (0.0, false)
            };

            let ram_priv_mb = total_priv_bytes as f64 / (1024.0 * 1024.0);
            let ram_ws_mb = total_ws_bytes as f64 / (1024.0 * 1024.0);
            let ram_shared_mb =
                (total_ws_bytes.saturating_sub(total_priv_bytes)) as f64 / (1024.0 * 1024.0);
            let ram_percent = if self.total_ram_mb > 0.0 {
                ((ram_priv_mb / self.total_ram_mb) * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };

            PerfSnapshot {
                ram_mb: round1(ram_priv_mb),
                ram_shared_mb: round1(ram_shared_mb),
                ram_working_set_mb: round1(ram_ws_mb),
                ram_total_mb: round1(self.total_ram_mb),
                ram_percent: round1(ram_percent),
                cpu_percent: round1(cpu_percent),
                gpu_percent: round1(gpu_percent),
                gpu_available,
                net_down_kbps: round1(net_down_kbps),
                net_up_kbps: round1(net_up_kbps),
                process_count,
                processes,
            }
        }
    }

    pub fn sample_quick() -> PerfSnapshot {
        let root_pid = unsafe { GetCurrentProcessId() };
        let pids = collect_process_tree(root_pid);
        let raw_samples = read_process_samples(&pids);
        let process_count = pids.len();

        let mut total_priv_bytes: u64 = 0;
        let mut total_ws_bytes: u64 = 0;
        let mut processes: Vec<PerfProcessInfo> = Vec::with_capacity(raw_samples.len());

        for s in raw_samples {
            total_priv_bytes = total_priv_bytes.saturating_add(s.private_bytes);
            total_ws_bytes = total_ws_bytes.saturating_add(s.working_set_bytes);
            let (name, label, category) = read_process_identity(s.pid, root_pid);
            let priv_mb = s.private_bytes as f64 / (1024.0 * 1024.0);
            let ws_mb = s.working_set_bytes as f64 / (1024.0 * 1024.0);
            let shared_mb = (s.working_set_bytes.saturating_sub(s.private_bytes)) as f64
                / (1024.0 * 1024.0);
            processes.push(PerfProcessInfo {
                pid: s.pid,
                name,
                label,
                category,
                private_mb: round1(priv_mb),
                shared_mb: round1(shared_mb),
                working_set_mb: round1(ws_mb),
                cpu_percent: 0.0,
            });
        }

        processes.sort_by(|a, b| {
            b.private_mb
                .total_cmp(&a.private_mb)
                .then_with(|| b.working_set_mb.total_cmp(&a.working_set_mb))
        });

        let ram_priv_mb = total_priv_bytes as f64 / (1024.0 * 1024.0);
        let ram_ws_mb = total_ws_bytes as f64 / (1024.0 * 1024.0);
        let ram_shared_mb =
            (total_ws_bytes.saturating_sub(total_priv_bytes)) as f64 / (1024.0 * 1024.0);
        let total_ram_mb = read_total_system_ram_mb();
        let ram_percent = if total_ram_mb > 0.0 {
            ((ram_priv_mb / total_ram_mb) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        PerfSnapshot {
            ram_mb: round1(ram_priv_mb),
            ram_shared_mb: round1(ram_shared_mb),
            ram_working_set_mb: round1(ram_ws_mb),
            ram_total_mb: round1(total_ram_mb),
            ram_percent: round1(ram_percent),
            cpu_percent: 0.0,
            gpu_percent: 0.0,
            gpu_available: false,
            net_down_kbps: 0.0,
            net_up_kbps: 0.0,
            process_count,
            processes,
        }
    }
}

pub fn sample_once() -> PerfSnapshot {
    #[cfg(windows)]
    {
        win_impl::sample_quick()
    }
    #[cfg(not(windows))]
    {
        PerfSnapshot::default()
    }
}

pub fn start(app: &AppHandle) {
    let gen = MONITOR_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    MONITOR_ACTIVE.store(true, Ordering::SeqCst);

    let app_handle = app.clone();
    std::thread::spawn(move || {
        #[cfg(windows)]
        let mut sampler = win_impl::PerfSampler::new();

        // Short warm-up so the very first delta reading is already accurate
        for _ in 0..5 {
            if !MONITOR_ACTIVE.load(Ordering::SeqCst) || MONITOR_GEN.load(Ordering::SeqCst) != gen {
                return;
            }
            std::thread::sleep(Duration::from_millis(80));
        }

        while MONITOR_ACTIVE.load(Ordering::SeqCst) && MONITOR_GEN.load(Ordering::SeqCst) == gen {
            #[cfg(windows)]
            let snap = sampler.sample();
            #[cfg(not(windows))]
            let snap = PerfSnapshot::default();

            let _ = app_handle.emit_to("toolbar_menu", "perf-updated", &snap);

            for _ in 0..10 {
                if !MONITOR_ACTIVE.load(Ordering::SeqCst)
                    || MONITOR_GEN.load(Ordering::SeqCst) != gen
                {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    });
}

pub fn stop() {
    MONITOR_ACTIVE.store(false, Ordering::SeqCst);
    MONITOR_GEN.fetch_add(1, Ordering::SeqCst);
}
