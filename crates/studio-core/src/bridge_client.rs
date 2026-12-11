use crate::runtime_guard::check_no_conflicting_tiktok_studio;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_TIKTOK_BASE_DIRS: &[&str] = &[
    r"C:\Program Files\TikTok LIVE Studio",
    r"C:\Program Files (x86)\TikTok LIVE Studio",
];

const STAGED_SOURCE_MARKER: &str = ".staged_source.json";
pub const ENGINE_NOT_INSTALLED_ERR: &str = "ENGINE_NOT_INSTALLED";

fn is_reparse_point(path: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        std::fs::symlink_metadata(path)
            .map(|m| (m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0)
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::fs::symlink_metadata(path)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
    }
}

/// Returns the staged TikTok LIVE engine version recorded inside `.runtime`.
pub fn staged_runtime_version(project_root: &Path) -> Option<String> {
    let runtime_dir = project_root.join(".runtime");
    let marker_path = runtime_dir.join(STAGED_SOURCE_MARKER);
    if let Ok(raw) = std::fs::read_to_string(&marker_path)
        && let Ok(val) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}'))
        && let Some(ver) = val.get("version").and_then(Value::as_str)
        && let Some((maj, min, pat)) = parse_semver_tuple(ver)
    {
        return Some(format!("{maj}.{min}.{pat}"));
    }
    detect_installed_version(&runtime_dir)
}

/// Returns `true` when `.runtime` contains a complete, self-contained standalone engine
/// (no broken directory junctions back to `C:\Program Files\TikTok LIVE Studio`).
pub fn is_standalone_runtime_ready(project_root: &Path) -> bool {
    let rt = project_root.join(".runtime");
    let app = rt.join("resources").join("app");
    let sdk_lib = app.join("electron").join("sdk").join("lib");
    let required_files = [
        rt.join("TikTok LIVE Studio.exe"),
        rt.join("tt_crash_reporter_dylib.dll"),
        app.join("bridge.js"),
        app.join("proto").join("mediasdk_proto.json"),
        sdk_lib.join("MediaSDK_Server.exe"),
    ];
    if !required_files.iter().all(|p| p.is_file()) {
        return false;
    }
    let standalone_dirs = [
        rt.join("data"),
        sdk_lib.join("ttlh_module"),
        sdk_lib.join("camera"),
        sdk_lib.join("MediaSDK_V2").join("RTCSDK_RES"),
    ];
    standalone_dirs
        .iter()
        .all(|d| d.is_dir() && !is_reparse_point(d))
}

/// Parse a `major.minor.patch` prefix (ignoring any pre-release/build suffix) into a numeric tuple
/// so versions sort semantically (`1.42.0 > 1.41.10 > 1.41.2 > 1.9.9`).
pub fn parse_semver_tuple(raw: &str) -> Option<(u32, u32, u32)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+', ' ']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    let patch = parts.next()?.parse::<u32>().ok()?;
    Some((major, minor, patch))
}

/// Detect the installed TikTok LIVE Studio version from `<source_dir>\resources\app\package.json`,
/// falling back to the directory basename when it contains a semver string.
pub fn detect_installed_version(source_dir: &Path) -> Option<String> {
    let pkg_path = source_dir
        .join("resources")
        .join("app")
        .join("package.json");
    if let Ok(raw) = std::fs::read_to_string(&pkg_path)
        && let Ok(val) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}'))
        && let Some(ver) = val.get("version").and_then(Value::as_str)
        && let Some((maj, min, pat)) = parse_semver_tuple(ver)
    {
        return Some(format!("{maj}.{min}.{pat}"));
    }

    source_dir
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(parse_semver_tuple)
        .map(|(maj, min, pat)| format!("{maj}.{min}.{pat}"))
}

fn has_tiktok_studio_exe(dir: &Path) -> bool {
    dir.join("TikTok LIVE Studio.exe").is_file()
}

