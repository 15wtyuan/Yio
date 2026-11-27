use super::MANUAL;
use std::{
    env, fs,
    io::{self, Write},
    path::Path,
};
use tempfile::{NamedTempFile, tempdir_in};

const ADDON_FILES: &[(&str, &[u8])] = &[
    (
        "stage.gd",
        include_bytes!("../../../hosts/godot/addon/stage.gd"),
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
];

pub fn init(game: &Path) -> Result<(), String> {
    let library_name = format!(
        "{}yio_godot{}",
        env::consts::DLL_PREFIX,
        env::consts::DLL_SUFFIX
    );
    let library = env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name(&library_name);
    let binary = fs::read(&library).map_err(|e| {
        format!(
            "{}: {e}; keep the development package together",
            library.display()
        )
    })?;
    let addons = game.join("addons");
    let installed = addons.join("yio");
    let library_path = format!("bin/{library_name}");
    let files = || {
        ADDON_FILES
            .iter()
            .copied()
            .chain([(library_path.as_str(), binary.as_slice())])
    };
    let install = || -> io::Result<()> {
        fs::create_dir_all(&addons)?;
        if !installed.exists() {
            let staging = tempdir_in(&addons)?;
            fs::create_dir(staging.path().join("bin"))?;
            for (name, bytes) in files() {
                fs::write(staging.path().join(name), bytes)?;
            }
            if let Err(e) = fs::rename(staging.path(), &installed)
                && !installed.exists()
            {
                return Err(e);
            }
        }
        for (name, bytes) in files() {
            let path = installed.join(name);
            if fs::read(&path)? != bytes {
                return Err(io::Error::other(format!(
                    "{} differs from this Yio package; check the installed version",
                    path.display()
                )));
            }
        }
        let ui = game.join("ui");
        fs::create_dir_all(&ui)?;
        create_source(
            &ui.join("main.html"),
            include_bytes!("../templates/main.html"),
        )?;
        create_source(&ui.join(".gdignore"), b"")
    };
    install().map_err(|e| format!("{}: {e}", game.display()))
}

fn create_source(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = NamedTempFile::new_in(path.parent().expect("UI source directory"))?;
    file.write_all(bytes)?;
    match file.persist_noclobber(path) {
        Ok(_) => Ok(()),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists && path.is_file() => Ok(()),
        Err(e) => Err(e.error),
    }
}
