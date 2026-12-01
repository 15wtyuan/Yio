mod components;
mod css;
mod html;
mod install;
mod managed;
mod preview_comp_style;
mod preview_easing;
mod resources;
mod server;
mod verify;

use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};
use yio_compiler::diag::{BuildFailure, PackDiagnostic};
use yio_project::{Design, Package, Project, relative, valid_name, write_file};

#[derive(Subcommand)]
enum PackageEdit {
    Set {
        name: String,
        #[arg(long, required = true)]
        dir: Vec<PathBuf>,
    },
    Remove {
        name: String,
    },
}

const MANUAL: &str = include_str!("../templates/使用说明.md");
const PREVIEW_STYLE: &str = include_str!("../templates/preview.css");
const SEED: &[u8] = include_bytes!("../templates/main.html");
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser)]
#[command(name="yio", version=VERSION, disable_help_subcommand=true)]
struct Cli {
    #[arg(long, global = true)]
    json: bool,
    #[arg(long, global = true, value_name = "DIRECTORY")]
    root: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    Help,
    Verify(verify::Options),
    Version,
    Init {
        game: Option<PathBuf>,
        #[arg(long)]
        ui: Option<PathBuf>,
        #[arg(long)]
        session: Option<PathBuf>,
        #[arg(long)]
        dotnet: bool,
    },
    Atlas {
        #[command(subcommand)]
        command: resources::AtlasCommand,
    },
    Font {
        #[command(subcommand)]
        command: resources::FontCommand,
    },
    Package {
        #[command(subcommand)]
        command: PackageEdit,
    },
    Scaffold,
    Upgrade,
    New {
        name: String,
    },
    List,
    Show {
        package: String,
    },
    Design {
        #[arg(requires = "height")]
        width: Option<f32>,
        #[arg(requires = "width")]
        height: Option<f32>,
        mode: Option<String>,
    },
    Check {
        #[arg(num_args=0..=2)]
        args: Vec<PathBuf>,
    },
    Build {
        #[arg(num_args=0..=2)]
        args: Vec<PathBuf>,
    },
    Preview {
        #[arg(num_args=0..=2)]
        args: Vec<PathBuf>,
        #[arg(long,conflicts_with_all=["stop","worker"])]
        serve: bool,
        #[arg(long, conflicts_with = "worker")]
        stop: bool,
        #[arg(long, hide = true)]
        worker: bool,
        #[arg(long)]
        port: Option<u16>,
        #[arg(long, default_value_t = 14400)]
        idle_timeout: u64,
    },
}

