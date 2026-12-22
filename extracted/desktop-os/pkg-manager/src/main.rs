use std::collections::{BTreeMap,HashMap,HashSet};
use std::env;
use std::fs::{self,File};
use std::io::{self,Write};
use std::path::{Component,Path,PathBuf};

#[derive(Clone,Debug)] struct FileEntry { path:String, sha256:String, source:String }
#[derive(Clone,Debug)] struct Manifest { name:String, version:String, depends:Vec<String>, files:Vec<FileEntry>, description:String }
#[derive(Clone,Debug)] struct Installed { version:String, files:Vec<String>, depends:Vec<String> }
fn valid_name(s:&str)->bool{!s.is_empty()&&s.chars().all(|c|c.is_ascii_alphanumeric()||c=='-'||c=='_'||c=='.')}
fn safe_relative(s:&str)->Result<PathBuf,String>{let p=Path::new(s);if p.as_os_str().is_empty()||p.is_absolute()||p.components().any(|c|!matches!(c,Component::Normal(_))){return Err(format!("unsafe relative path: {s}"))}Ok(p.to_path_buf())}
fn parse_manifest(path:&Path)->Result<Manifest,String>{let raw=fs::read_to_string(path).map_err(|e|format!("{}: {e}",path.display()))?;let mut name=None;let mut version=None;let mut depends=Vec::new();let mut files=Vec::new();let mut description=String::new();for (n,line) in raw.lines().enumerate(){let line=line.trim();if line.is_empty()||line.starts_with('#'){continue}let(k,v)=line.split_once('=').ok_or_else(||format!("{}:{}: expected key=value",path.display(),n+1))?;match k.trim(){"name"=>name=Some(v.trim().to_owned()),"version"=>version=Some(v.trim().to_owned()),"depends"=>depends=v.split(',').map(str::trim).filter(|s|!s.is_empty()).map(str::to_owned).collect(),"description"=>description=v.trim().to_owned(),"file"=>{let p:Vec<&str>=v.split('|').collect();if p.len()!=3{return Err(format!("{}:{}: file must be path|sha256|source",path.display(),n+1))}safe_relative(p[0])?;safe_relative(p[2])?;if p[1].len()!=64||!p[1].bytes().all(|b|b.is_ascii_hexdigit()){return Err(format!("{}:{}: invalid SHA-256",path.display(),n+1))}files.push(FileEntry{path:p[0].into(),sha256:p[1].to_ascii_lowercase(),source:p[2].into()});},_=>return Err(format!("{}:{}: unknown field {}",path.display(),n+1,k.trim()))}}
 let name=name.ok_or("manifest missing name")?;if !valid_name(&name){return Err(format!("invalid package name {name}"))}let version=version.ok_or_else(||format!("{name}: manifest missing version"))?;for d in &depends{if !valid_name(d){return Err(format!("{name}: invalid dependency {d}"))}}let mut seen=HashSet::new();for f in &files{if !seen.insert(f.path.clone()){return Err(format!("{name}: duplicate file path {}",f.path))}}Ok(Manifest{name,version,depends,files,description})}