/// Resolve a concrete TikTok LIVE Studio version directory from either:
/// 1) a direct version folder (`...\1.41.2`) containing `TikTok LIVE Studio.exe`,
/// 2) a root install folder (`...\TikTok LIVE Studio`) via `launcher_config.json`'s `cur_path`, or
/// 3) the highest semver version subdirectory inside the root install folder.
pub fn resolve_tiktok_version_dir_in_base(base_dir: &Path) -> Option<PathBuf> {
    if has_tiktok_studio_exe(base_dir) {
        return Some(base_dir.to_path_buf());
    }
    if !base_dir.is_dir() {
        return None;
    }

    let launcher_cfg = base_dir.join("launcher_config.json");
    if let Ok(raw) = std::fs::read_to_string(&launcher_cfg)
        && let Ok(val) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}'))
        && let Some(cur) = val.get("cur_path").and_then(Value::as_str)
    {
        let cur_trimmed = cur.trim();
        if !cur_trimmed.is_empty() {
            let candidate = base_dir.join(cur_trimmed);
            if has_tiktok_studio_exe(&candidate) {
                return Some(candidate);
            }
        }
    }

    let entries = std::fs::read_dir(base_dir).ok()?;
    let mut best: Option<((u32, u32, u32), String, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() || !has_tiktok_studio_exe(&path) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let ver_tuple = detect_installed_version(&path)
            .and_then(|v| parse_semver_tuple(&v))
            .or_else(|| parse_semver_tuple(&name))
            .unwrap_or((0, 0, 0));
        let replace = match &best {
            None => true,
            Some((best_ver, best_name, _)) => {
                (ver_tuple, name.as_str()) > (*best_ver, best_name.as_str())
            }
        };
        if replace {
            best = Some((ver_tuple, name, path));
        }
    }
    best.map(|(_, _, p)| p)
}

/// Auto-detect the locally installed TikTok LIVE Studio version directory.
/// Honors `TTL_SOURCE_DIR` (accepting either the root install directory or a specific version folder)
/// before scanning standard Windows installation directories.
pub fn resolve_tiktok_install_dir() -> Result<PathBuf, String> {
    if let Ok(custom) = std::env::var("TTL_SOURCE_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let custom_path = PathBuf::from(trimmed);
            return resolve_tiktok_version_dir_in_base(&custom_path).ok_or_else(|| {
                format!(
                    "TikTok LIVE Studio executable not found inside TTL_SOURCE_DIR ({})",
                    custom_path.display()
                )
            });
        }
    }

    let mut roots: Vec<PathBuf> = DEFAULT_TIKTOK_BASE_DIRS.iter().map(PathBuf::from).collect();
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA")
        && !local_app_data.trim().is_empty()
    {
        let base = PathBuf::from(local_app_data);
        roots.push(base.join("Programs").join("TikTok LIVE Studio"));
        roots.push(base.join("TikTok LIVE Studio"));
    }

    for root in roots {
        if let Some(found) = resolve_tiktok_version_dir_in_base(&root) {
            return Ok(found);
        }
    }

    Err(
        "TikTok LIVE Studio installation not found. Install TikTok LIVE Studio or set TTL_SOURCE_DIR."
            .into(),
    )
}

