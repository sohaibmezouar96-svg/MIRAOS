use std::collections::HashMap;
use std::env;
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::raw::{c_char, c_int};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
mod unix {
    use super::*;
    pub const SIGTERM: c_int = 15;
    pub const SIGINT: c_int = 2;
    pub const SIGCHLD: c_int = 17;
    pub const SIGKILL: c_int = 9;
    pub const WNOHANG: c_int = 1;
    extern "C" {
        pub fn fork() -> c_int;
        pub fn execvp(file: *const c_char, argv: *const *const c_char) -> c_int;
        pub fn chdir(path: *const c_char) -> c_int;
        pub fn setenv(name: *const c_char, value: *const c_char, overwrite: c_int) -> c_int;
        pub fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
        pub fn kill(pid: c_int, sig: c_int) -> c_int;
        pub fn _exit(status: c_int) -> !;
        pub fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
        pub fn getpid() -> c_int;
        pub fn prctl(option: c_int, ...) -> c_int;
    }
}

static STOP: AtomicBool = AtomicBool::new(false);
static CHILD: AtomicBool = AtomicBool::new(false);
extern "C" fn signal_handler(sig: c_int) {
    if sig == unix::SIGCHLD { CHILD.store(true, Ordering::SeqCst); }
    else { STOP.store(true, Ordering::SeqCst); }
}

#[derive(Clone, Debug)]
enum RestartPolicy { Never, Always, OnFailure }
#[derive(Clone, Debug)]
struct Service {
    name: String, command: String, args: Vec<String>, working_dir: PathBuf,
    env: Vec<(String, String)>, restart: RestartPolicy, max_restarts: u32, backoff_ms: u64,
}
#[derive(Debug)]
struct Running { pid: i32, restarts: u32, next_start: Instant, last_status: Option<i32> }

fn parse_services(src: &str) -> Result<Vec<Service>, String> {
    let mut services = Vec::new();
    let mut current: Option<HashMap<String, String>> = None;
    let finish = |map: HashMap<String, String>, services: &mut Vec<Service>| -> Result<(), String> {
        let name = map.get("name").cloned().ok_or("service missing name")?;
        let command = map.get("command").cloned().ok_or_else(|| format!("{name}: missing command"))?;
        let args = map.get("args").map(|s| s.split_whitespace().map(str::to_owned).collect()).unwrap_or_default();
        let working_dir = PathBuf::from(map.get("working_dir").map(String::as_str).unwrap_or("/"));
        let mut vars = Vec::new();
        if let Some(raw) = map.get("env") {
            for pair in raw.split(';').filter(|s| !s.trim().is_empty()) {
                let (k,v) = pair.split_once('=').ok_or_else(|| format!("{name}: invalid env pair {pair}"))?;
                if k.is_empty() || k.contains('=') { return Err(format!("{name}: invalid environment key")); }
                vars.push((k.to_owned(), v.to_owned()));
            }
        }
        let restart = match map.get("restart_policy").map(String::as_str).unwrap_or("on-failure") {
            "never" => RestartPolicy::Never, "always" => RestartPolicy::Always,
            "on-failure" => RestartPolicy::OnFailure, other => return Err(format!("{name}: invalid restart_policy {other}")),
        };
        let max_restarts = map.get("max_restarts").map(|v| v.parse()).transpose().map_err(|_| format!("{name}: invalid max_restarts"))?.unwrap_or(5);
        let backoff_ms = map.get("backoff_ms").map(|v| v.parse()).transpose().map_err(|_| format!("{name}: invalid backoff_ms"))?.unwrap_or(500);
        services.push(Service { name, command, args, working_dir, env: vars, restart, max_restarts, backoff_ms });
        Ok(())
    };
    for (line_no, line) in src.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(old) = current.take() { finish(old, &mut services)?; }
            current = Some(HashMap::from([("name".to_string(), line[1..line.len()-1].trim().to_string())]));
        } else {
            let map = current.as_mut().ok_or_else(|| format!("line {}: property before section", line_no+1))?;
            let (k,v) = line.split_once('=').ok_or_else(|| format!("line {}: expected key=value", line_no+1))?;
            map.insert(k.trim().to_owned(), v.trim().to_owned());
        }
    }
    if let Some(old) = current { finish(old, &mut services)?; }
    let mut names = std::collections::HashSet::new();
    for s in &services { if !names.insert(s.name.clone()) { return Err(format!("duplicate service {}", s.name)); } }
    Ok(services)
}

#[cfg(target_os = "linux")]
fn spawn(s: &Service) -> io::Result<i32> {
    use unix::*;
    let cmd = CString::new(s.command.as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput,"NUL in command"))?;
    let mut strings = Vec::new();
    strings.push(cmd.clone());
    for a in &s.args { strings.push(CString::new(a.as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput,"NUL in argument"))?); }
    let mut argv: Vec<*const c_char> = strings.iter().map(|x| x.as_ptr()).collect(); argv.push(std::ptr::null());
    let cwd = CString::new(s.working_dir.as_os_str().as_encoded_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput,"NUL in working directory"))?;
    let envs: Vec<(CString,CString)> = s.env.iter().map(|(k,v)| Ok((CString::new(k.as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput,"NUL in env key"))?, CString::new(v.as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput,"NUL in env value"))?))).collect::<io::Result<_>>()?;
    let pid = unsafe { fork() };
    if pid < 0 { return Err(io::Error::last_os_error()); }
    if pid == 0 {
        unsafe {
            if chdir(cwd.as_ptr()) != 0 { _exit(126); }
            for (k,v) in &envs { if setenv(k.as_ptr(),v.as_ptr(),1) != 0 { _exit(126); } }
            execvp(cmd.as_ptr(), argv.as_ptr());
            _exit(127);
        }
    }
    Ok(pid)
}