// Compact, dependency-free SHA-256 implementation.
fn sha256(data:&[u8])->[u8;32]{const K:[u32;64]=[0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];let bit=(data.len()as u64)*8;let mut msg=data.to_vec();msg.push(0x80);while msg.len()%64!=56{msg.push(0)}msg.extend_from_slice(&bit.to_be_bytes());let mut h=[0x6a09e667u32,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];for chunk in msg.chunks_exact(64){let mut w=[0u32;64];for i in 0..16{w[i]=u32::from_be_bytes(chunk[i*4..i*4+4].try_into().unwrap_or([0;4]));}for i in 16..64{let a=w[i-15].rotate_right(7)^w[i-15].rotate_right(18)^(w[i-15]>>3);let b=w[i-2].rotate_right(17)^w[i-2].rotate_right(19)^(w[i-2]>>10);w[i]=w[i-16].wrapping_add(a).wrapping_add(w[i-7]).wrapping_add(b);}let(mut a,mut b,mut c,mut d,mut e,mut f,mut g,mut hh)=(h[0],h[1],h[2],h[3],h[4],h[5],h[6],h[7]);for i in 0..64{let s1=e.rotate_right(6)^e.rotate_right(11)^e.rotate_right(25);let ch=(e&f)^(!e&g);let t1=hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);let s0=a.rotate_right(2)^a.rotate_right(13)^a.rotate_right(22);let maj=(a&b)^(a&c)^(b&c);let t2=s0.wrapping_add(maj);hh=g;g=f;f=e;e=d.wrapping_add(t1);d=c;c=b;b=a;a=t1.wrapping_add(t2);}for(i,v)in[a,b,c,d,e,f,g,hh].iter().enumerate(){h[i]=h[i].wrapping_add(*v);}}let mut out=[0u8;32];for(i,v)in h.iter().enumerate(){out[i*4..i*4+4].copy_from_slice(&v.to_be_bytes());}out}
fn hex(bytes:&[u8])->String{bytes.iter().map(|b|format!("{b:02x}")).collect()}
fn read_installed(path:&Path)->Result<BTreeMap<String,Installed>,String>{let mut out=BTreeMap::new();if !path.exists(){return Ok(out)}let raw=fs::read_to_string(path).map_err(|e|e.to_string())?;for line in raw.lines(){let p:Vec<&str>=line.split('\t').collect();if p.len()<3{continue}out.insert(p[0].into(),Installed{version:p[1].into(),files:p[2].split(',').filter(|s|!s.is_empty()).map(str::to_owned).collect(),depends:p.get(3).map(|s|s.split(',').filter(|x|!x.is_empty()).map(str::to_owned).collect()).unwrap_or_default()});}Ok(out)}
fn write_state(path:&Path,state:&BTreeMap<String,Installed>)->io::Result<()>{if let Some(p)=path.parent(){fs::create_dir_all(p)?}let tmp=path.with_extension("tmp");{let mut f=File::create(&tmp)?;for(n,v)in state{writeln!(f,"{}\t{}\t{}\t{}",n,v.version,v.files.join(","),v.depends.join(","))?;}f.sync_all()?;}fs::rename(tmp,path)}
fn parse_repository_index(path:&Path)->Result<BTreeMap<String,String>,String>{let mut index=BTreeMap::new();if !path.exists(){return Ok(index)}let raw=fs::read_to_string(path).map_err(|e|e.to_string())?;for (line_no,line) in raw.lines().enumerate(){let p:Vec<&str>=line.split('\t').collect();if p.len()!=2||!valid_name(p[0])||p[1].trim().is_empty(){return Err(format!("{}:{}: invalid repository index entry",path.display(),line_no+1))}if index.insert(p[0].to_owned(),p[1].to_owned()).is_some(){return Err(format!("{}:{}: duplicate package {}",path.display(),line_no+1,p[0]))}}Ok(index)}
fn load_repo(repo:&Path,name:&str)->Result<Manifest,String>{if !valid_name(name){return Err(format!("invalid package name: {name}"))}parse_manifest(&repo.join(name).join("manifest"))}
fn resolve(name:&str,repo:&Path,order:&mut Vec<Manifest>,visiting:&mut Vec<String>,done:&mut HashSet<String>)->Result<(),String>{if done.contains(name){return Ok(())}if visiting.iter().any(|n|n==name){return Err(format!("dependency cycle: {} -> {name}",visiting.join(" -> ")))}visiting.push(name.into());let m=load_repo(repo,name)?;for d in &m.depends{resolve(d,repo,order,visiting,done)?}visiting.pop();done.insert(name.into());order.push(m);Ok(())}
fn ensure_no_symlink(root:&Path,relative:&Path)->Result<(),String>{let root=root.canonicalize().map_err(|e|format!("canonicalize {}: {e}",root.display()))?;let mut current=root;for component in relative.components(){if let Component::Normal(part)=component{current.push(part);if let Ok(meta)=fs::symlink_metadata(&current){if meta.file_type().is_symlink(){return Err(format!("refusing symlink path component {}",current.display()))}}}}Ok(())}
fn copy_verified(src:&Path,dst:&Path,expected:&str)->Result<(),String>{let data=fs::read(src).map_err(|e|format!("read {}: {e}",src.display()))?;let actual=hex(&sha256(&data));if actual!=expected{return Err(format!("SHA-256 mismatch for {}: expected {}, got {}",src.display(),expected,actual))}if let Some(p)=dst.parent(){fs::create_dir_all(p).map_err(|e|e.to_string())?}fs::write(dst,data).map_err(|e|format!("write {}: {e}",dst.display()))}
fn install(name:&str,repo:&Path,root:&Path,state_path:&Path)->Result<(),String>{let mut order=Vec::new();resolve(name,repo,&mut order,&mut Vec::new(),&mut HashSet::new())?;let mut state=read_installed(state_path)?;let mut destinations:HashMap<String,String>=HashMap::new();for m in &order{if state.get(&m.name).map(|x|x.version.as_str())==Some(m.version.as_str()){continue}for f in &m.files{if let Some(previous)=destinations.insert(f.path.clone(),f.sha256.clone()){if previous!=f.sha256{return Err(format!("dependency packages declare conflicting content for {}",f.path))}}}}
 let txn=state_path.parent().unwrap_or(Path::new(".")).join(format!("txn-install-{}",std::process::id()));let stage=txn.join("stage");let backup=txn.join("backup");fs::create_dir_all(&stage).map_err(|e|e.to_string())?;let mut changes:Vec<(PathBuf,Option<PathBuf>)>=Vec::new();let result=(||->Result<(),String>{for m in &order{if state.get(&m.name).map(|x|x.version.as_str())==Some(m.version.as_str()){continue}for file in &m.files{let rel=safe_relative(&file.path)?;let package_dir=repo.join(&m.name).canonicalize().map_err(|e|format!("package directory {}: {e}",m.name))?;let source=package_dir.join(safe_relative(&file.source)?).canonicalize().map_err(|e|format!("package source {}: {e}",file.source))?;if !source.starts_with(&package_dir){return Err(format!("package source escapes repository directory: {}",file.source))}let staged=stage.join(&m.name).join(&rel);copy_verified(&source,&staged,&file.sha256)?;}}
 for m in &order{if state.get(&m.name).map(|x|x.version.as_str())==Some(m.version.as_str()){continue}let mut installed_files=Vec::new();for file in &m.files{let rel=safe_relative(&file.path)?;ensure_no_symlink(root,&rel)?;let target=root.join(&rel);let staged=stage.join(&m.name).join(&rel);if target.exists(){let old=backup.join(&m.name).join(&rel);if let Some(p)=old.parent(){fs::create_dir_all(p).map_err(|e|e.to_string())?}fs::rename(&target,&old).map_err(|e|format!("backup {}: {e}",target.display()))?;changes.push((target.clone(),Some(old)));}else{changes.push((target.clone(),None));}if let Some(p)=target.parent(){fs::create_dir_all(p).map_err(|e|e.to_string())?}fs::rename(&staged,&target).map_err(|e|format!("install {}: {e}",target.display()))?;installed_files.push(file.path.clone());}state.insert(m.name.clone(),Installed{version:m.version.clone(),files:installed_files,depends:m.depends.clone()});}write_state(state_path,&state).map_err(|e|format!("persist state: {e}"))?;Ok(())})();
 if let Err(e)=result{for(target,old)in changes.iter().rev(){let _=fs::remove_file(target);if let Some(old)=old{if let Some(p)=target.parent(){let _=fs::create_dir_all(p);}let _=fs::rename(old,target);}}let _=fs::remove_dir_all(&txn);return Err(e)}let _=fs::remove_dir_all(&txn);println!("installed {name} and dependencies");Ok(())}
