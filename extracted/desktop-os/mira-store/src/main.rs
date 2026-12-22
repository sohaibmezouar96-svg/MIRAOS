//! MIRA Store: a small std-only frontend for Flatpak's signed application remotes.
//! The store indexes real remote metadata; it never fabricates a fixed app count.
use std::{env, fs, io::{self, Write}, path::PathBuf, process::{Command, Stdio}};

const APT_CATALOG: &str = include_str!("../apt-catalog.tsv");

#[derive(Clone, Debug, PartialEq, Eq)]
struct StoreApp {
    source: String,
    id: String,
    name: String,
    category: String,
    summary: String,
    description: String,
    installed: bool,
    recommended: bool,
}

fn clean_field(value: &str) -> String {
    value.chars().map(|ch| if ch == '\t' || ch == '\n' || ch == '\r' { ' ' } else { ch }).collect()
}

fn category_for(id: &str, name: &str, description: &str) -> &'static str {
    let text = format!("{id} {name} {description}").to_lowercase();
    if ["browser", "firefox", "chromium", "web browser"].iter().any(|key| text.contains(key)) {
        "Browsers"
    } else if ["media", "video", "music", "audio", "vlc", "mpv", "spotify"].iter().any(|key| text.contains(key)) {
        "Media"
    } else if ["office", "writer", "spreadsheet", "document", "libreoffice", "onlyoffice"].iter().any(|key| text.contains(key)) {
        "Office"
    } else if ["editor", "ide", "developer", "development", "code", "git"].iter().any(|key| text.contains(key)) {
        "Development"
    } else if ["image", "photo", "graphics", "paint", "gimp", "inkscape"].iter().any(|key| text.contains(key)) {
        "Graphics"
    } else if ["network", "mail", "email", "torrent", "transmission"].iter().any(|key| text.contains(key)) {
        "Network"
    } else if ["system", "disk", "monitor", "utility", "archive", "partition"].iter().any(|key| text.contains(key)) {
        "System"
    } else {
        "Other"
    }
}

fn parse_apt_catalog(data: &str) -> Result<Vec<(String, String, String, String, String)>, String> {
    let mut apps = Vec::new();
    for (line_number, line) in data.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') { continue; }
        let fields: Vec<&str> = line.splitn(5, '\t').collect();
        if fields.len() != 5 || !safe_package(fields[1]) || fields[0].is_empty() || fields[2].is_empty()
            || !matches!(fields[4], "Lite" | "Balanced" | "Full") {
            return Err(format!("APT catalog line {} is invalid", line_number + 1));
        }
        apps.push((fields[0].into(), fields[1].into(), fields[2].into(), fields[3].into(), fields[4].into()));
    }
    Ok(apps)
}

fn safe_package(package: &str) -> bool {
    !package.is_empty() && package.len() <= 128 && package.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'+' | b'.' | b'-')
    })
}

fn profile_rank(profile: &str) -> Option<u8> {
    match profile.to_ascii_lowercase().as_str() {
        "lite" => Some(0),
        "balanced" => Some(1),
        "full" => Some(2),
        _ => None,
    }
}

fn is_recommended(profile: &str, required_profile: &str, cpu_cores: Option<usize>, disk_free_mb: Option<u64>) -> bool {
    let Some((current, required)) = profile_rank(profile).zip(profile_rank(required_profile)) else {
        return false;
    };
    if current < required { return false; }
    match required {
        2 => cpu_cores.map(|cores| cores >= 4).unwrap_or(true)
            && disk_free_mb.map(|space| space >= 20 * 1024).unwrap_or(true),
        1 => cpu_cores.map(|cores| cores >= 2).unwrap_or(true)
            && disk_free_mb.map(|space| space >= 5 * 1024).unwrap_or(true),
        _ => true,
    }
}