fn normalize_path_key(p: &Path) -> String {
    let canonical = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = canonical.to_string_lossy().replace('/', "\\");
    s.strip_prefix(r"\\?\")
        .unwrap_or(&s)
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

pub fn runtime_needs_restage(project_root: &Path, source_dir: &Path) -> bool {
    let runtime_dir = project_root.join(".runtime");
    let runtime_exe = runtime_dir.join("TikTok LIVE Studio.exe");
    let bridge_js_dst = runtime_dir.join("resources").join("app").join("bridge.js");
    let proto_dst = runtime_dir
        .join("resources")
        .join("app")
        .join("proto")
        .join("mediasdk_proto.json");
    if !runtime_exe.is_file() || !bridge_js_dst.is_file() || !proto_dst.is_file() {
        return true;
    }

    let marker_path = runtime_dir.join(STAGED_SOURCE_MARKER);
    let Ok(raw) = std::fs::read_to_string(&marker_path) else {
        return true;
    };
    let Ok(val) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) else {
        return true;
    };
    let staged_dir = val.get("sourceDir").and_then(Value::as_str).unwrap_or("");
    let staged_ver = val.get("version").and_then(Value::as_str).unwrap_or("");
    let is_standalone_flag = val
        .get("standalone")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if staged_dir.is_empty() || staged_ver.is_empty() {
        return true;
    }
    // Upgrade legacy junction-based `.runtime` to full standalone once when local OG is available
    if !is_standalone_flag || !is_standalone_runtime_ready(project_root) {
        return true;
    }

    let current_ver = detect_installed_version(source_dir).unwrap_or_default();
    if let (Some(sv), Some(cv)) = (
        parse_semver_tuple(staged_ver),
        parse_semver_tuple(&current_ver),
    ) {
        // Never downgrade a newer standalone CDN-updated engine back to an older local OG install
        if sv > cv {
            return false;
        }
        if cv > sv {
            return true;
        }
    }
    // If staged from CDN, keep standalone runtime intact
    if staged_dir.starts_with("cdn:") {
        return false;
    }
    normalize_path_key(Path::new(staged_dir)) != normalize_path_key(source_dir)
}

/// Lean Chromium + V8 flags passed to the headless bridge so Electron skips GPU process allocation,
/// caps V8 heap and disk caches, and keeps CPU/VRAM free for games while still allowing on-demand
/// software-rendered Official Browser Login if requested.
pub const HEADLESS_ELECTRON_ARGS: &[&str] = &[
    "--disable-gpu",
    "--disable-gpu-compositing",
    "--in-process-gpu",
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-domain-reliability",
    "--disable-sync",
    "--disable-extensions",
    "--disable-speech-api",
    "--disable-default-apps",
    "--disable-breakpad",
    "--disable-crash-reporter",
    "--disable-dev-shm-usage",
    "--disable-gpu-shader-disk-cache",
    "--no-default-browser-check",
    "--metrics-recording-only",
    "--disable-features=MediaRouter,OptimizationHints,Translate,BackForwardCache,SpareRendererForSitePerProcess,AudioServiceOutOfProcess",
    "--disk-cache-size=1048576",
    "--media-cache-size=1048576",
    "--renderer-process-limit=1",
    "--js-flags=--max-old-space-size=64",
];

pub struct BridgeSpawnConfig {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub extra_env: Vec<(String, String)>,
    pub connect_timeout: Duration,
}

type PendingMap = HashMap<u64, mpsc::SyncSender<Result<Value, String>>>;

pub struct BridgeClient {
    child: Mutex<Child>,
    child_pid: u32,
    req_writer: Mutex<File>,
    pending: Arc<Mutex<PendingMap>>,
    events: Arc<Mutex<Vec<(String, Value)>>>,
    connected: Arc<AtomicBool>,
    next_id: AtomicU64,
}

fn unique_pipe_token() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}_{}_{}", std::process::id(), nanos, seq)
}

fn open_pipe_with_retry(path: &str, write_mode: bool, deadline: Instant) -> Result<File, String> {
    loop {
        let mut opts = OpenOptions::new();
        if write_mode {
            opts.write(true);
        } else {
            opts.read(true);
        }
        match opts.open(path) {
            Ok(file) => return Ok(file),
            Err(err) => {
                if Instant::now() >= deadline {
                    return Err(format!("Timed out connecting to Named Pipe {path}: {err}"));
                }
                thread::sleep(Duration::from_millis(40));
            }
        }
    }
}

pub fn ensure_runtime_staged(project_root: &Path, source_dir: &Path) -> Result<PathBuf, String> {
    let runtime_exe = project_root.join(".runtime").join("TikTok LIVE Studio.exe");
    let bridge_js_src = project_root.join("bridge").join("app").join("bridge.js");
    let bridge_js_dst = project_root
        .join(".runtime")
        .join("resources")
        .join("app")
        .join("bridge.js");

    if !runtime_needs_restage(project_root, source_dir) {
        // Same TikTok LIVE Studio version already staged: keep bridge JS synced cheaply
        let _ = std::fs::copy(&bridge_js_src, &bridge_js_dst);
        let proto_core_src = project_root
            .join("bridge")
            .join("app")
            .join("protocol_core.js");
        let proto_core_dst = project_root
            .join(".runtime")
            .join("resources")
            .join("app")
            .join("protocol_core.js");
        let _ = std::fs::copy(proto_core_src, proto_core_dst);
        return Ok(runtime_exe);
    }

    let script = project_root.join("bridge").join("stage_runtime.ps1");
    let mut stage_cmd = Command::new("powershell");
    crate::hide_console_window(&mut stage_cmd);
    let output = stage_cmd
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script.to_string_lossy(),
            "-SourceDir",
            &source_dir.to_string_lossy(),
            "-ProjectRoot",
            &project_root.to_string_lossy(),
            "-ForceRestage",
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Failed to run stage_runtime.ps1: {e}"))?;

    if !output.status.success() || !runtime_exe.is_file() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.is_empty() {
            return Err("Failed to stage headless runtime directory".into());
        }
        return Err(format!(
            "Failed to stage headless runtime directory: {stderr}"
        ));
    }
    Ok(runtime_exe)
}

