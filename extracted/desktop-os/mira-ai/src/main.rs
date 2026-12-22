//! Optional, free local AI frontend for an already installed Ollama runtime.
use std::{env, io::{self, Write}, process::{Command, Stdio}};
const DEFAULT_MODEL:&str="qwen2.5:0.5b";
fn has_ollama()->bool{Command::new("ollama").arg("--version").output().map(|o|o.status.success()).unwrap_or(false)}
fn main()->Result<(),Box<dyn std::error::Error>>{
 let a=env::args().skip(1).collect::<Vec<_>>(); let cmd=a.first().map(String::as_str).unwrap_or("chat");
 if cmd=="help"||cmd=="--help"{println!("MIRA AI (optional local assistant)\n  mira-ai setup [MODEL]\n  mira-ai chat [MODEL]\nDefault lightweight model: {DEFAULT_MODEL}\nRequires Ollama installed separately. Models are downloaded only after explicit setup.");return Ok(())}
 if !has_ollama(){eprintln!("MIRA AI is optional and is not installed. Ask an administrator to install Ollama separately, then run: mira-ai setup");std::process::exit(2)}
 let model=a.get(1).map(String::as_str).unwrap_or(DEFAULT_MODEL);
 match cmd{"setup"=>{println!("This downloads a free model from the Ollama library. Model downloads may use hundreds of MB of disk and RAM while running.");let mut answer=String::new();print!("Download {model}? [y/N] ");io::stdout().flush()?;io::stdin().read_line(&mut answer)?;if !matches!(answer.trim().to_ascii_lowercase().as_str(),"y"|"yes"){println!("Cancelled; no model downloaded.");return Ok(())}let status=Command::new("ollama").args(["pull",model]).status()?;if !status.success(){return Err("model download failed".into())}println!("Model ready. Run: mira-ai chat {model}");},
 "chat"=>{let status=Command::new("ollama").args(["run",model]).stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).status()?;if !status.success(){return Err("AI session failed".into())}},_=>println!("Unknown command. Try mira-ai help")}
 Ok(())
}
