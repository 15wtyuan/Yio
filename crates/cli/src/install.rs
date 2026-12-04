use crate::{MANUAL, SEED, VERSION};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use tempfile::tempdir_in;
use yio_project::{Project, read_json, write_file};

const FENCE: &[u8] = include_bytes!("../../../docs/design/fence.md");

// These paths belonged to shipped kits. Games may keep their own files next to them.
const RETIRED_HOST_FILES: &[&str] = &[
    "bin/yio_ffi_c.dll",
    "bin/libyio_ffi_c.so",
    "bin/android/arm64-v8a/libyio_ffi_c.so",
    "bin/android/x86_64/libyio_ffi_c.so",
    "dotnet/shared/core/Boot/YioBootstrapper.cs",
    "dotnet/shared/core/Boot/YioBootstrapper.cs.uid",
    "dotnet/shared/core/FrameBlob.cs",
    "dotnet/shared/core/FrameBlob.cs.uid",
    "dotnet/shared/core/Host/YioBackend.cs",
    "dotnet/shared/core/Host/YioBackend.cs.uid",
    "dotnet/shared/core/Host/YioHost.cs",
    "dotnet/shared/core/Host/YioHost.cs.uid",
    "dotnet/shared/core/Projection/EventBus.cs",
    "dotnet/shared/core/Projection/EventBus.cs.uid",
    "dotnet/shared/core/Projection/EventDemuxer.cs",
    "dotnet/shared/core/Projection/EventDemuxer.cs.uid",
    "dotnet/shared/core/Projection/NodeRegistry.cs",
    "dotnet/shared/core/Projection/NodeRegistry.cs.uid",
    "dotnet/shared/core/Projection/RouteEventCore.cs",
    "dotnet/shared/core/Projection/RouteEventCore.cs.uid",
    "dotnet/shared/core/Render/FontAtlasSync.cs",
    "dotnet/shared/core/Render/FontAtlasSync.cs.uid",
    "dotnet/shared/core/Render/IMirror.cs",
    "dotnet/shared/core/Render/IMirror.cs.uid",
    "dotnet/shared/core/Render/MirrorPool.cs",
    "dotnet/shared/core/Render/MirrorPool.cs.uid",
    "dotnet/shared/core/YioManifests.cs",
    "dotnet/shared/core/YioManifests.cs.uid",
    "dotnet/shared/native/YioAdapt.cs",
    "dotnet/shared/native/YioAdapt.cs.uid",
    "dotnet/shared/native/YioBindings.cs",
    "dotnet/shared/native/YioBindings.cs.uid",
    "dotnet/shared/native/YioKeyEvent.cs",
    "dotnet/shared/native/YioKeyEvent.cs.uid",
    "dotnet/shared/native/YioPointerEvent.cs",
    "dotnet/shared/native/YioPointerEvent.cs.uid",
    "dotnet/shared/native/YioWheelEvent.cs",
    "dotnet/shared/native/YioWheelEvent.cs.uid",
    "dotnet/godot/GodotCanvasShader.cs",
    "dotnet/godot/GodotCanvasShader.cs.uid",
    "dotnet/godot/GodotClipboard.cs",
    "dotnet/godot/GodotClipboard.cs.uid",
    "dotnet/godot/GodotCompositeGroups.cs",
    "dotnet/godot/GodotCompositeGroups.cs.uid",
    "dotnet/godot/GodotInputCollector.cs",
    "dotnet/godot/GodotInputCollector.cs.uid",
    "dotnet/godot/GodotMaterialCache.cs",
    "dotnet/godot/GodotMaterialCache.cs.uid",
    "dotnet/godot/GodotMirrorHost.cs",
    "dotnet/godot/GodotMirrorHost.cs.uid",
    "dotnet/godot/GodotNativeRuntime.cs",
    "dotnet/godot/GodotNativeRuntime.cs.uid",
    "dotnet/godot/GodotSpriteResolver.cs",
    "dotnet/godot/GodotSpriteResolver.cs.uid",
    "dotnet/godot/GodotTextInput.cs",
    "dotnet/godot/GodotTextInput.cs.uid",
    "dotnet/godot/GodotWorld.cs",
    "dotnet/godot/GodotWorld.cs.uid",
    "dotnet/godot/GodotYioBackend.cs",
    "dotnet/godot/GodotYioBackend.cs.uid",
];