fn active_profile() -> (String, String, Option<usize>, Option<u64>) {
    let mut profile_override = env::var("MIRAOS_PROFILE").ok().filter(|profile| profile_rank(profile).is_some());
    if let Ok(result) = Command::new("mira-profile").args(["profile", "--machine"]).output() {
        if result.status.success() {
            let stdout = String::from_utf8_lossy(&result.stdout).into_owned();
            let fields: Vec<&str> = stdout.trim().split('\t').collect();
            if fields.len() >= 2 && profile_rank(fields[0]).is_some() {
                let manual = profile_override.is_some();
                let profile = profile_override.take().unwrap_or_else(|| fields[0].into());
                return (profile, if manual { "manual" } else { fields[1] }.into(),
                    fields.get(3).and_then(|value| value.parse().ok()),
                    fields.get(4).and_then(|value| value.parse().ok()));
            }
        }
    }
    if let Some(profile) = profile_override {
        return (profile, "manual".into(), None, None);
    }
    ("Balanced".into(), "auto".into(), None, None)
}

fn installed_flatpak_ids() -> std::collections::HashSet<String> {
    output("flatpak", &["list", "--user", "--app", "--columns=application"])
        .unwrap_or_default().lines().filter(|id| safe_id(id)).map(str::to_owned).collect()
}

fn installed_apt_ids() -> std::collections::HashSet<String> {
    let Ok(data) = output("dpkg-query", &["-W", "-f=${db:Status-Abbrev}\\t${binary:Package}\\n"]) else {
        return std::collections::HashSet::new();
    };
    data.lines().filter_map(|line| {
        let (status, package) = line.split_once('\t')?;
        (status.starts_with("ii") && safe_package(package)).then(|| package.to_owned())
    }).collect()
}

fn apt_metadata(package: &str) -> Option<(String, String)> {
    let data = output("apt-cache", &["show", "--no-all-versions", package]).ok()?;
    let mut version = String::new();
    let mut summary = String::new();
    let mut description = String::new();
    let mut in_description = false;
    for line in data.lines() {
        if line.is_empty() && (!version.is_empty() || !summary.is_empty()) { break; }
        if let Some(value) = line.strip_prefix("Version: ") { version = value.into(); }
        else if let Some(value) = line.strip_prefix("Description: ") {
            summary = value.into();
            description.push_str(value);
            in_description = true;
        } else if in_description && line.starts_with(' ') {
            description.push('\n');
            description.push_str(line.trim());
        } else if in_description {
            in_description = false;
        }
    }
    (!summary.is_empty()).then(|| (version, description))
}

fn catalog_apps(source_filter: &str) -> Result<Vec<StoreApp>, String> {
    let mut apps = Vec::new();
    let (profile, _, cpu_cores, disk_free_mb) = active_profile();
    if matches!(source_filter, "all" | "flatpak") {
        let installed = installed_flatpak_ids();
        if let Ok(rows) = rows() {
            for (id, name, description, _branch) in rows {
                apps.push(StoreApp {
                    source: "flatpak".into(),
                    category: category_for(&id, &name, &description).into(),
                    summary: description.lines().next().unwrap_or_default().into(),
                    description,
                    installed: installed.contains(&id),
                    recommended: is_recommended(&profile, flatpak_required_profile(&id, &name), cpu_cores, disk_free_mb),
                    id,
                    name,
                });
            }
        }
    }
    if matches!(source_filter, "all" | "apt") {
        let installed = installed_apt_ids();
        for (category, id, name, fallback, required_profile) in parse_apt_catalog(APT_CATALOG)? {
            let (summary, description) = apt_metadata(&id)
                .map(|(_, description)| (description.lines().next().unwrap_or(&fallback).to_owned(), description))
                .unwrap_or_else(|| (fallback.clone(), fallback));
            apps.push(StoreApp {
                source: "apt".into(),
                id: id.clone(),
                name,
                category,
                summary,
                description,
                installed: installed.contains(&id),
                recommended: is_recommended(&profile, &required_profile, cpu_cores, disk_free_mb),
            });
        }
    }
    Ok(apps)
}