pub fn sync_bridge_js_into_runtime(project_root: &Path) {
    let app_dst = project_root.join(".runtime").join("resources").join("app");
    for fname in ["bridge.js", "protocol_core.js"] {
        let src = project_root.join("bridge").join("app").join(fname);
        let dst = app_dst.join(fname);
        if src.is_file() && app_dst.is_dir() {
            let _ = std::fs::copy(src, dst);
        }
    }
}

/// Terminates any lingering processes launched from `<project_root>\.runtime` using pure Win32
/// APIs (<2 ms, zero PowerShell/WMI spawn overhead).
pub fn cleanup_stale_staged_runtime_processes(project_root: &Path) {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;

        const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
        const PROCESS_TERMINATE: u32 = 0x0001;
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;

        #[repr(C)]
        struct ProcessEntry32W {
            dw_size: u32,
            cnt_usage: u32,
            th32_process_id: u32,
            th32_default_heap_id: usize,
            th32_module_id: u32,
            cnt_threads: u32,
            th32_parent_process_id: u32,
            pc_pri_class_base: i32,
            dw_flags: u32,
            sz_exe_file: [u16; 260],
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
            fn Process32FirstW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
            fn Process32NextW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
            fn OpenProcess(
                dw_desired_access: u32,
                b_inherit_handle: i32,
                dw_process_id: u32,
            ) -> *mut c_void;
            fn QueryFullProcessImageNameW(
                h_process: *mut c_void,
                dw_flags: u32,
                lp_exe_name: *mut u16,
                lpdw_size: *mut u32,
            ) -> i32;
            fn TerminateProcess(h_process: *mut c_void, u_exit_code: u32) -> i32;
            fn CloseHandle(h_object: *mut c_void) -> i32;
        }

        let runtime_prefix = normalize_path_key(&project_root.join(".runtime"));
        if runtime_prefix.is_empty() {
            return;
        }
        let my_pid = std::process::id();

        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap == INVALID_HANDLE_VALUE {
                return;
            }
            let mut pe = ProcessEntry32W {
                dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
                cnt_usage: 0,
                th32_process_id: 0,
                th32_default_heap_id: 0,
                th32_module_id: 0,
                cnt_threads: 0,
                th32_parent_process_id: 0,
                pc_pri_class_base: 0,
                dw_flags: 0,
                sz_exe_file: [0u16; 260],
            };
            let mut path_buf = [0u16; 1024];
            if Process32FirstW(snap, &mut pe) != 0 {
                loop {
                    let pid = pe.th32_process_id;
                    if pid != 0 && pid != my_pid {
                        let h = OpenProcess(
                            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
                            0,
                            pid,
                        );
                        if !h.is_null() {
                            let mut len = path_buf.len() as u32;
                            if QueryFullProcessImageNameW(h, 0, path_buf.as_mut_ptr(), &mut len)
                                != 0
                                && len > 0
                            {
                                let exe_str = String::from_utf16_lossy(&path_buf[..len as usize]);
                                let norm = normalize_path_key(Path::new(&exe_str));
                                if norm.starts_with(&runtime_prefix) {
                                    let _ = TerminateProcess(h, 0);
                                }
                            }
                            let _ = CloseHandle(h);
                        }
                    }
                    if Process32NextW(snap, &mut pe) == 0 {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = project_root;
}

impl BridgeClient {
    pub fn spawn_official_headless(project_root: &Path) -> Result<Self, String> {
        cleanup_stale_staged_runtime_processes(project_root);
        check_no_conflicting_tiktok_studio(&[])?;

        let runtime_dir = project_root.join(".runtime");
        let runtime_exe = runtime_dir.join("TikTok LIVE Studio.exe");
        let local_og = resolve_tiktok_install_dir().ok();

        let (final_exe, detected_version, path_extra) = if let Some(install_dir) = local_og {
            let exe = ensure_runtime_staged(project_root, &install_dir)?;
            let ver = staged_runtime_version(project_root)
                .or_else(|| detect_installed_version(&install_dir))
                .unwrap_or_default();
            (exe, ver, runtime_dir.clone())
        } else if is_standalone_runtime_ready(project_root) {
            sync_bridge_js_into_runtime(project_root);
            let ver = staged_runtime_version(project_root).unwrap_or_default();
            (runtime_exe, ver, runtime_dir.clone())
        } else {
            return Err(ENGINE_NOT_INSTALLED_ERR.into());
        };

        let userdata_dir = project_root.join(".userdata");
        let current_path = std::env::var("PATH").unwrap_or_default();
        let merged_path = format!("{};{current_path}", path_extra.display());

        let mut extra_env = vec![
            ("__COMPAT_LAYER".into(), "RunAsInvoker".into()),
            ("PATH".into(), merged_path),
            ("TTL_PARENT_PID".into(), std::process::id().to_string()),
            (
                "TTL_USERDATA_DIR".into(),
                userdata_dir.to_string_lossy().into_owned(),
            ),
        ];
        if !detected_version.is_empty() {
            extra_env.push(("TTL_TIKTOK_VERSION".into(), detected_version));
        }

        Self::spawn(BridgeSpawnConfig {
            program: final_exe,
            args: HEADLESS_ELECTRON_ARGS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            extra_env,
            connect_timeout: Duration::from_secs(15),
        })
    }

    pub fn spawn(cfg: BridgeSpawnConfig) -> Result<Self, String> {
        let token = unique_pipe_token();
        let req_pipe = format!(r"\\.\pipe\ttl_req_{token}");
        let res_pipe = format!(r"\\.\pipe\ttl_res_{token}");

        let mut cmd = Command::new(&cfg.program);
        crate::hide_console_window(&mut cmd);
        cmd.args(&cfg.args)
            .env("TTL_REQ_PIPE", &req_pipe)
            .env("TTL_RES_PIPE", &res_pipe)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        for (k, v) in &cfg.extra_env {
            cmd.env(k, v);
        }

        let mut child = cmd.spawn().map_err(|e| {
            format!(
                "Failed to spawn headless bridge process {}: {e}",
                cfg.program.display()
            )
        })?;
        let child_pid = child.id();

        let deadline = Instant::now() + cfg.connect_timeout;
        let res_file = match open_pipe_with_retry(&res_pipe, false, deadline) {
            Ok(f) => f,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        let req_file = match open_pipe_with_retry(&req_pipe, true, deadline) {
            Ok(f) => f,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };

        let pending: Arc<Mutex<PendingMap>> = Arc::new(Mutex::new(HashMap::new()));
        let events: Arc<Mutex<Vec<(String, Value)>>> = Arc::new(Mutex::new(Vec::new()));
        let connected = Arc::new(AtomicBool::new(true));

        let pending_reader = Arc::clone(&pending);
        let events_reader = Arc::clone(&events);
        let connected_reader = Arc::clone(&connected);

        thread::spawn(move || {
            let reader = BufReader::new(res_file);
            for line_res in reader.lines() {
                let Ok(line) = line_res else {
                    break;
                };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };
                if let Some(evt_name) = val.get("event").and_then(Value::as_str) {
                    let data = val.get("data").cloned().unwrap_or(Value::Null);
                    if let Ok(mut evs) = events_reader.lock() {
                        if evs.len() >= 128 {
                            evs.remove(0);
                        }
                        evs.push((evt_name.to_string(), data));
                    }
                    continue;
                }
                if let Some(id) = val.get("id").and_then(Value::as_u64) {
                    let ok = val.get("ok").and_then(Value::as_bool).unwrap_or(false);
                    let outcome = if ok {
                        Ok(val.get("result").cloned().unwrap_or(Value::Null))
                    } else {
                        let err_msg = val
                            .get("error")
                            .and_then(Value::as_str)
                            .unwrap_or("Unknown RPC error")
                            .to_string();
                        Err(err_msg)
                    };
                    if let Ok(mut map) = pending_reader.lock()
                        && let Some(tx) = map.remove(&id)
                    {
                        let _ = tx.send(outcome);
                    }
                }
            }

            // EOF or broken pipe: mark disconnected and wake all waiting callers immediately
            connected_reader.store(false, Ordering::SeqCst);
            if let Ok(mut map) = pending_reader.lock() {
                for (_, tx) in map.drain() {
                    let _ = tx.send(Err("Bridge process disconnected (EOF)".into()));
                }
            }
        });

        Ok(Self {
            child: Mutex::new(child),
            child_pid,
            req_writer: Mutex::new(req_file),
            pending,
            events,
            connected,
            next_id: AtomicU64::new(1),
        })
    }

    pub fn call(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        if !self.is_connected() {
            return Err("Bridge is not connected".into());
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::sync_channel(1);
        {
            let mut map = self
                .pending
                .lock()
                .map_err(|_| "RPC pending queue mutex poisoned".to_string())?;
            map.insert(id, tx);
        }

        let payload = format!(
            "{}\n",
            serde_json::to_string(&json!({
                "id": id,
                "method": method,
                "params": params,
            }))
            .map_err(|e| format!("RPC serialization failed: {e}"))?
        );

        let write_res = {
            let mut writer = self
                .req_writer
                .lock()
                .map_err(|_| "Pipe writer mutex poisoned".to_string())?;
            writer
                .write_all(payload.as_bytes())
                .and_then(|()| writer.flush())
        };

        if let Err(err) = write_res {
            self.connected.store(false, Ordering::SeqCst);
            if let Ok(mut map) = self.pending.lock() {
                map.remove(&id);
            }
            return Err(format!("Failed to send RPC {method}: {err}"));
        }

        match rx.recv_timeout(timeout) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Ok(mut map) = self.pending.lock() {
                    map.remove(&id);
                }
                Err(format!("RPC {method} timed out after {:?}", timeout))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                self.connected.store(false, Ordering::SeqCst);
                Err(format!("Bridge exited while executing {method}"))
            }
        }
    }

    pub fn drain_events(&self) -> Vec<(String, Value)> {
        self.events
            .lock()
            .map(|mut ev| std::mem::take(&mut *ev))
            .unwrap_or_default()
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }

    pub fn child_pid(&self) -> u32 {
        self.child_pid
    }

    pub fn shutdown(&self) {
        if self.is_connected() {
            let _ = self.call("bridge.shutdown", json!({}), Duration::from_secs(3));
            self.connected.store(false, Ordering::SeqCst);
        }
        let mut kill_cmd = Command::new("taskkill");
        crate::hide_console_window(&mut kill_cmd);
        let _ = kill_cmd
            .args(["/F", "/T", "/PID", &self.child_pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for BridgeClient {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_client_roundtrips_rpc_and_handles_unexpected_child_crash_without_deadlock() {
        let node_script = r#"
          const net = require('node:net');
          let resSock = null;
          const resSrv = net.createServer((s) => { resSock = s; });
          const reqSrv = net.createServer((s) => {
            let buf = '';
            s.setEncoding('utf8');
            s.on('data', (c) => {
              buf += c;
              let i;
              while ((i = buf.indexOf('\n')) >= 0) {
                const msg = JSON.parse(buf.slice(0, i));
                buf = buf.slice(i + 1);
                if (msg.method === 'crash.now') {
                  process.exit(1);
                }
                resSock.write(JSON.stringify({ id: msg.id, ok: true, result: { echo: msg.method }, error: null }) + '\n');
              }
            });
          });
          resSrv.listen(process.env.TTL_RES_PIPE);
          reqSrv.listen(process.env.TTL_REQ_PIPE);
        "#;

        let client = BridgeClient::spawn(BridgeSpawnConfig {
            program: PathBuf::from("node"),
            args: vec!["-e".into(), node_script.into()],
            extra_env: Vec::new(),
            connect_timeout: Duration::from_secs(5),
        })
        .expect("spawn mock bridge");

        assert!(client.is_connected());
        let pong = client
            .call("bridge.ping", json!({}), Duration::from_secs(3))
            .expect("ping ok");
        assert_eq!(pong["echo"], "bridge.ping");

        let crash_res = client.call("crash.now", json!({}), Duration::from_secs(3));
        assert!(crash_res.is_err());
        assert!(!client.is_connected());
    }

    #[test]
    fn headless_electron_args_disable_gpu_cap_v8_and_preserve_software_login() {
        assert!(HEADLESS_ELECTRON_ARGS.contains(&"--disable-gpu"));
        assert!(HEADLESS_ELECTRON_ARGS.contains(&"--disable-gpu-compositing"));
        assert!(HEADLESS_ELECTRON_ARGS.contains(&"--in-process-gpu"));
        assert!(
            HEADLESS_ELECTRON_ARGS
                .iter()
                .any(|a| a.starts_with("--js-flags=--max-old-space-size="))
        );
        // Never disable software rasterizer so on-demand Browser Login still renders if opened.
        assert!(!HEADLESS_ELECTRON_ARGS.contains(&"--disable-software-rasterizer"));
    }

    #[test]
    fn resolves_any_installed_tiktok_version_and_detects_when_restage_is_needed() {
        assert_eq!(parse_semver_tuple("1.41.2"), Some((1, 41, 2)));
        assert_eq!(parse_semver_tuple("v1.42.10-beta.1"), Some((1, 42, 10)));
        assert!(parse_semver_tuple("1.41.10") > parse_semver_tuple("1.41.2"));
        assert!(parse_semver_tuple("1.41.2") > parse_semver_tuple("1.9.9"));

        let root =
            std::env::temp_dir().join(format!("ttl_ver_resolve_test_{}", unique_pipe_token()));
        let v_old = root.join("1.9.9");
        let v_cur = root.join("1.41.2");
        let v_new = root.join("1.42.0");
        for (dir, ver) in [(&v_old, "1.9.9"), (&v_cur, "1.41.2"), (&v_new, "1.42.0")] {
            std::fs::create_dir_all(dir.join("resources").join("app")).unwrap();
            std::fs::write(dir.join("TikTok LIVE Studio.exe"), b"stub").unwrap();
            std::fs::write(
                dir.join("resources").join("app").join("package.json"),
                format!(r#"{{"name":"TikTok LIVE Studio","version":"{ver}"}}"#),
            )
            .unwrap();
        }

        // Without launcher_config.json, picks highest semantic version (1.42.0 > 1.41.2 > 1.9.9)
        assert_eq!(
            resolve_tiktok_version_dir_in_base(&root).as_deref(),
            Some(v_new.as_path())
        );
        assert_eq!(detect_installed_version(&v_new).as_deref(), Some("1.42.0"));

        // With launcher_config.json pointing to cur_path, honors active launcher version
        std::fs::write(
            root.join("launcher_config.json"),
            r#"{"app_name":"TikTok LIVE Studio","cur_path":"1.41.2"}"#,
        )
        .unwrap();
        assert_eq!(
            resolve_tiktok_version_dir_in_base(&root).as_deref(),
            Some(v_cur.as_path())
        );
        // Direct version folder also resolves to itself
        assert_eq!(
            resolve_tiktok_version_dir_in_base(&v_old).as_deref(),
            Some(v_old.as_path())
        );

        // Restage detection triggers when marker missing, non-standalone, or version upgrades
        let proj = root.join("proj");
        let rt_root = proj.join(".runtime");
        let rt_app = rt_root.join("resources").join("app");
        let rt_sdk_lib = rt_app.join("electron").join("sdk").join("lib");
        std::fs::create_dir_all(rt_app.join("proto")).unwrap();
        std::fs::create_dir_all(rt_root.join("data")).unwrap();
        std::fs::create_dir_all(rt_sdk_lib.join("ttlh_module")).unwrap();
        std::fs::create_dir_all(rt_sdk_lib.join("camera")).unwrap();
        std::fs::create_dir_all(rt_sdk_lib.join("MediaSDK_V2").join("RTCSDK_RES")).unwrap();
        std::fs::write(rt_root.join("TikTok LIVE Studio.exe"), b"exe").unwrap();
        std::fs::write(rt_app.join("bridge.js"), b"js").unwrap();
        std::fs::write(rt_app.join("proto").join("mediasdk_proto.json"), b"{}").unwrap();
        std::fs::write(rt_sdk_lib.join("MediaSDK_Server.exe"), b"ms").unwrap();
        assert!(!is_standalone_runtime_ready(&proj));
        std::fs::write(rt_root.join("tt_crash_reporter_dylib.dll"), b"dll").unwrap();
        assert!(is_standalone_runtime_ready(&proj));
        assert!(runtime_needs_restage(&proj, &v_cur));

        std::fs::write(
            rt_root.join(STAGED_SOURCE_MARKER),
            json!({
                "sourceDir": v_cur.to_string_lossy(),
                "version": "1.41.2",
                "standalone": true
            })
            .to_string(),
        )
        .unwrap();
        assert!(!runtime_needs_restage(&proj, &v_cur));
        assert!(runtime_needs_restage(&proj, &v_new));
        // CDN-updated newer standalone runtime must NOT downgrade to an older local OG install
        assert!(!runtime_needs_restage(&proj, &v_old));
        assert_eq!(staged_runtime_version(&proj).as_deref(), Some("1.41.2"));

        let _ = std::fs::remove_dir_all(&root);
    }
}
