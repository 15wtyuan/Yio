mod css;
mod html;
mod install;

use std::{env, fs, io::Write, path::Path, process::ExitCode};
use tempfile::NamedTempFile;

const MANUAL: &str = include_str!("../templates/使用说明.md");
const PREVIEW_STYLE: &str = include_str!("../templates/preview.css");

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("yio: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let command = args.first().and_then(|arg| arg.to_str()).unwrap_or("help");
    if matches!(command, "help" | "--help" | "-h") {
        println!("{MANUAL}");
        return Ok(());
    }
    if matches!(command, "version" | "--version") {
        println!("yio {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if !matches!(command, "init" | "build" | "check" | "preview")
        || !(2..=if command == "init" { 2 } else { 3 }).contains(&args.len())
    {
        return Err("usage: yio init GAME | yio check|preview|build GAME [PAGE]".into());
    }
    let game = std::path::absolute(&args[1]).map_err(|e| format!("{:?}: {e}", args[1]))?;
    if !game.join("project.godot").is_file() {
        return Err(format!("missing {}", game.join("project.godot").display()));
    }
    if command == "init" {
        install::init(&game)?;
        println!("{}", game.join("addons/yio").display());
        return Ok(());
    }
    let page = match args.get(2) {
        Some(arg) => arg.to_str().ok_or("page name must be ASCII")?,
        None => "main",
    };
    if page.is_empty()
        || !page
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err("page name may contain ASCII letters, digits, '-' and '_'".into());
    }
    let input = game.join("ui").join(format!("{page}.html"));
    let source = fs::read_to_string(&input).map_err(|e| format!("{}: {e}", input.display()))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(&source);
    let document = html::compile(source).map_err(|e| format!("{}: {e}", input.display()))?;
    let path = match command {
        "check" => input,
        "build" => {
            let bytes = serde_json::to_vec(&document.page).map_err(|e| e.to_string())?;
            let path = game.join("yio").join(format!("{page}.json"));
            publish(&path, &bytes)?;
            path
        }
        "preview" => {
            let path = game.join(".yio-preview").join(format!("{page}.html"));
            let mut head = format!("\n<style>{PREVIEW_STYLE}</style>\n");
            if game.join("ui").join(format!("{page}.preview.js")).is_file() {
                head.push_str(&format!(
                    "<script defer src=\"../ui/{page}.preview.js\"></script>\n"
                ));
            }
            let mut preview = source.to_owned();
            preview.insert_str(document.head_end, &head);
            publish(&path, preview.as_bytes())?;
            path
        }
        _ => unreachable!(),
    };
    println!("{}", path.display());
    Ok(())
}

fn publish(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let write = || -> std::io::Result<()> {
        let parent = path.parent().expect("a game-relative file");
        fs::create_dir_all(parent)?;
        let mut temp = NamedTempFile::new_in(parent)?;
        temp.write_all(bytes)?;
        temp.persist(path)?;
        Ok(())
    };
    write().map_err(|e| format!("{}: {e}", path.display()))
}