fn flatpak_required_profile(id: &str, name: &str) -> &'static str {
    match category_for(id, name, "") {
        "Development" | "System" | "Network" => "Lite",
        "Graphics" => "Full",
        "Browsers" | "Media" | "Office" => "Balanced",
        _ => "Balanced",
    }
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program).args(args).stdin(Stdio::null()).status()
        .map_err(|e| format!("cannot start {program}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{program} exited with {status}")) }
}
fn output(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program).args(args).output().map_err(|e| format!("cannot start {program}: {e}"))?;
    if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()); }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 180 && id.split('.').count() >= 2 &&
    id.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
}
fn index_path() -> PathBuf {
    env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| {
        env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")).unwrap_or_else(|| PathBuf::from("/tmp"))
    }).join("miraos/store/flathub.tsv")
}
fn ensure_remote() -> Result<(), String> {
    let remotes = output("flatpak", &["remotes", "--user"])?;
    if !remotes.lines().any(|l| l.split_whitespace().next() == Some("flathub")) {
        run("flatpak", &["remote-add", "--user", "--if-not-exists", "flathub", "https://dl.flathub.org/repo/flathub.flatpakrepo"])?;
    }
    Ok(())
}
fn sync() -> Result<(), String> {
    ensure_remote()?;
    eprintln!("Refreshing the real Flathub application catalogue...");
    let data = output("flatpak", &["remote-ls", "--user", "--app", "--columns=application,name,description,branch", "flathub"])?;
    let path = index_path();
    if let Some(parent) = path.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    let tmp = path.with_extension("tsv.tmp");
    let mut file = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut count = 0usize;
    for line in data.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 2 || !safe_id(cols[0]) { continue; }
        let clean = |s: &str| s.chars().map(|c| if c == '\t' || c == '\n' || c == '\r' { ' ' } else { c }).collect::<String>();
        writeln!(file, "{}\t{}\t{}\t{}", cols[0], clean(cols[1]), clean(cols.get(2).copied().unwrap_or("")), clean(cols.get(3).copied().unwrap_or("stable"))).map_err(|e| e.to_string())?;
        count += 1;
    }
    file.sync_all().map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    println!("Indexed {count} real applications from Flathub. Catalogue: {}", path.display());
    if count < 1000 { println!("The remote currently returned fewer than 1,000 apps; the store will show all entries actually available rather than inventing listings."); }
    Ok(())
}
fn rows() -> Result<Vec<(String,String,String,String)>, String> {
    let text = fs::read_to_string(index_path()).map_err(|_| "No catalogue yet. Run: mira-store sync".to_string())?;
    Ok(text.lines().filter_map(|l| { let c: Vec<&str> = l.splitn(4, '\t').collect(); if c.len()==4 {Some((c[0].into(),c[1].into(),c[2].into(),c[3].into()))} else {None} }).collect())
}
fn option_value<'a>(args: &'a [String], key: &str) -> Option<&'a str> {
    args.windows(2).find(|window| window[0] == key).map(|window| window[1].as_str())
}

fn first_positional(args: &[String]) -> Option<&str> {
    let mut skip_value = false;
    for arg in args.iter().skip(1) {
        if skip_value { skip_value = false; continue; }
        if arg == "--source" { skip_value = true; continue; }
        if !arg.starts_with('-') { return Some(arg); }
    }
    None
}

fn source_name(value: Option<&str>) -> Result<&'static str, String> {
    match value.unwrap_or("flatpak") {
        "all" => Ok("all"),
        "flatpak" | "flathub" => Ok("flatpak"),
        "apt" => Ok("apt"),
        other => Err(format!("unsupported source: {other}")),
    }
}

fn update_args(id: Option<&str>) -> Result<Vec<&str>, String> {
    let mut args = vec!["update", "--user", "--noninteractive", "-y"];
    if let Some(id) = id {
        if !safe_id(id) { return Err("invalid application ID".into()); }
        args.push(id);
    }
    Ok(args)
}