struct Failure {
    code: u8,
    message: String,
    diagnostics: Vec<PackDiagnostic>,
}
impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            code: 2,
            message,
            diagnostics: Vec::new(),
        }
    }
}
impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}
impl From<BuildFailure> for Failure {
    fn from(failure: BuildFailure) -> Self {
        Self {
            code: failure.exit_code,
            message: failure.message,
            diagnostics: failure.diagnostics,
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json_output = cli.json;
    let result = run(cli);
    match result {
        Ok(value) => {
            if json_output {
                println!("{value}");
            } else if let Some(s) = value
                .get("path")
                .or_else(|| value.get("message"))
                .and_then(Value::as_str)
            {
                println!("{s}");
            } else {
                println!("{}", serde_json::to_string_pretty(&value).unwrap());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            if json_output {
                println!(
                    "{}",
                    json!({"ok":false, "error":error.message,"exit":error.code,"diagnostics":error.diagnostics})
                );
            }
            if error.diagnostics.is_empty() {
                eprintln!("yio: {}", error.message);
            } else {
                for d in error.diagnostics {
                    eprintln!("{}", d.render());
                }
            }
            ExitCode::from(error.code)
        }
    }
}

fn run(cli: Cli) -> Result<Value, Failure> {
    let root = cli.root.unwrap_or_else(|| PathBuf::from("."));
    let command = cli.command.unwrap_or(Command::Help);
    match command {
        Command::Help => Ok(json!({"message":MANUAL})),
        Command::Version => {
            let project = Project::locate(&root).ok();
            let host = match project {
                Some(p) => install::version(&p)?.map(|host| host.version),
                None => None,
            };
            Ok(
                json!({"cli":VERSION, "host":host, "page_format":yio_core::PAGE_FORMAT, "message":format!("yio {VERSION}")}),
            )
        }
        Command::Init {
            game,
            ui,
            session,
            dotnet,
        } => {
            let project = Project::initialize(
                game.as_deref().unwrap_or(&root),
                ui.as_deref(),
                session.as_deref(),
            )?;
            install::install(&project, false, dotnet)?;
            install::scaffold(&project)?;
            Ok(
                json!({"path":project.game.join("addons/yio"), "workspace":project, "version":VERSION}),
            )
        }
        Command::Check { args } => page_command("check", root, args),
        Command::Build { args } => page_command("build", root, args),
        Command::Preview {
            args,
            serve,
            stop,
            worker,
            port,
            idle_timeout,
        } => {
            if !serve && !stop && !worker {
                return page_command("preview", root, args);
            }
            if args.len() > 1 {
                return Err("preview server accepts one workspace directory".into());
            }
            let project = Project::locate(args.first().unwrap_or(&root))?;
            if stop {
                return Ok(server::stop(&project)?);
            }
            install::check_version(&project)?;
            if worker {
                Ok(server::worker(&project, port, idle_timeout)?)
            } else {
                Ok(server::start(&project, port, idle_timeout)?)
            }
        }
        _ => {
            let project = Project::locate(&root)?;
            if matches!(command, Command::Upgrade) {
                install::install(&project, true, false)?;
                install::scaffold(&project)?;
                return Ok(json!({"path":project.game.join("addons/yio"), "version":VERSION}));
            }
            install::check_version(&project)?;
            match command {
                Command::Atlas { command } => resources::atlas(&project, command),
                Command::Font { command } => resources::font(&project, command),
                Command::Verify(options) => verify::run(&project, options),
                Command::Scaffold => {
                    install::scaffold(&project)?;
                    Ok(json!({"path":project.session.join(".yio/使用说明.md")}))
                }
                Command::List => {
                    let manifest = project.manifest()?;
                    let mut packages = vec![];
                    for p in &manifest.packages {
                        packages.push(json!({"name":p.name, "pages":p.pages(&project.ui)?.len()}));
                    }
                    Ok(
                        json!({"workspace":project,"packages":packages,"design":manifest.design,"match_mode":manifest.match_mode}),
                    )
                }
                Command::Show { package } => {
                    let manifest = project.manifest()?;
                    let p = manifest.package(&package)?;
                    Ok(json!({"name":p.name,"dirs":p.dirs,"pages":p.pages(&project.ui)?}))
                }
                Command::Package { command } => {
                    project.update(|m| {
                        match command {
                            PackageEdit::Set { name, dir } => {
                                if !valid_name(&name) {
                                    return Err("invalid package name".into());
                                }
                                for path in &dir {
                                    let actual = project
                                        .ui
                                        .join(path)
                                        .canonicalize()
                                        .map_err(|e| e.to_string())?;
                                    if path.is_absolute()
                                        || !actual.is_dir()
                                        || !actual.starts_with(
                                            project.ui.canonicalize().map_err(|e| e.to_string())?,
                                        )
                                    {
                                        return Err(
                                            "package directories must be inside the UI workspace"
                                                .into(),
                                        );
                                    }
                                }
                                if let Some(p) = m.packages.iter_mut().find(|p| p.name == name) {
                                    p.dirs = dir;
                                    p.html.clear();
                                } else {
                                    let mut p = Package::new(&name, &dir[0]);
                                    p.dirs = dir;
                                    m.packages.push(p);
                                }
                            }
                            PackageEdit::Remove { name } => {
                                let at = m
                                    .packages
                                    .iter()
                                    .position(|p| p.name == name)
                                    .ok_or_else(|| format!("unknown package {name}"))?;
                                m.packages.remove(at);
                            }
                        }
                        Ok(())
                    })?;
                    Ok(json!({"updated":true}))
                }
                Command::New { name } => {
                    if !valid_name(&name) {
                        return Err("invalid package name".into());
                    }
                    project.update(|manifest| {
                        if manifest.package(&name).is_ok() {
                            return Err(format!("package '{name}' already exists"));
                        }
                        let p = Package::new(&name, Path::new(&name));
                        let dir = project.ui.join(&name);
                        if dir.is_dir() && !p.pages(&project.ui)?.is_empty() {
                            return Err(format!(
                                "{} already contains pages; add it to the manifest to reuse them",
                                dir.display()
                            ));
                        }
                        write_file(&dir.join("main.html"), SEED, false)?;
                        manifest.packages.push(p);
                        Ok(())
                    })?;
                    Ok(json!({"name":name, "path":project.ui.join(&name).join("main.html")}))
                }
                Command::Design {
                    width,
                    height,
                    mode,
                } => {
                    let m = match (width, height) {
                        (Some(w), Some(h)) => project.update(|m| {
                            m.design = Some(Design { w, h });
                            if mode.is_some() {
                                m.match_mode = mode;
                            }
                            Ok(())
                        })?,
                        _ => project.manifest()?,
                    };
                    Ok(json!({"design":m.design,"match_mode":m.match_mode}))
                }
                _ => unreachable!(),
            }
        }
    }
}

fn page_command(action: &str, root: PathBuf, args: Vec<PathBuf>) -> Result<Value, Failure> {
    let (start, page) = match args.as_slice() {
        [] => (root.as_path(), None),
        [one] if one.is_dir() => (one.as_path(), None),
        [one] => (root.as_path(), Some(one.as_path())),
        [dir, page] => (dir.as_path(), Some(page.as_path())),
        _ => unreachable!(),
    };
    let project = Project::locate(start)?;
    let _guard = if action == "build" {
        Some(project.lock()?)
    } else {
        None
    };
    install::check_version(&project)?;
    if page.is_none() && action != "preview" {
        let bundle = yio_compiler::bundle::analyze(&project)?;
        for diagnostic in &bundle.diagnostics {
            eprintln!("{}", diagnostic.render());
        }
        let path = if action == "build" {
            bundle.publish(&project, |page| match html::compile(&page.src) {
                Ok(legacy) => serde_json::to_value(legacy).map_err(|e| e.to_string()),
                Err(_) => Ok(json!({"format":2,"template":page.name})),
            })?
        } else {
            project.ui.join(yio_project::MANIFEST)
        };
        return Ok(
            json!({"path":path,"catalog":bundle.catalog(),"diagnostics":bundle.diagnostics}),
        );
    }
    let page = page
        .map(|p| p.to_str().ok_or("page name must be ASCII"))
        .transpose()?
        .unwrap_or("main");
    let (pkg, name) = page.split_once('/').unwrap_or(("main", page));
    if !valid_name(pkg) || !valid_name(name) {
        return Err("expected [package/]page with ASCII letters, numbers, '-' or '_'".into());
    }
    let manifest = project.manifest()?;
    let pages = manifest.package(pkg)?.pages(&project.ui)?;
    let source_path = project.ui.join(
        pages
            .get(name)
            .ok_or_else(|| format!("unknown page '{page}' in {}", project.ui.display()))?,
    );
    let source =
        fs::read_to_string(&source_path).map_err(|e| format!("{}: {e}", source_path.display()))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(&source);
    let source_rel = relative(&source_path, &project.ui)
        .to_string_lossy()
        .replace('\\', "/");
    let (registry, mut registry_diagnostics) =
        yio_compiler::expand::scan_component_registry(&project.ui, &manifest.packages)?;
    let mut compiled =
        yio_compiler::compile_page(&project.ui, source, &source_rel, name, &registry)?;
    compiled.diagnostics.append(&mut registry_diagnostics);
    for diagnostic in &compiled.diagnostics {
        eprintln!("{}", diagnostic.render());
    }
    let subdir = if pkg == "main" { "" } else { pkg };
    let path = match action {
        "check" => source_path,
        "build" => {
            let path = project
                .game
                .join("yio")
                .join(subdir)
                .join(format!("{name}.json"));
            let binary = format!("{name}.pkg.bin");
            let mut descriptor = match html::compile(source) {
                Ok(page) => serde_json::to_value(page).map_err(|e| e.to_string())?,
                Err(_) => json!({"format":2}),
            };
            descriptor["binary"] = json!(binary);
            descriptor["template"] = json!(name);
            write_file(&path.with_file_name(binary), &compiled.bytes, true)?;
            write_file(
                &path,
                &serde_json::to_vec(&descriptor).map_err(|e| e.to_string())?,
                true,
            )?;
            path
        }
        "preview" => {
            let dir = project.game.join(".yio-preview").join(subdir);
            let path = dir.join(format!("{name}.html"));
            let source_dir = source_path.parent().ok_or("page has no source directory")?;
            let base = file_reference(source_dir, &dir);
            let style = if html::compile(source).is_ok() {
                PREVIEW_STYLE
            } else {
                include_str!("../templates/fence-preview.css")
            };
            let mut head = format!("\n<base href=\"{base}/\">\n<style>{style}</style>\n");
            let fonts = resources::browser_fonts(&project, source_dir, &manifest.fonts);
            if !fonts.is_empty() {
                head.push_str(&format!("<style>{fonts}</style>"));
            }
            let script = source_path.with_file_name(format!("{name}.preview.js"));
            if script.is_file() {
                head.push_str(&format!(
                    "<script defer src=\"{name}.preview.js\"></script>\n"
                ));
            }
            let (source, component_css, mut body) =
                components::render(source, &source_rel, &project.ui, &registry)?;
            body.push_str("<script>");
            body.push_str(include_str!("../templates/progress.js"));
            body.push_str(include_str!("../templates/preview/lib/controls.js"));
            body.push_str("\nwireControls();</script>");
            head.push_str(&component_css);
            let mut preview =
                html::preview_document(&server::rewrite_style_in_html(&source), &head);
            if !body.is_empty() {
                let end = preview
                    .to_ascii_lowercase()
                    .rfind("</body>")
                    .unwrap_or(preview.len());
                preview.insert_str(end, &body);
            }
            write_file(&path, preview.as_bytes(), true)?;
            path
        }
        _ => unreachable!(),
    };
    Ok(json!({"path":path,"page":name,"package":pkg,"diagnostics":compiled.diagnostics}))
}

fn file_reference(target: &Path, base: &Path) -> String {
    let path = relative(target, base);
    let mut output = String::new();
    if path.is_absolute() {
        output.push_str("file:///");
    }
    for b in path.to_string_lossy().replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            output.push(b as char);
        } else {
            use std::fmt::Write;
            write!(output, "%{b:02X}").unwrap();
        }
    }
    output
}