#[cfg(target_os = "linux")]
fn reap(running: &mut HashMap<String, Running>, services: &[Service]) {
    use unix::*;
    loop {
        let mut status = 0;
        let pid = unsafe { waitpid(-1, &mut status, WNOHANG) };
        if pid <= 0 { break; }
        let code = if status & 0x7f == 0 { (status >> 8) & 0xff } else { 128 + (status & 0x7f) };
        if let Some((name, _)) = running.iter().find(|(_, r)| r.pid == pid).map(|(n,r)|(n.clone(),r.pid)) {
            if let Some(r) = running.get_mut(&name) { r.last_status = Some(code); r.pid = 0; if let Some(service)=services.iter().find(|s|s.name==name) { let shift=r.restarts.min(16); let delay=service.backoff_ms.saturating_mul(1u64 << shift); r.next_start=Instant::now()+Duration::from_millis(delay); } }
            println!("core-os: service {name} (pid {pid}) exited with status {code}");
            let _ = services;
        } else { println!("core-os: reaped adopted child pid {pid} status {code}"); }
    }
}

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use unix::*;
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--help") { println!("core-os [--config FILE] [--check-config]\nConfig format: [service-name] then command=, args=, working_dir=, env=K=V;K2=V2, restart_policy=never|always|on-failure, max_restarts=, backoff_ms="); return Ok(()); }
    let config = args.windows(2).find(|w| w[0] == "--config").map(|w| w[1].clone()).unwrap_or_else(|| "core-os.conf".into());
    let services = if PathBuf::from(&config).exists() { parse_services(&fs::read_to_string(&config)?)? } else if args.iter().any(|a| a == "--check-config") { Vec::new() } else { return Err(format!("configuration not found: {config}; use --config FILE").into()); };
    if args.iter().any(|a| a == "--check-config") { println!("core-os: configuration valid ({} services)", services.len()); return Ok(()); }
    unsafe { signal(SIGTERM, signal_handler); signal(SIGINT, signal_handler); signal(SIGCHLD, signal_handler); let _ = prctl(36, 1, 0, 0, 0); }
    println!("core-os: supervisor pid {} starting {} services", unsafe { getpid() }, services.len());
    let mut running: HashMap<String, Running> = HashMap::new();
    for s in &services { running.insert(s.name.clone(), Running { pid: 0, restarts: 0, next_start: Instant::now(), last_status: None }); }
    while !STOP.load(Ordering::SeqCst) {
        if CHILD.swap(false, Ordering::SeqCst) { reap(&mut running, &services); }
        for s in &services {
            let r = running.get_mut(&s.name).expect("registered service");
            if r.pid == 0 && Instant::now() >= r.next_start {
                let should = r.last_status.is_none() || match s.restart { RestartPolicy::Never => false, RestartPolicy::Always => true, RestartPolicy::OnFailure => r.last_status != Some(0) };
                if should && (r.last_status.is_none() || r.restarts < s.max_restarts) {
                    match spawn(s) {
                        Ok(pid) => { r.pid = pid; if r.last_status.is_some() { r.restarts += 1; } println!("core-os: started {} pid {pid}", s.name); }
                        Err(e) => { eprintln!("core-os: failed to start {}: {e}", s.name); r.restarts += 1; }
                    }
                    let shift = r.restarts.min(16); let delay = s.backoff_ms.saturating_mul(1u64 << shift);
                    r.next_start = Instant::now() + Duration::from_millis(delay);
                }
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    println!("core-os: shutdown requested; sending SIGTERM");
    let mut order: Vec<(String,i32)> = running.iter().filter(|(_,r)| r.pid > 0).map(|(n,r)|(n.clone(),r.pid)).collect();
    order.sort_by(|a,b| a.0.cmp(&b.0));
    for (_,pid) in &order { unsafe { kill(*pid,SIGTERM); } }
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && running.values().any(|r| r.pid > 0) { reap(&mut running,&services); thread::sleep(Duration::from_millis(50)); }
    for (_,pid) in &order { if running.values().any(|r| r.pid == *pid) { unsafe { kill(*pid,SIGKILL); } } }
    let hard_deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < hard_deadline && running.values().any(|r| r.pid > 0) { reap(&mut running,&services); thread::sleep(Duration::from_millis(25)); }
    reap(&mut running,&services);
    println!("core-os: shutdown complete");
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn main() { eprintln!("core-os requires Linux"); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_service_restart_and_environment_fields() {
        let input = "[desktop]\ncommand=/bin/true\nargs=--version\nworking_dir=/tmp\nenv=MODE=test;PATH=/usr/bin\nrestart_policy=always\nmax_restarts=3\nbackoff_ms=250\n";
        let services = parse_services(input).expect("valid service config");
        assert_eq!(services.len(), 1);
        assert_eq!(services[0].name, "desktop");
        assert_eq!(services[0].args[0].as_str(), "--version");
        assert_eq!(services[0].env.len(), 2);
        assert_eq!(services[0].max_restarts, 3);
        assert_eq!(services[0].backoff_ms, 250);
        assert_eq!(format!("{:?}", &services[0].restart), "Always");
    }

    #[test]
    fn rejects_duplicate_service_names() {
        let input = "[one]\ncommand=/bin/true\n[one]\ncommand=/bin/true\n";
        assert!(parse_services(input).is_err());
    }
}