fn update(source: &str, id: Option<&str>) -> Result<(), String> {
    match source {
        "flatpak" => {
            ensure_remote()?;
            run("flatpak", &update_args(id)?)?;
            println!("Flatpak update completed.");
        }
        "apt" => {
            let packages = match id {
                Some(id) if apt_catalog_contains(id) => vec![id],
                Some(_) => return Err("APT updates are limited to the curated application catalog".into()),
                None => return Err("select an installed APT application to update".into()),
            };
            run("pkexec", &["apt-get", "update"])?;
            let mut args = vec!["apt-get", "install", "--only-upgrade", "-y", "--no-install-recommends", "--"];
            args.extend(packages);
            run("pkexec", &args)?;
            println!("APT application update completed.");
        }
        _ => return Err(format!("unsupported source: {source}")),
    }
    Ok(())
}

fn apt_catalog_contains(id: &str) -> bool {
    parse_apt_catalog(APT_CATALOG).map(|apps| apps.iter().any(|entry| entry.1 == id)).unwrap_or(false)
}

fn catalog_output(source: &str, category: Option<&str>, installed_only: bool, recommended_only: bool) -> Result<Vec<StoreApp>, String> {
    let category = category.filter(|value| !value.eq_ignore_ascii_case("all categories"));
    Ok(catalog_apps(source)?.into_iter().filter(|app| {
        (!installed_only || app.installed)
            && (!recommended_only || app.recommended)
            && category.map(|filter| app.category.eq_ignore_ascii_case(filter)).unwrap_or(true)
    }).collect())
}

fn print_apps(apps: &[StoreApp], machine: bool) {
    if !machine {
        let (profile, mode, _, _) = active_profile();
        println!("Device profile: {profile} ({mode}); recommended apps are marked Yes.");
    }
    for app in apps {
        if machine {
            println!("{}\t{}\t{}\t{}\t{}\t{}\t{}", app.source, app.id, clean_field(&app.name), app.category,
                if app.installed { "yes" } else { "no" }, if app.recommended { "yes" } else { "no" }, clean_field(&app.summary));
        } else {
            println!("{}\t{}\t{}\t{}\t{}\t{}", app.source, app.id, app.name, app.category,
                if app.installed { "Installed" } else { "Available" }, if app.recommended { "Yes" } else { "No" });
        }
    }
}

fn set_profile(mode: &str) -> Result<(), String> {
    if mode != "auto" && profile_rank(mode).is_none() {
        return Err("profile must be auto, lite, balanced, or full".into());
    }
    run("mira-profile", &["set", mode])
}

fn info(source: &str, id: &str) -> Result<(), String> {
    if source == "apt" {
        let app = catalog_apps("apt")?.into_iter().find(|app| app.id == id)
            .ok_or_else(|| format!("APT application not found: {id}"))?;
            println!("{} ({})\nSource: Debian APT\nCategory: {}\nStatus: {}\nAdministrator authorization: required for install/update/remove\nRecommended: {}\n\n{}",
                app.name, app.id, app.category, if app.installed { "Installed" } else { "Available" },
                if app.recommended { "Yes for this profile" } else { "No for this profile" }, app.description);
        return Ok(());
    }
    let item = rows()?.into_iter().find(|item| item.0 == id)
        .ok_or_else(|| "app not found in the synced Flathub catalogue; run mira-store sync".to_string())?;
    let (profile, _, cpu_cores, disk_free_mb) = active_profile();
    let recommended = is_recommended(&profile, flatpak_required_profile(&item.0, &item.1), cpu_cores, disk_free_mb);
    println!("{} ({})\nSource: Flathub (Flatpak)\nCategory: {}\nBranch: {}\nRecommended: {}\n\n{}",
        item.1, item.0, category_for(&item.0, &item.1, &item.2), item.3,
        if recommended { "Yes for this profile" } else { "No for this profile" }, item.2);
    Ok(())
}