fn remove(name:&str,root:&Path,state_path:&Path)->Result<(),String>{let mut state=read_installed(state_path)?;let target=state.get(name).cloned().ok_or_else(||format!("package not installed: {name}"))?;for (owner,installed) in &state{if owner!=name&&installed.depends.iter().any(|d|d==name){return Err(format!("cannot remove {name}: required by {owner}"))}}
 let shared:HashSet<String>=state.iter().filter(|(owner,_)|owner.as_str()!=name).flat_map(|(_,v)|v.files.iter().cloned()).collect();
 let txn=state_path.parent().unwrap_or(Path::new(".")).join(format!("txn-remove-{}",std::process::id()));fs::create_dir_all(&txn).map_err(|e|e.to_string())?;let mut moved:Vec<(PathBuf,PathBuf)>=Vec::new();let result=(||->Result<(),String>{for file in &target.files{if shared.contains(file){continue}let rel=safe_relative(file)?;ensure_no_symlink(root,&rel)?;let source=root.join(&rel);if source.exists(){let backup=txn.join(&rel);if let Some(p)=backup.parent(){fs::create_dir_all(p).map_err(|e|e.to_string())?}fs::rename(&source,&backup).map_err(|e|e.to_string())?;moved.push((source,backup));}}state.remove(name);write_state(state_path,&state).map_err(|e|e.to_string())?;Ok(())})();if let Err(e)=result{for(src,bak)in moved.iter().rev(){if let Some(p)=src.parent(){let _=fs::create_dir_all(p);}let _=fs::rename(bak,src);}let _=fs::remove_dir_all(&txn);return Err(e)}let _=fs::remove_dir_all(&txn);println!("removed {name}; shared files retained");Ok(())}
