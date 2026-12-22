//! MIRA Browser branded launcher. Firefox ESR supplies the standards-compliant web engine.
use std::{env, fs, path::PathBuf, process::Command};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args=env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|a| a == "--help" || a == "-h") { println!("MIRA Browser\nUsage: mira-browser [URL]\nUses Firefox ESR as the standards-compliant browser engine with a separate MIRA profile."); return Ok(()); }
    let home=env::var_os("HOME").map(PathBuf::from).ok_or("HOME is not set")?;
    let profile=home.join(".local/share/miraos/browser-profile"); fs::create_dir_all(&profile)?;
    let binary=["firefox-esr","firefox"].into_iter().find(|b|Command::new(b).arg("--version").output().map(|o|o.status.success()).unwrap_or(false)).ok_or("Firefox ESR is not installed. Install it with: sudo apt install firefox-esr")?;
    if args.is_empty(){args.push("file:///usr/share/miraos/browser-home.html".into());}
    let mut cmd=Command::new(binary); cmd.arg("--no-remote").arg("--new-instance").arg("--profile").arg(profile);
    for arg in args { if arg.starts_with('-') && !arg.starts_with("--url=") { return Err("unsupported option".into()); } cmd.arg(arg); }
    let status=cmd.status()?; if !status.success(){return Err(format!("browser exited with {status}").into())} Ok(())
}
