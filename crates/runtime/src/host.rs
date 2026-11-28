//! 同一资源宿主下的舞台共享包、字体和字形图集。

use crate::asset::Package;
use crate::text::atlas::GlyphAtlas;
use crate::text::layout::FontTable;

#[derive(Default)]
pub struct ResourceHost {
    pub fonts: FontTable,
    pub glyph_atlas: GlyphAtlas,
    pub packages: std::collections::HashMap<String, Package>,
    /// 最近一次 load_package 版本错配时 pkg 声明的格式版本（0=无记录/非版本错）。
    pub last_pkg_load_version: u32,
    pub image_sizes: std::collections::HashMap<String, (u32, u32)>,
    /// 宿主资源可以在场景树外更新。舞台通过代数变化使已有测量缓存失效。
    pub generation: u64,
}

impl ResourceHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_font(
        &mut self,
        family: &str,
        bytes: Vec<u8>,
        default: bool,
    ) -> Result<(), String> {
        self.fonts.register(family, bytes, default)?;
        self.bump_generation();
        Ok(())
    }

    /// 注册表代数 +1（宿主资源构成变化）。实例 tick 前对账。
    pub fn bump_generation(&mut self) {
        self.generation += 1;
    }
}

pub fn load_package_into(
    host: &mut ResourceHost,
    name: &str,
    bytes: &[u8],
) -> Result<(), crate::stage::LoadPkgError> {
    use crate::asset::{PkgError, MAX_VERSION, MIN_VERSION};
    use crate::stage::LoadPkgError;
    let parsed = crate::asset::read_package(bytes).map_err(|e| match e {
        PkgError::TooOld(v) => LoadPkgError::TooOld {
            pkg: v,
            min: MIN_VERSION,
        },
        PkgError::TooNew(v) => LoadPkgError::TooNew {
            pkg: v,
            max: MAX_VERSION,
        },
        other => LoadPkgError::Malformed(other.to_string()),
    });
    match parsed {
        Ok(mut pkg) => {
            pkg.name = name.to_string();
            host.bump_generation();
            host.packages.insert(name.to_string(), pkg);
            host.last_pkg_load_version = 0;
            Ok(())
        }
        Err(e) => {
            host.last_pkg_load_version = match &e {
                LoadPkgError::TooOld { pkg, .. } | LoadPkgError::TooNew { pkg, .. } => *pkg,
                LoadPkgError::Malformed(_) => 0,
            };
            Err(e)
        }
    }
}
