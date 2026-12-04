use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn add_sources(root: &Path, directory: &Path, prefix: &str, rows: &mut Vec<String>) {
    for entry in directory.read_dir().expect("binding sources") {
        let path = entry.unwrap().path();
        if path.is_dir() {
            add_sources(root, &path, prefix, rows);
        } else if path
            .extension()
            .is_some_and(|ext| ext == "cs" || ext == "tscn")
        {
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            rows.push(format!(
                "({:?}, include_bytes!({:?})),",
                format!("dotnet/{prefix}/{rel}"),
                path
            ));
        }
    }
}

fn main() {
    let project = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let mut rows = Vec::new();
    for (source, prefix) in [
        ("bindings/dotnet/core", "shared/core"),
        ("hosts/godot/dotnet", "godot"),
    ] {
        let root = project.join(source);
        println!("cargo:rerun-if-changed={}", root.display());
        add_sources(&root, &root, prefix, &mut rows);
    }
    rows.sort();
    let text = format!("const MANAGED: &[(&str,&[u8])] = &[{}];", rows.join("\n"));
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("managed.rs"),
        text,
    )
    .unwrap();
}
