use crate::{MANUAL, SEED, VERSION};
use serde_json::json;
use std::{env, fs, path::Path};
use tempfile::tempdir_in;
use yio_project::{Project, read_json, write_file};

const FENCE: &[u8] = include_bytes!("../../../docs/design/fence.md");

// These paths belonged to shipped kits. Games may keep their own files next to them.
const RETIRED_HOST_FILES: &[&str] = &[
    "dotnet/shared/core/Projection/RouteEventCore.cs",
    "dotnet/shared/core/Projection/RouteEventCore.cs.uid",
];

const ADDON_FILES: &[(&str, &[u8])] = &[
    (
        "plugin.cfg",
        include_bytes!("../../../hosts/godot/addon/plugin.cfg"),
    ),
    (
        "editor_plugin.gd",
        include_bytes!("../../../hosts/godot/addon/editor_plugin.gd"),
    ),
    (
        "exporter.gd",
        include_bytes!("../../../hosts/godot/addon/exporter.gd"),
    ),
    (
        "nodes.gd",
        include_bytes!("../../../hosts/godot/addon/nodes.gd"),
    ),
    (
        "stage.gd",
        include_bytes!("../../../hosts/godot/addon/stage.gd"),
    ),
    (
        "runtime_canvas.gd",
        include_bytes!("../../../hosts/godot/addon/runtime_canvas.gd"),
    ),
    (
        "runtime_canvas.gdshader",
        include_bytes!("../../../hosts/godot/addon/runtime_canvas.gdshader"),
    ),
    (
        "stage.tscn",
        include_bytes!("../../../hosts/godot/addon/stage.tscn"),
    ),
    (
        "yio.gdextension",
        include_bytes!("../../../hosts/godot/addon/yio.gdextension"),
    ),
    ("使用说明.md", MANUAL.as_bytes()),
    ("fence.md", FENCE),
    (
        "assets.gd",
        include_bytes!("../../../hosts/godot/addon/assets.gd"),
    ),
];

pub fn version(project: &Project) -> Result<Option<String>, String> {
    let path = project.game.join("addons/yio/package.json");
    if !path.is_file() {
        return Ok(None);
    }
    let meta: serde_json::Value = read_json(&path)?;
    meta.get("version")
        .and_then(|v| v.as_str())
        .map(|v| Some(v.to_owned()))
        .ok_or_else(|| format!("{}: missing Yio version", path.display()))
}

pub fn check_version(project: &Project) -> Result<(), String> {
    if let Some(installed) = version(project)?
        && installed != VERSION
    {
        return Err(format!(
            "Yio host {installed}, CLI {VERSION}; run yio upgrade --root \"{}\"",
            project.game.display()
        ));
    }
    Ok(())
}

pub fn scaffold(project: &Project) -> Result<(), String> {
    let _guard = project.lock()?;
    write_file(&project.ui.join("main.html"), SEED, false)?;
    if project.ui != project.game {
        write_file(&project.ui.join(".gdignore"), b"", false)?;
    }
    write_file(&project.session.join(".yio/fence.md"), FENCE, true)?;
    write_file(
        &project.session.join(".yio/使用说明.md"),
        MANUAL.as_bytes(),
        true,
    )
}