fn option_value<'a>(args: &'a [String], key: &str, default: &'a str) -> &'a str {
    args.windows(2)
        .find(|window| window[0] == key)
        .map(|window| window[1].as_str())
        .unwrap_or(default)
}

fn usage(){println!("pkg-manager <install|remove|list|update|info> [pkg]\nOptions: --repo DIR (default ./repo), --root DIR (default ./root), --state DIR (default ./var/lib/pkg-manager)");}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|arg| arg == "--help" || arg == "-h") {
        usage();
        return Ok(());
    }

    let repo = PathBuf::from(option_value(&args, "--repo", "./repo"));
    let root = PathBuf::from(option_value(&args, "--root", "./root"));
    let state_dir = PathBuf::from(option_value(&args, "--state", "./var/lib/pkg-manager"));
    fs::create_dir_all(&state_dir)?;
    fs::create_dir_all(&root)?;
    let state_path = state_dir.join("installed.db");
    let command_index = args.iter().position(|arg| !arg.starts_with('-'));
    let command = command_index
        .map(|index| args[index].as_str())
        .unwrap_or("");
    let package = command_index
        .and_then(|index| args.iter().skip(index + 1).find(|arg| !arg.starts_with('-')))
        .map(String::as_str)
        .unwrap_or("");

    match command {
        "install" => install(package, &repo, &root, &state_path).map_err(io::Error::other)?,
        "remove" => remove(package, &root, &state_path).map_err(io::Error::other)?,
        "list" => {
            let state = read_installed(&state_path).map_err(io::Error::other)?;
            if state.is_empty() {
                println!("no packages installed");
            }
            for (name, installed) in state {
                println!("{name}\t{}\t{} files", installed.version, installed.files.len());
            }
        }
        "update" => {
            let mut entries = Vec::new();
            for entry in fs::read_dir(&repo)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    let manifest = entry.path().join("manifest");
                    if manifest.exists() {
                        let package = parse_manifest(&manifest).map_err(io::Error::other)?;
                        entries.push(format!("{}\t{}", package.name, package.version));
                    }
                }
            }
            entries.sort();
            let index = state_dir.join("repository.index");
            let temporary = index.with_extension("tmp");
            fs::write(&temporary, entries.join("\n"))?;
            fs::rename(temporary, &index)?;
            let parsed = parse_repository_index(&index).map_err(io::Error::other)?;
            println!("repository index refreshed ({} packages)", parsed.len());
        }
        "info" => {
            let package_info = load_repo(&repo, package).map_err(io::Error::other)?;
            println!(
                "{} {}\n{}\nDependencies: {}\nFiles: {}",
                package_info.name,
                package_info.version,
                package_info.description,
                package_info.depends.join(", "),
                package_info.files.len()
            );
            for file in package_info.files {
                println!("  {}  sha256:{}", file.path, file.sha256);
            }
        }
        _ => {
            usage();
            return Err(format!("unknown command: {command}").into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sha256_known_vector() {
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    #[test]
    fn rejects_parent_traversal() {
        assert!(safe_relative("../outside").is_err());
        assert!(safe_relative("safe/file.txt").is_ok());
    }
}
