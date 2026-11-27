use crate::Failure;
use clap::Args;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::PathBuf, process::Command};
use yio_project::{Project, read_json, valid_name, write_file};

#[derive(Args)]
pub struct Options {
    #[arg(long)]
    godot: Option<PathBuf>,
    #[arg(long, default_value = "main/main")]
    page: String,
    #[arg(long)]
    scene: Option<String>,
    #[arg(long)]
    click: Option<String>,
    #[arg(long="expect",value_parser=parse_pair)]
    expect: Vec<(String, String)>,
    #[arg(long)]
    out: PathBuf,
    #[arg(long)]
    render: bool,
    #[arg(long)]
    size: Option<String>,
    #[arg(long)]
    browser_report: Option<PathBuf>,
}

fn parse_pair(v: &str) -> Result<(String, String), String> {
    v.split_once('=')
        .filter(|(k, _)| !k.is_empty())
        .map(|(k, v)| (k.into(), v.into()))
        .ok_or_else(|| "expected key=value".into())
}

pub fn run(project: &Project, options: Options) -> Result<Value, Failure> {
    let (package, page) = options
        .page
        .split_once('/')
        .unwrap_or(("main", &options.page));
    if !valid_name(package) || !valid_name(page) {
        return Err("expected [package/]page".into());
    }
    if !project
        .game
        .join("addons/yio/dotnet/godot/inspect.tscn")
        .is_file()
    {
        return Err("enable the probe with yio init --dotnet and dotnet build in the game".into());
    }
    let out = std::path::absolute(&options.out).map_err(|e| e.to_string())?;
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let work = tempfile::tempdir_in(&out).map_err(|e| e.to_string())?;
    let input = work.path().join("request.json");
    let expected: BTreeMap<_, _> = options.expect.into_iter().collect();
    let request = json!({"package":package,"page":page,"output":work.path(),"click":options.click,"expect":expected,"render":options.render});
    write_file(&input, &serde_json::to_vec(&request).unwrap(), true)?;
    let engine = options
        .godot
        .or_else(|| std::env::var_os("GODOT_MONO_BIN").map(PathBuf::from))
        .unwrap_or_else(|| "godot".into());
    let mut command = Command::new(&engine);
    if options.render {
        command.args(["--rendering-method", "gl_compatibility"]);
    } else {
        command.arg("--headless");
    }
    if let Some(size) = options.size {
        command.args(["--resolution", &size]);
    }
    let scene = options
        .scene
        .as_deref()
        .unwrap_or("res://addons/yio/dotnet/godot/inspect.tscn");
    let result = command
        .arg("--path")
        .arg(&project.game)
        .arg("--log-file")
        .arg(work.path().join("godot.log"))
        .args(["--quit-after", "450", scene, "--", "--yio-inspect"])
        .arg(&input)
        .output()
        .map_err(|e| format!("launch {}: {e}", engine.display()))?;
    let mut report=read_json::<Value>(&work.path().join("godot.json")).unwrap_or_else(|_|json!({"ok":false,"mode":if options.render{"rendered"}else{"headless"},
        "issues":[{"layer":"host","message":format!("Godot did not produce a report. Rebuild the game C# project and inspect godot.log. {}",String::from_utf8_lossy(&result.stderr))}]}));
    if let Some(browser) = options.browser_report {
        let reference: Value = read_json(&browser)?;
        compare_layout(&mut report, &reference)?;
    }
    if !result.status.success() {
        report["ok"] = json!(false);
    }
    for name in ["godot.log", "godot.png"] {
        let file = work.path().join(name);
        if file.is_file() {
            write_file(
                &out.join(name),
                &fs::read(file).map_err(|e| e.to_string())?,
                true,
            )?;
        }
    }
    let path = out.join("godot.json");
    write_file(&path, &serde_json::to_vec_pretty(&report).unwrap(), true)?;
    if report["ok"] != true {
        return Err(Failure {
            code: 1,
            message: format!("{}: {}", path.display(), report["issues"]),
            diagnostics: vec![],
        });
    }
    Ok(
        json!({"path":path,"mode":report["mode"],"events":report["events"],"readouts":report["readouts"]}),
    )
}

fn compare_layout(game: &mut Value, browser: &Value) -> Result<(), Failure> {
    let elements = browser["elements"]
        .as_object()
        .ok_or("browser report has no elements")?;
    let empty = Vec::new();
    let nodes = game["nodes"].as_array().unwrap_or(&empty);
    let mut issues = Vec::new();
    for (id, element) in elements {
        let actual = &game["geometry"][id];
        if actual.is_null() {
            issues.push(
                json!({"layer":"layout","id":id,"message":"browser ID is absent in the game"}),
            );
            continue;
        }
        for dim in ["x", "y", "w", "h"] {
            if let (Some(a), Some(b)) = (actual[dim].as_f64(), element[dim].as_f64())
                && (a - b).abs() > 2.0
            {
                issues.push(json!({"layer":"layout","id":id,"dimension":dim,"browser":b,"game":a}));
            }
        }
        if let Some(expected) = element["lines"].as_u64()
            && let Some(node) = nodes.iter().find(|n| n["id"] == *id)
        {
            let owner = &node["node_id"];
            let actual = node["text"]["lines"].as_u64().or_else(|| {
                nodes.iter().find_map(|n| {
                    if n["parent"] == *owner {
                        n["text"]["lines"].as_u64()
                    } else {
                        None
                    }
                })
            });
            if actual != Some(expected) {
                issues.push(json!({"layer":"text","id":id,"browser":expected,"game":actual}));
            }
        }
    }
    if !issues.is_empty() {
        game["ok"] = json!(false);
        game["issues"]
            .as_array_mut()
            .ok_or("missing Godot issues list")?
            .extend(issues);
    }
    Ok(())
}
