use std::{fs, path::Path};
use yio_project::{Project, write_file};

include!(concat!(env!("OUT_DIR"), "/managed.rs"));

const PROPS: &[u8] = br#"<Project>
  <PropertyGroup><AllowUnsafeBlocks>true</AllowUnsafeBlocks></PropertyGroup>
  <ItemGroup Condition="'$(GodotTargetPlatform)' != 'android'">
    <None Update="$(MSBuildThisFileDirectory)../bin/*yio_ffi_c.*" CopyToOutputDirectory="PreserveNewest" CopyToPublishDirectory="PreserveNewest" Link="%(Filename)%(Extension)" />
  </ItemGroup>
</Project>
"#;

pub fn sources() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    MANAGED.iter().copied().chain([("dotnet/Yio.props", PROPS)])
}

pub fn configure(project: &Project) -> Result<(), String> {
    let godot = project.game.join("project.godot");
    let config = fs::read_to_string(&godot).map_err(|e| e.to_string())?;
    let mut projects: Vec<_> = project
        .game
        .read_dir()
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|v| v == "csproj"))
        .collect();
    projects.sort();
    let configured = config
        .lines()
        .find_map(|line| line.trim().strip_prefix("project/assembly_name="))
        .map(|name| name.trim().trim_matches('"'));
    let expected = configured.unwrap_or("YioGame");
    if expected.is_empty()
        || Path::new(expected).file_name().and_then(|s| s.to_str()) != Some(expected)
    {
        return Err("invalid Godot project/assembly_name".into());
    }
    let named = project.game.join(expected).with_extension("csproj");
    let csproj = if projects.is_empty() || projects.contains(&named) {
        named
    } else if projects.len() == 1 {
        projects.remove(0)
    } else {
        return Err(
            "set [dotnet] project/assembly_name to the game's .csproj before enabling Yio .NET"
                .into(),
        );
    };
    let default = format!(
        "<Project Sdk=\"Godot.NET.Sdk/{}\">\n  <PropertyGroup>\n    <TargetFramework>net10.0</TargetFramework>\n    <EnableDynamicLoading>true</EnableDynamicLoading>\n  </PropertyGroup>\n</Project>\n",
        include_str!("../../../.godot-version").trim()
    );
    let mut xml = if csproj.exists() {
        fs::read_to_string(&csproj).map_err(|e| e.to_string())?
    } else {
        default
    };
    if !xml.contains("addons/yio/dotnet/Yio.props") {
        let end = xml
            .rfind("</Project>")
            .ok_or_else(|| format!("{} needs a closing Project element", csproj.display()))?;
        xml.insert_str(
            end,
            "  <Import Project=\"addons/yio/dotnet/Yio.props\" />\n",
        );
        write_file(&csproj, xml.as_bytes(), true)?;
    }
    if configured.is_none() {
        let assembly = csproj
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("invalid managed project filename")?;
        let mut config = config;
        let setting = format!("project/assembly_name=\"{assembly}\"\n");
        if let Some(section) = config.find("[dotnet]") {
            config.insert_str(section + 8, &format!("\n{setting}"));
        } else {
            config.push_str(&format!("\n[dotnet]\n{setting}"));
        }
        write_file(&godot, config.as_bytes(), true)?;
    }
    let name = csproj
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("invalid managed project filename")?;
    let solution = include_str!("../templates/game.sln").replace("{ASSEMBLY}", name);
    write_file(&csproj.with_extension("sln"), solution.as_bytes(), false)?;
    Ok(())
}