const ADDON_FILES: &[(&str, &[u8])] = &[
    (
        "android_editor.gd",
        include_bytes!("../../../hosts/godot/addon/android_editor.gd"),
    ),
    (
        "canvas_transform.gd",
        include_bytes!("../../../hosts/godot/addon/canvas_transform.gd"),
    ),
    (
        "slot_texture.gd",
        include_bytes!("../../../hosts/godot/addon/slot_texture.gd"),
    ),
    (
        "world_bindings.gd",
        include_bytes!("../../../hosts/godot/addon/world_bindings.gd"),
    ),
    (
        "canvas_shader.gd",
        include_bytes!("../../../hosts/godot/addon/canvas_shader.gd"),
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
        "events.gd",
        include_bytes!("../../../hosts/godot/addon/events.gd"),
    ),
    (
        "styles.gd",
        include_bytes!("../../../hosts/godot/addon/styles.gd"),
    ),
    (
        "tween.gd",
        include_bytes!("../../../hosts/godot/addon/tween.gd"),
    ),
    (
        "stage.gd",
        include_bytes!("../../../hosts/godot/addon/stage.gd"),
    ),
    (
        "stage_stack.gd",
        include_bytes!("../../../hosts/godot/addon/stage_stack.gd"),
    ),
    (
        "pointer_input.gd",
        include_bytes!("../../../hosts/godot/addon/pointer_input.gd"),
    ),
    (
        "text_input.gd",
        include_bytes!("../../../hosts/godot/addon/text_input.gd"),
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
        "runtime_groups.gd",
        include_bytes!("../../../hosts/godot/addon/runtime_groups.gd"),
    ),
    (
        "runtime_group.gdshader",
        include_bytes!("../../../hosts/godot/addon/runtime_group.gdshader"),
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

#[derive(serde::Deserialize)]
pub struct HostVersion {
    pub version: String,
    revision: Option<String>,
    page_format: Option<u32>,
}

pub fn version(project: &Project) -> Result<Option<HostVersion>, String> {
    let path = project.game.join("addons/yio/package.json");
    if !path.is_file() {
        return Ok(None);
    }
    read_json(&path).map(Some)
}

fn desktop_library(stem: &str) -> String {
    format!(
        "{}{stem}{}",
        env::consts::DLL_PREFIX,
        env::consts::DLL_SUFFIX
    )
}

pub fn check_version(project: &Project) -> Result<(), String> {
    check_host(project, &Kit::locate()?)
}

fn check_host(project: &Project, kit: &Kit) -> Result<(), String> {
    let Some(installed) = version(project)? else {
        if project.game.join("addons/yio/yio.gdextension").is_file() {
            return Err(
                "missing addons/yio/package.json; run the matching kit's yio upgrade".into(),
            );
        }
        return Ok(());
    };
    if installed.version != VERSION {
        return Err(format!(
            "Yio host {}, CLI {VERSION}; run yio upgrade --root \"{}\"",
            installed.version,
            project.game.display()
        ));
    }
    if let Some(host_revision) = installed.revision
        && let Some(release) = &kit.release
        && let Some(cli_revision) = release["revision"].as_str()
        && host_revision != cli_revision
    {
        return Err(format!(
            "Yio {VERSION} revision mismatch: host {host_revision}, CLI {cli_revision}; run yio upgrade --root \"{}\"",
            project.game.display()
        ));
    }
    if installed.page_format != Some(crate::PAGE_DESCRIPTOR_FORMAT) {
        let host = installed
            .page_format
            .map_or_else(|| "unreported".into(), |format| format.to_string());
        return Err(format!(
            "Yio page_format mismatch: host {host}, CLI {}; close Godot and run yio upgrade --root \"{}\"",
            crate::PAGE_DESCRIPTOR_FORMAT,
            project.game.display()
        ));
    }
    let native = project
        .game
        .join("addons/yio/bin")
        .join(desktop_library("yio_godot"));
    if !native.is_file() {
        return Err(format!(
            "missing {}; close Godot and run the matching kit's yio upgrade --root \"{}\"",
            native.display(),
            project.game.display()
        ));
    }
    Ok(())
}

struct Kit {
    directory: PathBuf,
    release: Option<serde_json::Value>,
}

impl Kit {
    fn locate() -> Result<Self, String> {
        let exe = env::current_exe().map_err(|e| e.to_string())?;
        let directory = exe.parent().ok_or("missing CLI directory")?.to_owned();
        let manifest = directory.join("release.json");
        let release = if manifest.is_file() {
            let release: serde_json::Value = read_json(&manifest)?;
            if release["version"] != VERSION {
                return Err(format!(
                    "{}: kit version {}, CLI {VERSION}; extract the complete matching archive",
                    manifest.display(),
                    release["version"]
                ));
            }
            Some(release)
        } else {
            if directory.join("android").is_dir() {
                return Err(format!(
                    "missing {}; extract the complete development package",
                    manifest.display()
                ));
            }
            None
        };
        let kit = Self { directory, release };
        if kit.release.is_some() {
            kit.read(
                exe.file_name()
                    .and_then(|n| n.to_str())
                    .ok_or("invalid CLI filename")?,
            )?;
        }
        Ok(kit)
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let path = self.directory.join(name);
        let data = fs::read(&path).map_err(|e| {
            format!(
                "{}: {e}; extract the complete matching development package",
                path.display()
            )
        })?;
        if let Some(release) = &self.release
            && release["files"][name] != format!("{:x}", Sha256::digest(&data))
        {
            return Err(format!(
                "{} differs from release.json; extract the complete matching archive and retry",
                path.display()
            ));
        }
        Ok(data)
    }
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
        let kit = Kit::locate()?;
        if !upgrade {
            check_host(project, &kit)?;
        }
        let libname = desktop_library("yio_godot");
        let binary = kit.read(&libname)?;
        let had_managed = installed.join("dotnet/Yio.props").is_file();
        let managed = enable_managed || had_managed;
        let mut metadata = json!({"name":"yio-godot","version":VERSION,"page_format":crate::PAGE_DESCRIPTOR_FORMAT,"godot":include_str!("../../../.godot-version").trim(),"dotnet":managed});
        if let Some(release) = &kit.release {
            metadata["revision"] = release["revision"].clone();
        }
        let meta = serde_json::to_vec_pretty(&metadata).unwrap();
        let libpath = format!("bin/{libname}");
        let mut files: Vec<(&str, &[u8])> = ADDON_FILES.to_vec();
        let plugin =
            include_str!("../../../hosts/godot/addon/plugin.cfg").replace("@VERSION@", VERSION);
        let mut android = Vec::new();
        if kit.release.as_ref().is_some_and(|r| r["android"] == true) {
            for abi in ["arm64-v8a", "x86_64"] {
                let name = format!("android/{abi}/libyio_godot.so");
                android.push((format!("bin/{name}"), kit.read(&name)?));
            }
        }
        files.extend(
            android
                .iter()
                .map(|(path, data)| (path.as_str(), data.as_slice())),
        );
        files.extend([
            ("plugin.cfg", plugin.as_bytes()),
            ("package.json", meta.as_slice()),
            (libpath.as_str(), binary.as_slice()),
        ]);
        if managed {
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
            remove_retired_host_files(staging.path())?;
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

fn remove_retired_host_files(root: &Path) -> Result<(), String> {
    for name in RETIRED_HOST_FILES {
        let retired = root.join(name);
        if retired.is_file() {
            fs::remove_file(&retired).map_err(|e| format!("{}: {e}", retired.display()))?;
        }
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn retired_host_files_cleanup_removes_all_entries_and_preserves_adjacent_game_files() {
        let unique: HashSet<&str> = RETIRED_HOST_FILES.iter().copied().collect();
        assert_eq!(unique.len(), RETIRED_HOST_FILES.len());

        let temp = tempfile::tempdir().unwrap();
        let addon = temp.path();
        for rel in RETIRED_HOST_FILES {
            assert!(
                !rel.starts_with('/') && !rel.contains(".."),
                "invalid retired path {rel}"
            );
            write_file(&addon.join(rel), b"retired", true).unwrap();
        }
        let preserved = [
            ("bin/game_extra.dll", b"game-bin".as_slice()),
            ("dotnet/shared/core/GameCustom.cs", b"game-core".as_slice()),
            ("dotnet/godot/GameHelper.cs", b"game-godot".as_slice()),
            ("game_note.txt", b"keep-me".as_slice()),
        ];
        for (rel, content) in preserved {
            write_file(&addon.join(rel), content, true).unwrap();
        }

        remove_retired_host_files(addon).unwrap();

        for rel in RETIRED_HOST_FILES {
            assert!(
                !addon.join(rel).exists(),
                "retired host file survived: {rel}"
            );
        }
        for (rel, content) in preserved {
            assert_eq!(
                fs::read(addon.join(rel)).unwrap(),
                content,
                "adjacent game file altered: {rel}"
            );
        }
    }
}
