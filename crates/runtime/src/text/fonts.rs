use owned_ttf_parser::{AsFaceRef, OwnedFace};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use ttf_parser::Face;

pub struct Font(OwnedFace);

impl Font {
    pub fn from_path(path: &str) -> Result<Self, String> {
        Self::from_bytes(std::fs::read(path).map_err(|e| e.to_string())?)
    }
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, String> {
        OwnedFace::from_vec(bytes, 0)
            .map(Self)
            .map_err(|e| format!("{e:?}"))
    }
    pub fn face(&self) -> &Face<'_> {
        self.0.as_face_ref()
    }
    fn scale(&self, units: i16, size: f32) -> f32 {
        f32::from(units) / f32::from(self.face().units_per_em()) * size
    }
    pub fn ascent(&self, size: f32) -> f32 {
        self.scale(self.face().ascender(), size)
    }
    pub fn descent(&self, size: f32) -> f32 {
        self.scale(self.face().descender(), size)
    }
    pub fn line_gap(&self, size: f32) -> f32 {
        self.scale(self.face().line_gap(), size)
    }
}

#[derive(Default)]
pub struct MissingGlyphLog {
    reported: HashMap<String, HashSet<char>>,
    pending: Vec<(String, char)>,
}

impl MissingGlyphLog {
    fn record(&mut self, family: &str, ch: char) {
        if let Some(seen) = self.reported.get_mut(family) {
            if !seen.insert(ch) {
                return;
            }
        } else {
            self.reported.insert(family.to_owned(), HashSet::from([ch]));
        }
        self.pending.push((family.to_owned(), ch));
    }
}

#[derive(Default)]
pub struct FontTable {
    families: HashMap<String, u32>,
    faces: HashMap<u32, Font>,
    default_family: Option<String>,
    fallbacks: Vec<String>,
    next: u32,
    log: RefCell<MissingGlyphLog>,
}

impl FontTable {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn register(
        &mut self,
        family: &str,
        bytes: Vec<u8>,
        is_default: bool,
    ) -> Result<(), String> {
        let font = Font::from_bytes(bytes)?;
        let id = self.next;
        self.next = id.checked_add(1).ok_or("font ID space exhausted")?;
        // Glyph atlas entries keep their original ID when a family is replaced.
        if let Some(old) = self.families.insert(family.into(), id) {
            self.faces.remove(&old);
        }
        self.faces.insert(id, font);
        if is_default {
            self.default_family = Some(family.into());
        }
        Ok(())
    }

    fn resolve(&self, family: Option<&str>) -> (&str, u32) {
        let (name, id) = family
            .and_then(|f| self.families.get_key_value(f))
            .or_else(|| self.families.get_key_value(self.default_family.as_deref()?))
            .expect("no default font registered");
        (name, *id)
    }
    pub fn select(&self, family: Option<&str>) -> &Font {
        &self.faces[&self.resolve(family).1]
    }
    pub fn font_id(&self, family: Option<&str>) -> u32 {
        self.resolve(family).1
    }
    pub fn font_by_id(&self, id: u32) -> &Font {
        self.faces.get(&id).unwrap_or_else(|| self.select(None))
    }
    pub fn contains_family(&self, family: &str) -> bool {
        self.families.contains_key(family)
    }
    pub fn set_fallback_families(&mut self, names: &[String]) {
        self.fallbacks.clear();
        for name in names {
            if self.families.contains_key(name) && !self.fallbacks.contains(name) {
                self.fallbacks.push(name.clone());
            }
        }
    }
    pub fn stack_for(&self, family: Option<&str>) -> FontStack<'_> {
        let (name, primary_id) = self.resolve(family);
        FontStack {
            primary: &self.faces[&primary_id],
            primary_id,
            primary_family: name,
            log: Some(&self.log),
            fallbacks: self
                .fallbacks
                .iter()
                .filter_map(|name| {
                    let id = self.families[name];
                    (id != primary_id).then(|| (&self.faces[&id], id))
                })
                .collect(),
        }
    }
    pub fn take_missing_glyph_reports(&mut self) -> Vec<String> {
        self.log.get_mut().pending.drain(..).map(|(family,ch)| format!(
            "font-family \"{family}\" has no glyph for '{ch}' (U+{:04X}); fallback chain exhausted, drawn as tofu box. Fix: `yio font add` a font containing it with --fallback, or replace the character.", ch as u32
        )).collect()
    }
}

pub struct FontStack<'a> {
    pub primary: &'a Font,
    pub primary_id: u32,
    pub primary_family: &'a str,
    pub fallbacks: Vec<(&'a Font, u32)>,
    pub(crate) log: Option<&'a RefCell<MissingGlyphLog>>,
}

impl<'a> FontStack<'a> {
    pub fn single(font: &'a Font, id: u32) -> Self {
        Self {
            primary: font,
            primary_id: id,
            primary_family: "",
            fallbacks: Vec::new(),
            log: None,
        }
    }
    pub(crate) fn glyph(&self, ch: char) -> (&'a Font, u32, Option<ttf_parser::GlyphId>) {
        let primary = (self.primary, self.primary_id);
        for (font, id) in std::iter::once(primary).chain(self.fallbacks.iter().copied()) {
            if let Some(glyph) = font.face().glyph_index(ch) {
                return (font, id, Some(glyph));
            }
        }
        if let Some(log) = self.log {
            log.borrow_mut().record(self.primary_family, ch);
        }
        (self.primary, self.primary_id, None)
    }
    pub fn pick(&self, ch: char) -> (&'a Font, u32) {
        let (font, id, _) = self.glyph(ch);
        (font, id)
    }
}

#[test]
fn failed_replacement_keeps_registered_metrics_and_generation() {
    let mut host = crate::host::ResourceHost::new();
    host.register_font("ui", crate::test_fonts::DEJAVU.to_vec(), true)
        .unwrap();
    let generation = host.generation;
    let id = host.fonts.font_id(None);
    assert!(host.register_font("ui", vec![0; 3], true).is_err());
    assert_eq!(host.generation, generation);
    assert_eq!(host.fonts.font_id(None), id);
    assert!(host.fonts.font_by_id(id).face().glyph_index('A').is_some());
}

#[test]
fn face_owns_the_registered_byte_allocation() {
    let bytes = crate::test_fonts::DEJAVU.to_vec();
    let original = bytes.as_ptr();
    let font = Font::from_bytes(bytes).unwrap();
    assert!(font.face().glyph_index('A').is_some());
    let owned = font.0.into_vec();
    assert_eq!(owned.as_ptr(), original);
    assert_eq!(owned.as_slice(), crate::test_fonts::DEJAVU);
}