pub fn install(project: &Project, upgrade: bool, enable_managed: bool) -> Result<(), String> {
    let _guard = project.lock()?;
    let addons = project.game.join("addons");
    let installed = addons.join("yio");
    let state = project.game.join(".yio");
    let backup = state.join("previous-addon");
    let journal = state.join("installing-host");
    let work = || -> Result<(), String> {
        fs::create_dir_all(&addons).map_err(|e| e.to_string())?;
        if backup.is_dir() {
            if !journal.is_file() || !backup.join("yio.gdextension").is_file() {
                return Err(format!("unexpected backup directory {}", backup.display()));
            }
            if installed.join("yio.gdextension").is_file() {
                fs::remove_dir_all(&backup)
            } else {
                fs::rename(&backup, &installed)
            }
            .map_err(|e| e.to_string())?;
        }
        if journal.is_file() {
            fs::remove_file(&journal).map_err(|e| e.to_string())?;
        }
        if installed.exists() && !installed.join("yio.gdextension").is_file() {
            return Err(format!(
                "{} already exists and does not contain the Yio host",
                installed.display()
            ));
        }
        if !upgrade {
            check_version(project)?;
        }
        let libname = format!(
            "{}yio_godot{}",
            env::consts::DLL_PREFIX,
            env::consts::DLL_SUFFIX
        );
        let library = env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name(&libname);
        let binary = fs::read(&library).map_err(|e| {
            format!(
                "{}: {e}; keep the development package together",
                library.display()
            )
        })?;
        let had_managed = installed.join("dotnet/Yio.props").is_file();
        let managed = enable_managed || had_managed;
        let meta = serde_json::to_vec_pretty(&json!({"name":"yio-godot","version":VERSION,"page_format":yio_core::PAGE_FORMAT,"godot":include_str!("../../../.godot-version").trim(),"dotnet":managed})).unwrap();
        let libpath = format!("bin/{libname}");
        let native_name = format!(
            "{}yio_ffi_c{}",
            env::consts::DLL_PREFIX,
            env::consts::DLL_SUFFIX
        );
        let native_path = format!("bin/{native_name}");
        let mut files: Vec<(&str, &[u8])> = ADDON_FILES.to_vec();
        files.extend([
            ("package.json", meta.as_slice()),
            (libpath.as_str(), binary.as_slice()),
        ]);
        let native;
        if managed {
            native = fs::read(library.with_file_name(&native_name))
                .map_err(|e| format!("missing {native_name} in development package: {e}"))?;
            files.push((&native_path, &native));
            for (name, bytes) in crate::managed::sources() {
                files.push((name, bytes));
            }
            crate::managed::configure(project)?;
        }
        enable_exporter(&project.game.join("project.godot"))?;
        if installed.is_dir()
            && !RETIRED_HOST_FILES
                .iter()
                .any(|name| installed.join(name).is_file())
            && files
                .iter()
                .copied()
                .all(|(name, bytes)| fs::read(installed.join(name)).is_ok_and(|b| b == bytes))
        {
            return Ok(());
        }
        if installed.is_dir()
            && !upgrade
            && (!enable_managed || had_managed)
            && installed.join("package.json").exists()
        {
            return Err(
                "installed host files differ from the development package; run yio upgrade".into(),
            );
        }
        let staging = tempdir_in(&state).map_err(|e| e.to_string())?;
        if installed.is_dir() {
            copy_tree(&installed, staging.path())?;
            for name in RETIRED_HOST_FILES {
                let retired = staging.path().join(name);
                if retired.is_file() {
                    fs::remove_file(&retired).map_err(|e| format!("{}: {e}", retired.display()))?;
                }
            }
        }
        for (name, bytes) in files {
            write_file(&staging.path().join(name), bytes, true)?;
        }
        if installed.is_dir() {
            write_file(&journal, VERSION.as_bytes(), false)?;
            fs::rename(&installed, &backup)
                .map_err(|e| format!("close the running game and retry: {e}"))?;
        }
        if let Err(e) = fs::rename(staging.path(), &installed) {
            if backup.is_dir() {
                fs::rename(&backup, &installed)
                    .map_err(|err| format!("{e}; restore failed: {err}"))?;
            }
            return Err(e.to_string());
        }
        if backup.is_dir() {
            fs::remove_dir_all(&backup).map_err(|e| e.to_string())?;
        }
        if journal.is_file() {
            fs::remove_file(&journal).map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    work().map_err(|e| format!("{}: {e}", installed.display()))
}

fn enable_exporter(path: &Path) -> Result<(), String> {
    const PLUGIN: &str = "\"res://addons/yio/plugin.cfg\"";
    let original = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut lines: Vec<_> = original.lines().map(str::to_owned).collect();
    if let Some(section) = lines.iter().position(|s| s.trim() == "[editor_plugins]") {
        let end = lines[section + 1..]
            .iter()
            .position(|s| s.trim_start().starts_with('['))
            .map_or(lines.len(), |i| section + 1 + i);
        if let Some(i) = (section + 1..end).find(|&i| {
            lines[i]
                .split_once('=')
                .is_some_and(|(key, _)| key.trim() == "enabled")
        }) {
            if lines[i].contains(PLUGIN) {
                return Ok(());
            }
            let line = &mut lines[i];
            let close = line
                .rfind(')')
                .ok_or("invalid [editor_plugins] enabled setting in project.godot")?;
            let comma = if line[..close].trim_end().ends_with('(') {
                ""
            } else {
                ", "
            };
            line.insert_str(close, &format!("{comma}{PLUGIN}"));
        } else {
            lines.insert(section + 1, format!("enabled=PackedStringArray({PLUGIN})"));
        }
    } else {
        lines.extend([
            String::new(),
            "[editor_plugins]".into(),
            format!("enabled=PackedStringArray({PLUGIN})"),
        ]);
    }
    let newline = if original.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    write_file(path, (lines.join(newline) + newline).as_bytes(), true)
}

fn copy_tree(source: &Path, target: &Path) -> Result<(), String> {
    for entry in source.read_dir().map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let output = target.join(entry.file_name());
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        if ty.is_dir() {
            fs::create_dir(&output).map_err(|e| e.to_string())?;
            copy_tree(&entry.path(), &output)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), output).map_err(|e| e.to_string())?;
        } else {
            return Err(format!(
                "cannot preserve special file {}",
                entry.path().display()
            ));
        }
    }
    Ok(())
}
