mod manifest;
pub use manifest::{Atlas, Design, Font, Manifest, Package, valid_name};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const CONFIG: &str = ".yio/workspace.json";
const BACKLINK: &str = ".yio/game.json";
pub const MANIFEST: &str = "yio.workspace.json";

#[derive(Serialize, Deserialize)]
struct Connection {
    ui: PathBuf,
    session: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct GameLink {
    game: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct Project {
    pub game: PathBuf,
    pub ui: PathBuf,
    pub session: PathBuf,
}

pub fn relative(target: &Path, base: &Path) -> PathBuf {
    let path = pathdiff::diff_paths(target, base).unwrap_or_else(|| target.to_owned());
    if path.as_os_str().is_empty() {
        ".".into()
    } else {
        path
    }
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn write_file(path: &Path, bytes: &[u8], replace: bool) -> Result<(), String> {
    let write = || -> io::Result<()> {
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("missing parent"))?;
        fs::create_dir_all(parent)?;
        let mut file = NamedTempFile::new_in(parent)?;
        file.write_all(bytes)?;
        if replace {
            file.persist(path)?;
        } else if let Err(e) = file.persist_noclobber(path)
            && (e.error.kind() != io::ErrorKind::AlreadyExists || !path.is_file())
        {
            return Err(e.error);
        }
        Ok(())
    };
    write().map_err(|e| format!("{}: {e}", path.display()))
}

pub fn save_json(path: &Path, value: &impl Serialize, replace: bool) -> Result<(), String> {
    let mut data = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    data.push(b'\n');
    write_file(path, &data, replace)
}

fn canonical(path: &Path) -> Result<PathBuf, String> {
    dunce::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn directory(path: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))?;
    canonical(path)
}

impl Project {
    pub fn locate(start: &Path) -> Result<Self, String> {
        let start = canonical(start)?;
        for dir in start.ancestors() {
            if dir.join("project.godot").is_file() {
                return Self::from_game(dir);
            }
            let link = dir.join(BACKLINK);
            if link.is_file() {
                let game = canonical(&dir.join(read_json::<GameLink>(&link)?.game))?;
                return Self::from_game(&game);
            }
        }
        Err(format!(
            "{}: no Yio game found; run yio init GAME",
            start.display()
        ))
    }

    fn from_game(game: &Path) -> Result<Self, String> {
        if !game.join("project.godot").is_file() {
            return Err(format!("missing {}", game.join("project.godot").display()));
        }
        let path = game.join(CONFIG);
        let config: Connection = if path.is_file() {
            read_json(&path)?
        } else {
            Connection {
                ui: "ui".into(),
                session: ".".into(),
            }
        };
        Ok(Self {
            game: game.to_owned(),
            ui: game.join(config.ui),
            session: game.join(config.session),
        })
    }

    pub fn initialize(
        game: &Path,
        ui: Option<&Path>,
        session: Option<&Path>,
    ) -> Result<Self, String> {
        let game = canonical(game)?;
        let old = Self::from_game(&game)?;
        let _guard = old.lock()?;
        let ui = directory(&ui.map_or(old.ui.clone(), |p| game.join(p)))?;
        let session = directory(&session.map_or(old.session.clone(), |p| game.join(p)))?;
        if game.join(CONFIG).exists()
            && (ui != canonical(&old.ui)? || session != canonical(&old.session)?)
        {
            return Err(format!(
                "{} already points to {} and {}",
                game.join(CONFIG).display(),
                old.ui.display(),
                old.session.display()
            ));
        }
        let project = Self { game, ui, session };
        for dir in [&project.ui, &project.session] {
            if dir == &project.game {
                continue;
            }
            let path = dir.join(BACKLINK);
            if path.is_file()
                && canonical(&dir.join(read_json::<GameLink>(&path)?.game))? != project.game
            {
                return Err(format!(
                    "{} already belongs to another game",
                    path.display()
                ));
            }
        }
        for dir in [&project.ui, &project.session] {
            if dir != &project.game {
                let path = dir.join(BACKLINK);
                save_json(
                    &path,
                    &GameLink {
                        game: relative(&project.game, dir),
                    },
                    false,
                )?;
            }
        }
        save_json(
            &project.game.join(CONFIG),
            &Connection {
                ui: relative(&project.ui, &project.game),
                session: relative(&project.session, &project.game),
            },
            false,
        )?;
        save_json(&project.ui.join(MANIFEST), &Manifest::default(), false)?;
        project.manifest()?;
        Ok(project)
    }

    pub fn lock(&self) -> Result<File, String> {
        let parent = self.game.join(".yio");
        directory(&parent)?;
        let path = parent.join("workspace.lock");
        let file = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        file.lock()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(file)
    }

    pub fn manifest(&self) -> Result<Manifest, String> {
        let path = self.ui.join(MANIFEST);
        if !path.exists() && !self.game.join(CONFIG).exists() {
            return Ok(Manifest::default());
        }
        let result: Manifest = read_json(&path)?;
        result
            .validate()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(result)
    }

    pub fn update(
        &self,
        change: impl FnOnce(&mut Manifest) -> Result<(), String>,
    ) -> Result<Manifest, String> {
        let _guard = self.lock()?;
        let mut manifest = self.manifest()?;
        change(&mut manifest)?;
        manifest.validate()?;
        save_json(&self.ui.join(MANIFEST), &manifest, true)?;
        Ok(manifest)
    }
}
