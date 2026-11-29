use super::*;
use bincode::Options;
use std::collections::{HashMap, HashSet};

pub(super) struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }
    pub(super) fn take(&mut self, n: usize, label: &'static str) -> Result<&'a [u8], PkgError> {
        let (value, rest) = self
            .0
            .split_at_checked(n)
            .ok_or(PkgError::Truncated(label))?;
        self.0 = rest;
        Ok(value)
    }
    pub(super) fn u8(&mut self, label: &'static str) -> Result<u8, PkgError> {
        Ok(self.take(1, label)?[0])
    }
    pub(super) fn u16(&mut self, label: &'static str) -> Result<u16, PkgError> {
        Ok(u16::from_le_bytes(self.take(2, label)?.try_into().unwrap()))
    }
    pub(super) fn u32(&mut self, label: &'static str) -> Result<u32, PkgError> {
        Ok(u32::from_le_bytes(self.take(4, label)?.try_into().unwrap()))
    }
    pub(super) fn i32(&mut self, label: &'static str) -> Result<i32, PkgError> {
        Ok(i32::from_le_bytes(self.take(4, label)?.try_into().unwrap()))
    }
    pub(super) fn f32(&mut self, label: &'static str) -> Result<f32, PkgError> {
        Ok(f32::from_le_bytes(self.take(4, label)?.try_into().unwrap()))
    }

    pub(super) fn end(self, label: &'static str) -> Result<(), PkgError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(PkgError::UnexpectedData(label))
        }
    }
    pub(super) fn blob(&mut self, label: &'static str) -> Result<&'a [u8], PkgError> {
        let size = self.u32(label)? as usize;
        self.take(size, label)
    }
    fn bounds(&self, n: usize, min_bytes: usize, label: &'static str) -> Result<(), PkgError> {
        if n > self.0.len() / min_bytes {
            Err(PkgError::Truncated(label))
        } else {
            Ok(())
        }
    }
}

pub(super) fn unpack<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, PkgError> {
    Ok(bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_limit(bytes.len() as u64)
        .reject_trailing_bytes()
        .deserialize(bytes)?)
}

struct Entry {
    base: usize,
    count: usize,
    rule_bytes: usize,
    template: ComponentTemplate,
}

fn optional(strings: &[String], i: u16) -> Result<Option<String>, PkgError> {
    if i == NULL_IDX {
        return Ok(None);
    }
    strings
        .get(i as usize)
        .cloned()
        .map(Some)
        .ok_or(PkgError::OobString(i))
}

pub(super) fn string_at(strings: &[String], i: u16) -> Result<String, PkgError> {
    Ok(optional(strings, i)?.unwrap_or_default())
}

fn node(r: &mut Reader, strings: &[String], base: usize) -> Result<TemplateNode, PkgError> {
    let parent = r.i32("parent_idx")?;
    let parent_idx = if parent < 0 {
        None
    } else {
        Some(
            (parent as usize)
                .checked_sub(base)
                .ok_or(PkgError::Truncated("cross_comp_parent"))?,
        )
    };
    let tag = r.u8("kind")?;
    let kind = NodeKind::from_u8(tag).ok_or(PkgError::BadKind(tag))?;
    let style = unpack(r.blob("style_blob")?)?;
    let text = r.u16("text_idx")?;
    let src = r.u16("src_idx")?;
    let classes = (0..r.u16("class_count")?)
        .map(|_| string_at(strings, r.u16("class_idx")?))
        .collect::<Result<_, _>>()?;
    let id_attr = optional(strings, r.u16("id_idx")?)?;
    let flags = r.u8("flags")?;
    let tabindex = r.i32("tabindex")?;
    let control_init = unpack(r.blob("control_init_blob")?)?;
    let role = optional(strings, r.u16("role_idx")?)?;
    let data_slot = optional(strings, r.u16("data_slot_idx")?)?;
    let attrs = (0..r.u16("attr_count")?)
        .map(|_| {
            Ok((
                string_at(strings, r.u16("attr_name_idx")?)?,
                string_at(strings, r.u16("attr_value_idx")?)?,
            ))
        })
        .collect::<Result<_, PkgError>>()?;
    let custom_tag = optional(strings, r.u16("custom_tag_idx")?)?;
    let href = optional(strings, r.u16("href_idx")?)?;
    Ok(TemplateNode {
        parent_idx,
        kind,
        style,
        classes,
        id_attr,
        control_init,
        role,
        data_slot,
        attrs,
        custom_tag,
        href,
        content: if kind == NodeKind::TextNode {
            optional(strings, text)?
        } else {
            None
        },
        src: if kind == NodeKind::Image {
            optional(strings, src)?
        } else {
            None
        },
        tabindex: (tabindex != i32::MIN).then_some(tabindex),
        draggable: flags & 1 != 0,
        rich_text_block: flags & 2 != 0,
        component_scope: flags & 4 != 0,
        disabled: flags & 8 != 0,
    })
}

