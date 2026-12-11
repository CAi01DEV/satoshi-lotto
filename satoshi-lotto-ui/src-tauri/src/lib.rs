use std::{collections::VecDeque, fs, io::{BufRead, BufReader, Read}, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, thread, time::{Duration, Instant}};
use tauri::{Manager, State, WindowEvent, path::BaseDirectory};
use serde::Serialize;
mod gpu;
use std::os::unix::process::CommandExt;

#[derive(Clone, Serialize)]
struct Line { id: u64, text: String }
#[derive(Default)]
struct Log { seq: u64, lines: VecDeque<Line> }
type SharedLog = Arc<Mutex<Log>>;
fn log_line(log: &SharedLog, text: String) {
    if let Ok(mut l) = log.lock() {
        l.seq += 1;
        let id = l.seq;
        l.lines.push_back(Line { id, text });
        while l.lines.len() > 350 { l.lines.pop_front(); }
    }
}
fn read_pipe<R: Read + Send + 'static>(pipe: R, log: SharedLog, dedup: bool) {
    thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            if dedup && line.trim_start().starts_with('[') {
                if let Ok(mut l) = log.lock() {
                    if l.lines.iter().rev().take(16).any(|x| x.text.trim() == line.trim()) { continue; }
                    l.seq += 1; let id = l.seq;
                    l.lines.push_back(Line {id, text:line});
                    while l.lines.len() > 350 { l.lines.pop_front(); }
                }
            } else { log_line(&log, line); }
        }
    });
}
#[derive(Default)]
struct Session {
    child: Option<Child>, log: SharedLog, started: Option<Instant>, elapsed: u64, generation: u64,
    duty: u8, effective_duty: u8, paused: bool, cooling: bool, auto_resume: bool,
    thermal_stopped: bool, temperature: Option<f64>, last_sample: Option<Instant>,
    gpu: Option<gpu::Control>,
    session_device: Option<String>,
}
impl Session {
    fn seconds(&self) -> u64 { self.started.map(|t| t.elapsed().as_secs()).unwrap_or(self.elapsed) }
    fn refresh(&mut self) {
        let exit = self.child.as_mut().and_then(|c| c.try_wait().ok().flatten());
        if let Some(status) = exit {
            self.elapsed = self.seconds(); self.started = None; self.child = None; self.gpu = None;
            self.effective_duty = 0; self.paused = false; self.cooling = false;
            log_line(&self.log, format!("[APP] Miner exited: {status}"));
        }
    }
    fn set_paused(&mut self, pause: bool) -> Result<(), String> {
        if self.paused == pause { return Ok(()); }
        if let Some(child) = self.child.as_ref() {
            let signal = if pause { libc::SIGSTOP } else { libc::SIGCONT };
            // Signal only the child owned by this session (not a process group).
            if unsafe { libc::kill(child.id() as libc::pid_t, signal) } != 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            self.paused = pause;
        }
        Ok(())
    }
    fn thermal_stop(&mut self, reason: &str) {
        self.thermal_stopped = true;
        if let Err(e) = self.stop(reason) {
            let _ = self.set_paused(true);
            self.effective_duty = 0;
            log_line(&self.log, format!("[APP] Safety stop error: {e}"));
        }
    }
    fn regulate(&mut self) {
        self.refresh();
        if self.child.is_none() { return; }
        if self.thermal_stopped { self.thermal_stop("Thermal safety stop"); return; }
        if let Some(g) = self.gpu.as_mut() {
            match g.tick() {
                Ok(()) => { self.temperature = g.temp; self.cooling = g.cooling; self.effective_duty = if g.cooling {0} else {100}; }
                Err(e) => { self.thermal_stop(&format!("GPU safety stop: {e}")); }
            }
            return;
        }
        if self.last_sample.is_none_or(|t| t.elapsed() >= Duration::from_millis(250)) {
            self.temperature = cpu_temp(); self.last_sample = Some(Instant::now());
        }
        let Some(t) = self.temperature else {
            self.thermal_stop("Temperature sensor unavailable; mining stopped"); return;
        };
        if t >= 85.0 { self.thermal_stop(&format!("Thermal safety stop: {t:.1} C")); return; }
        if t >= 75.0 && !self.cooling {
            self.cooling = true;
            log_line(&self.log, format!("[APP] Cooling pause at {t:.1} C"));
        }
        if self.cooling && self.auto_resume && t <= 65.0 {
            self.cooling = false;
            log_line(&self.log, format!("[APP] Resuming below cooling threshold: {t:.1} C"));
        }
        // Linear cap from 100% at 65 C to 25% just below 75 C.
        let cap = if t <= 65.0 { 100 } else { (100.0 - (t - 65.0) * 7.5).clamp(25.0,100.0) as u8 };
        self.effective_duty = if self.cooling { 0 } else { self.duty.min(cap) };
        let phase = self.started.map(|x| x.elapsed().as_millis() % 1000).unwrap_or(0);
        let pause = self.cooling || phase >= u128::from(self.effective_duty) * 10;
        if let Err(e) = self.set_paused(pause) {
            self.thermal_stop(&format!("Load control failed: {e}"));
        }
    }
    fn stop(&mut self, reason: &str) -> Result<(), String> {
        self.refresh();
        if let Some(c) = self.child.as_mut() {
            if let Err(e) = c.kill() { if c.try_wait().map_err(|e| e.to_string())?.is_none() { return Err(e.to_string()); } }
            c.wait().map_err(|e| e.to_string())?;
            self.elapsed = self.seconds(); self.started = None; self.child = None; self.gpu = None;
            self.effective_duty = 0; self.paused = false; self.cooling = false;
            log_line(&self.log, format!("[APP] {reason}"));
        }
        Ok(())
    }
}
impl Drop for Session { fn drop(&mut self) { let _ = self.stop("Application closed"); } }
type Miner = Mutex<Session>;
fn cores() -> usize { thread::available_parallelism().map(|n| n.get()).unwrap_or(1) }
fn cpu_temp() -> Option<f64> {
    let mut values = Vec::new();
    for entry in fs::read_dir("/sys/class/hwmon").ok()?.flatten() {
        let p = entry.path();
        let name = fs::read_to_string(p.join("name")).unwrap_or_default();
        if !matches!(name.trim(), "k10temp" | "coretemp" | "zenpower") { continue; }
        for i in 1..=16 {
            if let Ok(raw) = fs::read_to_string(p.join(format!("temp{i}_input"))) {
                if let Ok(n) = raw.trim().parse::<f64>() {
                    let t = n / 1000.0;
                    if (1.0..=125.0).contains(&t) { values.push(t); }
                }
            }
        }
    }
    values.into_iter().reduce(f64::max)
}
fn valid_pool(pool: &str) -> bool {
    let Some(rest) = pool.strip_prefix("stratum+tcp://") else { return false; };
    let Some((host, port)) = rest.rsplit_once(':') else { return false; };
    !host.is_empty() && host.len() <= 253 && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') && port.parse::<u16>().is_ok_and(|p| p > 0)
}
#[tauri::command]
fn open_donation_explorer(network: String) -> Result<(), String> {
    let url = match network.as_str() {
        "btc" => "https://mempool.space/address/bc1qy3vr54nqefjj2e5uj8sjmcnsne8hd87n90hus6",
        "eth" => "https://etherscan.io/address/0xbd8a7a1A29CBcFc852d88032e1B1B90dE4fa1193",
        _ => return Err("Unsupported explorer".into()),
    };
    Command::new("xdg-open").arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
        .map(|mut child| { thread::spawn(move || { let _ = child.wait(); }); })
        .map_err(|e| format!("Cannot open explorer: {e}"))
}
#[tauri::command]
fn start_mining(app: tauri::AppHandle, state: State<'_, Miner>, address: String, pool: String, threads: usize, duty: u8, auto_resume: bool, risk_accepted: bool, device: String) -> Result<(), String> {
    if !risk_accepted { return Err("Accept the hardware risk notice before mining.".into()); }
    let address = address.trim();
    if !(26..=90).contains(&address.len()) || !address.bytes().all(|b| b.is_ascii_alphanumeric()) || !(address.starts_with("bc1") || address.starts_with('1') || address.starts_with('3')) {
        return Err("Enter a Bitcoin mainnet public address. Never enter a private key.".into());
    }
    if !valid_pool(&pool) { return Err("Use stratum+tcp://host:port".into()); }
    if threads == 0 || threads > cores().min(2) { return Err("Invalid thread count".into()); }
    if !matches!(duty, 25 | 50 | 100) { return Err("Invalid load mode".into()); }
    if device != "cpu" && device != "gpu" { return Err("Unknown mining device".into()); }
    let use_gpu = device == "gpu";
    if use_gpu && !matches!(duty, 25 | 50) { return Err("Invalid GPU mode".into()); }
    let temp = if use_gpu { gpu::temperatures().map(|(a,b)|a.max(b)) } else { cpu_temp() }.ok_or("Temperature sensor unavailable; mining disabled for safety.")?;
    if use_gpu && temp >= 63.0 { return Err("GPU requires CPU and GPU below 63 C before starting".into()); }
    if use_gpu { gpu::check()?; }
    if temp >= 75.0 { return Err("CPU too hot. Let it cool below 75 C before starting (ideally below 65 C).".into()); }
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.refresh();
    if s.child.is_some() { return Err("Miner is already running".into()); }
    if !use_gpu {
        for name in ["xmrig", "cpuminer", "bfgminer"] {
            let status = Command::new("pgrep").args(["-x", name]).status().map_err(|e| e.to_string())?;
            match status.code() {
                Some(0) => return Err(format!("Another miner is running: {name}")),
                Some(1) => (),
                _ => return Err("Unable to verify other mining processes".into()),
            }
        }
    }
    let mut path = app.path().resolve("miners/cpuminer", BaseDirectory::Resource).map_err(|e| e.to_string())?;
    if cfg!(debug_assertions) && !path.is_file() { path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("miners/cpuminer"); }
    let (mut cmd, gpu_control) = if use_gpu {
        let (cmd, control) = gpu::command(address, &pool, duty)?;
        (cmd, Some(control))
    } else {
        let mut cmd = Command::new(path);
        cmd.args(["-a", "sha256d", "-o", &pool, "-u", address, "-p", "x", "-t", &threads.to_string(), "--no-color", "--no-redirect", "--api-bind=0"]);
        (cmd, None)
    };
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // Linux-only: prevent a miner from surviving an unexpected parent exit.
    let parent = std::process::id() as libc::pid_t;
    unsafe { cmd.pre_exec(move || {
        if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        if libc::getppid() != parent { return Err(std::io::Error::from_raw_os_error(libc::ESRCH)); }
        Ok(())
    }); }
    let mut child = cmd.spawn().map_err(|e| format!("Cannot launch miner: {e}"))?;
    s.log = Arc::new(Mutex::new(Log::default()));
    s.generation += 1; s.elapsed = 0; s.started = Some(Instant::now());
    log_line(&s.log, format!("[APP] Starting SHA-256d | {pool} | {}", if use_gpu { format!("GPU {}", if duty==25 {"ECO"} else {"BALANCED"}) } else { format!("CPU {} | {threads} threads", match duty {25 => "ECO", 50 => "BALANCED", _ => "PERFORMANCE"}) }));
    if let Some(pipe) = child.stdout.take() { read_pipe(pipe, s.log.clone(), use_gpu); }
    if let Some(pipe) = child.stderr.take() { read_pipe(pipe, s.log.clone(), use_gpu); }
    s.child = Some(child); s.gpu = gpu_control; s.session_device = Some(device);
    s.duty = duty; s.effective_duty = duty; s.auto_resume = auto_resume;
    s.paused = false; s.cooling = false; s.thermal_stopped = false;
    s.temperature = Some(temp); s.last_sample = None;
    s.regulate();
    Ok(())
}
#[tauri::command]
fn stop_mining(state: State<'_, Miner>) -> Result<(), String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.stop("Mining stopped by user")?; s.thermal_stopped = false; Ok(())
}
#[derive(Serialize)]
struct Snapshot { running: bool, generation: u64, elapsed: u64, threads: usize, temperature: Option<f64>, lines: Vec<Line>, cooling: bool, thermal_stopped: bool, effective_duty: u8, gpu_available: bool, gpu_temperature: Option<f64>, cpu_temperature: Option<f64>, session_duty: u8, gpu_stats: Option<serde_json::Value>, session_device: Option<String> }
#[tauri::command]
fn miner_status(state: State<'_, Miner>) -> Result<Snapshot, String> {
    let mut s = state.lock().map_err(|e| e.to_string())?; s.refresh();
    let lines = s.log.lock().map_err(|e| e.to_string())?.lines.iter().cloned().collect();
    Ok(Snapshot { running: s.child.is_some(), generation: s.generation, elapsed: s.seconds(), threads: cores(), temperature: if s.child.is_some() { s.temperature } else { cpu_temp() }, lines, cooling: s.cooling, thermal_stopped: s.thermal_stopped, effective_duty: s.effective_duty, gpu_available: gpu::available(), gpu_temperature: gpu::temperatures().map(|(_,b)|b), cpu_temperature: cpu_temp(), session_duty: s.duty, gpu_stats: if s.child.is_some() { s.gpu.as_ref().and_then(|g|g.stats.clone()) } else { None }, session_device: s.session_device.clone() })
}
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default().manage(Miner::default())
        .setup(|app| {
            if let (Ok(dir),Ok(cache))=(app.path().resolve("miners/bfgminer", BaseDirectory::Resource),app.path().app_cache_dir()) {
                gpu::configure_installed(dir,cache);
            }
            let handle = app.handle().clone();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_millis(50));
                if let Ok(mut s) = handle.state::<Miner>().lock() { s.regulate(); }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                if let Ok(mut s) = window.state::<Miner>().lock() { let _ = s.stop("Application closed"); }
            }
        })
        .invoke_handler(tauri::generate_handler![start_mining, stop_mining, miner_status, open_donation_explorer])
        .run(tauri::generate_context!()).expect("Error running Satoshi Lotto");
}
