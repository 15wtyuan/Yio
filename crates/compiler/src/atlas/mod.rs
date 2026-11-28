pub mod collect;
pub mod pack;
pub mod validate;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AtlasManifest {
    /// 相对 atlas 产物目录的文件名。
    pub pages: Vec<String>,
    pub sprites: BTreeMap<String, SpriteEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpriteEntry {
    pub page: u32,
    /// 归一化纹理坐标，顺序为 [u0, v0, u1, v1]。
    pub uv: [f32; 4],
    /// 原图宽高，单位为像素，也是九宫格切分的基准。
    pub orig: [u32; 2],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_roundtrip() {
        let mut sprites = BTreeMap::new();
        sprites.insert(
            "assets/icons/home.png".to_string(),
            SpriteEntry {
                page: 0,
                uv: [0.012, 0.048, 0.137, 0.170],
                orig: [64, 64],
            },
        );
        let m = AtlasManifest {
            pages: vec!["ui.png".into()],
            sprites,
        };
        let text = serde_json::to_string(&m).unwrap();
        let back: AtlasManifest = serde_json::from_str(&text).unwrap();
        assert_eq!(m, back);
    }
}