pub fn read_package(bytes: &[u8]) -> Result<Package, PkgError> {
    let mut r = Reader::new(bytes);
    if r.u32("magic")? != PKG_MAGIC {
        return Err(PkgError::BadMagic);
    }
    let version = r.u32("version")?;
    if version < MIN_VERSION {
        return Err(PkgError::TooOld(version));
    }
    if version > MAX_VERSION {
        return Err(PkgError::TooNew(version));
    }
    let _flags = r.u32("flags")?;
    let count = r.u32("component_count")? as usize;
    let symbols = r.u32("string_count")? as usize;
    r.bounds(symbols, 2, "string table")?;
    if symbols > NULL_IDX as usize {
        return Err(PkgError::Limit("string table overflow"));
    }
    let mut strings = Vec::with_capacity(symbols);
    for _ in 0..symbols {
        let len = r.u16("str_len")? as usize;
        let value = std::str::from_utf8(r.take(len, "str_bytes")?)
            .map_err(|_| PkgError::UnexpectedData("str_bytes"))?;
        strings.push(value.to_owned());
    }
    r.bounds(count, 14, "component directory")?;
    let mut entries = Vec::new();
    let mut names = HashSet::new();
    for _ in 0..count {
        let name = string_at(&strings, r.u16("comp_name_idx")?)?;
        if !names.insert(name.clone()) {
            return Err(PkgError::DupComponent(name));
        }
        entries.push(Entry {
            base: r.u32("comp_root_node_idx")? as usize,
            count: r.u32("comp_node_count")? as usize,
            rule_bytes: r.u32("comp_dynamic_len")? as usize,
            template: ComponentTemplate {
                name,
                nodes: Vec::new(),
                dynamic_rules: DynamicRuleTable::default(),
                keyframes: Vec::new(),
                component_scopes: Vec::new(),
            },
        });
    }
    // Node blocks may differ from directory order. Each physical record must have exactly one owner.
    let mut physical: Vec<_> = (0..count).collect();
    physical.sort_by_key(|&i| (entries[i].base, entries[i].count));
    let mut offset = 0;
    for i in physical {
        let entry = &mut entries[i];
        if entry.base != offset {
            return Err(PkgError::Truncated("comp_node_slice"));
        }
        offset = offset
            .checked_add(entry.count)
            .ok_or(PkgError::Truncated("comp_node_slice"))?;
        r.bounds(entry.count, 36, "comp_node_slice")?;
        for _ in 0..entry.count {
            entry
                .template
                .nodes
                .push(node(&mut r, &strings, entry.base)?);
        }
    }
    for entry in &mut entries {
        entry.template.dynamic_rules = unpack(r.take(entry.rule_bytes, "comp_dynamic_blob")?)?;
    }
    for entry in &mut entries {
        entry.template.keyframes = decode_keyframes(r.blob("comp_keyframes_blob")?, &strings)?;
    }
    let mut components = HashMap::with_capacity(count);
    for mut entry in entries {
        let n = r.u32("comp_scope_count")? as usize;
        r.bounds(n, 8, "comp_scope_count")?;
        for _ in 0..n {
            let anchor = r.u32("comp_scope_anchor")? as usize;
            if anchor >= entry.count {
                return Err(PkgError::Truncated("comp_scope_anchor_oob"));
            }
            entry
                .template
                .component_scopes
                .push((anchor, unpack(r.blob("comp_scope_blob")?)?));
        }
        components.insert(entry.template.name.clone(), entry.template);
    }
    r.end("after component scopes")?;
    Ok(Package {
        name: String::new(),
        components,
    })
}