fn install(source: &str, id: &str) -> Result<(), String> {
    match source {
        "flatpak" => {
            if !safe_id(id) { return Err("invalid Flatpak application ID".into()); }
            if !rows()?.iter().any(|item| item.0 == id) {
                return Err("app is not in the synced catalogue; run mira-store sync".into());
            }
            ensure_remote()?;
            run("flatpak", &["install", "--user", "--noninteractive", "-y", "flathub", id])?;
            println!("Installed {id} in the user Flatpak installation.");
        }
        "apt" => {
            if !safe_package(id) || !apt_catalog_contains(id) {
                return Err("APT installs are limited to the curated application catalog".into());
            }
            run("pkexec", &["apt-get", "update"])?;
            run("pkexec", &["apt-get", "install", "-y", "--no-install-recommends", "--", id])?;
            println!("Installed {id} from Debian APT.");
        }
        _ => return Err(format!("unsupported source: {source}")),
    }
    Ok(())
}

fn remove(source: &str, id: &str) -> Result<(), String> {
    match source {
        "flatpak" => {
            if !safe_id(id) { return Err("invalid Flatpak application ID".into()); }
            run("flatpak", &["uninstall", "--user", "--noninteractive", "-y", id])?;
            println!("Removed {id}; application data is retained. Use flatpak uninstall --unused to review runtimes.");
        }
        "apt" => {
            if !safe_package(id) || !apt_catalog_contains(id) {
                return Err("APT removals are limited to the curated application catalog".into());
            }
            run("pkexec", &["apt-get", "remove", "-y", "--", id])?;
            println!("Removed {id} from the Debian system.");
        }
        _ => return Err(format!("unsupported source: {source}")),
    }
    Ok(())
}

fn search_query(args: &[String]) -> String {
    let mut terms = Vec::new();
    let mut values = args.iter().skip(1);
    while let Some(arg) = values.next() {
        if arg == "--source" {
            values.next();
        } else if !arg.starts_with('-') {
            terms.push(arg.as_str());
        }
    }
    terms.join(" ").to_lowercase()
}

fn usage() {
    println!("MIRA Store\n  mira-store sync\n  mira-store catalog [--source all|flatpak|apt] [--category NAME] [--recommended-only] [--machine]\n  mira-store categories [--source all|flatpak|apt]\n  mira-store profile [set auto|lite|balanced|full]\n  mira-store search WORDS...\n  mira-store info [--source flatpak|apt] APP_ID\n  mira-store install [--source flatpak|apt] APP_ID\n  mira-store installed [--machine]\n  mira-store update [--source flatpak|apt] [APP_ID]\n  mira-store remove [--source flatpak|apt] APP_ID\n\nLite is <4 GiB RAM; Balanced is 4-8 GiB; Full is >8 GiB. Flathub installs are per-user. APT operations request administrator authorization through PolicyKit.");
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("help");
    let default_source = if matches!(command, "catalog" | "categories" | "search") { "all" } else { "flatpak" };
    let source = source_name(option_value(&args, "--source").or(Some(default_source))).map_err(io::Error::other)?;
    match command {
        "sync" => sync().map_err(io::Error::other)?,
        "catalog" => {
            let apps = catalog_output(source, option_value(&args, "--category"), false,
                args.iter().any(|arg| arg == "--recommended-only")).map_err(io::Error::other)?;
            print_apps(&apps, args.iter().any(|arg| arg == "--machine"));
        }
        "profile" => {
            if args.get(1).map(String::as_str) == Some("set") {
                set_profile(args.get(2).map(String::as_str).ok_or("profile set requires auto|lite|balanced|full")?)
                    .map_err(io::Error::other)?;
            } else {
                let (profile, mode, _, _) = active_profile();
                if args.iter().any(|arg| arg == "--machine") { println!("{profile}\t{mode}"); }
                else { println!("Active profile: {profile} ({mode}). Set manually with: mira-store profile set auto|lite|balanced|full"); }
            }
        }
        "categories" => {
            let apps = catalog_apps(source).map_err(io::Error::other)?;
            let categories: std::collections::BTreeSet<_> = apps.into_iter().map(|app| app.category).collect();
            for category in categories { println!("{category}"); }
        }
        "list" => {
            let machine = args.iter().any(|arg| arg == "--machine");
            let limit = args.windows(2).find(|window| window[0] == "--limit")
                .and_then(|window| window[1].parse::<usize>().ok()).unwrap_or(100);
            let all = rows().map_err(io::Error::other)?;
            for (id, name, description, branch) in all.iter().take(limit) {
                if machine { println!("{id}\t{name}"); }
                else { println!("{id}\t{name}\t{}\t{branch}", category_for(id, name, description)); }
            }
            if !machine { println!("Showing {} of {} indexed Flathub applications.", all.len().min(limit), all.len()); }
        }
        "installed" => {
            let apps = catalog_output("all", None, true, false).map_err(io::Error::other)?;
            print_apps(&apps, args.iter().any(|arg| arg == "--machine"));
        }
        "search" => {
            let query = search_query(&args);
            if query.is_empty() { usage(); return Ok(()); }
            let apps = catalog_apps(source).map_err(io::Error::other)?;
            let matches: Vec<_> = apps.into_iter().filter(|app| {
                format!("{} {} {} {} {}", app.id, app.name, app.category, app.summary, app.description)
                    .to_lowercase().contains(&query)
            }).collect();
            print_apps(&matches, false);
            println!("{} result(s)", matches.len());
        }
        "info" => info(source, first_positional(&args).ok_or("info requires an app ID")?)
            .map_err(io::Error::other)?,
        "install" => install(source, first_positional(&args).ok_or("install requires an app ID")?)
            .map_err(io::Error::other)?,
        "update" | "upgrade" => update(source, first_positional(&args)).map_err(io::Error::other)?,
        "remove" => remove(source, first_positional(&args).ok_or("remove requires an app ID")?)
            .map_err(io::Error::other)?,
        _ => usage(),
    }
    Ok(())
}
#[cfg(test)] mod tests {
    use super::*;

    #[test]
    fn validates_ids() {
        assert!(safe_id("org.mozilla.firefox"));
        assert!(!safe_id("../bad"));
        assert!(!safe_id("single"));
    }

    #[test]
    fn updates_all_or_one_installed_app() {
        assert_eq!(update_args(None).unwrap(), ["update", "--user", "--noninteractive", "-y"]);
        assert_eq!(update_args(Some("org.mozilla.firefox")).unwrap(), [
            "update", "--user", "--noninteractive", "-y", "org.mozilla.firefox"
        ]);
        assert!(update_args(Some("../bad")).is_err());
    }

    #[test]
    fn apt_catalog_has_classified_real_packages() {
        let apps = parse_apt_catalog(APT_CATALOG).expect("valid curated apt catalog");
        assert!(apps.len() >= 20);
        assert!(apps.iter().any(|app| app.1 == "firefox-esr" && app.4 == "Balanced"));
        assert!(apps.iter().any(|app| app.1 == "mpv" && app.4 == "Lite"));
        assert!(apps.iter().any(|app| app.1 == "gimp" && app.4 == "Full"));
    }

    #[test]
    fn recommendations_consider_ram_cpu_and_disk() {
        assert!(is_recommended("Lite", "Lite", Some(1), Some(1024)));
        assert!(!is_recommended("Lite", "Balanced", Some(8), Some(100_000)));
        assert!(is_recommended("Full", "Balanced", Some(2), Some(5_120)));
        assert!(!is_recommended("Full", "Full", Some(2), Some(100_000)));
        assert!(!is_recommended("Full", "Full", Some(8), Some(10_000)));
        assert!(is_recommended("Full", "Full", Some(8), Some(20_480)));
    }
}
