use super::*;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Strings<'a> {
    ids: HashMap<&'a str, u16>,
    entries: Vec<&'a str>,
}

impl<'a> Strings<'a> {
    pub(super) fn id(&mut self, value: &'a str) -> Result<u16, PkgError> {
        if let Some(&id) = self.ids.get(value) {
            return Ok(id);
        }
        if self.entries.len() >= NULL_IDX as usize {
            return Err(PkgError::Limit("string table overflow"));
        }
        narrow(value.len(), "string exceeds 65535 bytes")?;
        let id = self.entries.len() as u16;
        self.ids.insert(value, id);
        self.entries.push(value);
        Ok(id)
    }
    pub(super) fn optional(&mut self, value: Option<&'a str>) -> Result<u16, PkgError> {
        value
            .map(|s| self.id(s))
            .transpose()
            .map(|id| id.unwrap_or(NULL_IDX))
    }
}

pub(super) fn narrow(n: usize, field: &'static str) -> Result<u16, PkgError> {
    n.try_into().map_err(|_| PkgError::Limit(field))
}

fn wide(n: usize) -> Result<u32, PkgError> {
    n.try_into()
        .map_err(|_| PkgError::Limit("package section exceeds u32"))
}

pub(super) fn payload(out: &mut Vec<u8>, value: &impl serde::Serialize) -> Result<(), PkgError> {
    let start = out.len();
    out.extend_from_slice(&[0; 4]);
    bincode::serialize_into(&mut *out, value)?;
    let length = wide(out.len() - start - 4)?;
    out[start..start + 4].copy_from_slice(&length.to_le_bytes());
    Ok(())
}

fn node<'a>(
    out: &mut Vec<u8>,
    strings: &mut Strings<'a>,
    n: &'a TemplateNode,
    base: usize,
) -> Result<(), PkgError> {
    let parent = match n.parent_idx {
        None => -1,
        Some(local) => base
            .checked_add(local)
            .and_then(|i| i32::try_from(i).ok())
            .ok_or(PkgError::Limit("parent index exceeds i32"))?,
    };
    out.extend_from_slice(&parent.to_le_bytes());
    out.push(n.kind as u8);
    payload(out, &n.style)?;
    let text = strings.optional(n.content.as_deref())?;
    let src = strings.optional(n.src.as_deref())?;
    out.extend_from_slice(
        &(if n.kind == NodeKind::TextNode {
            text
        } else {
            NULL_IDX
        })
        .to_le_bytes(),
    );
    out.extend_from_slice(
        &(if n.kind == NodeKind::Image {
            src
        } else {
            NULL_IDX
        })
        .to_le_bytes(),
    );
    out.extend_from_slice(&narrow(n.classes.len(), "too many classes on node")?.to_le_bytes());
    for class in &n.classes {
        out.extend_from_slice(&strings.id(class)?.to_le_bytes());
    }
    out.extend_from_slice(&strings.optional(n.id_attr.as_deref())?.to_le_bytes());
    out.push(
        n.draggable as u8
            | ((n.rich_text_block as u8) << 1)
            | ((n.component_scope as u8) << 2)
            | ((n.disabled as u8) << 3),
    );
    out.extend_from_slice(&n.tabindex.unwrap_or(i32::MIN).to_le_bytes());
    payload(out, &n.control_init)?;
    out.extend_from_slice(&strings.optional(n.role.as_deref())?.to_le_bytes());
    out.extend_from_slice(&strings.optional(n.data_slot.as_deref())?.to_le_bytes());
    out.extend_from_slice(&narrow(n.attrs.len(), "too many attributes on node")?.to_le_bytes());
    for (name, value) in &n.attrs {
        out.extend_from_slice(&strings.id(name)?.to_le_bytes());
        out.extend_from_slice(&strings.id(value)?.to_le_bytes());
    }
    out.extend_from_slice(&strings.optional(n.custom_tag.as_deref())?.to_le_bytes());
    out.extend_from_slice(&strings.optional(n.href.as_deref())?.to_le_bytes());
    Ok(())
}

pub fn try_write_package(
    input: &PackageInput,
    scopes: &[ComponentScopeInput],
) -> Result<Vec<u8>, PkgError> {
    let mut strings = Strings::default();
    let mut directory = Vec::new();
    let mut nodes = Vec::new();
    let mut rules = Vec::new();
    let mut animations = Vec::new();
    let mut scoped = Vec::new();
    let mut by_name = HashMap::<_, Vec<_>>::new();
    for scope in scopes {
        by_name.entry(scope.component).or_default().push(scope);
    }
    let mut base = 0usize;
    for &(name, entries, css, keyframes) in &input.components {
        if entries.first().is_some_and(|n| n.parent_idx.is_some()) {
            return Err(PkgError::UnexpectedData("nodes[0] must be root"));
        }
        directory.extend_from_slice(&strings.id(name)?.to_le_bytes());
        directory.extend_from_slice(&wide(base)?.to_le_bytes());
        directory.extend_from_slice(&wide(entries.len())?.to_le_bytes());
        let rules_start = rules.len();
        bincode::serialize_into(&mut rules, css)?;
        directory.extend_from_slice(&wide(rules.len() - rules_start)?.to_le_bytes());
        for entry in entries {
            node(&mut nodes, &mut strings, entry, base)?;
        }
        base = base
            .checked_add(entries.len())
            .ok_or(PkgError::Limit("too many package nodes"))?;
        let keys = encode_keyframes(keyframes, &mut strings)?;
        animations.extend_from_slice(&wide(keys.len())?.to_le_bytes());
        animations.extend(keys);
        let local = by_name.get(name).map_or(&[][..], Vec::as_slice);
        scoped.extend_from_slice(&wide(local.len())?.to_le_bytes());
        for scope in local {
            scoped.extend_from_slice(&wide(scope.anchor_idx)?.to_le_bytes());
            payload(&mut scoped, scope.rules)?;
        }
    }
    let mut out = Vec::new();
    for field in [
        PKG_MAGIC,
        PKG_FORMAT_VERSION,
        0,
        wide(input.components.len())?,
        wide(strings.entries.len())?,
    ] {
        out.extend_from_slice(&field.to_le_bytes());
    }
    for s in strings.entries {
        out.extend_from_slice(&(s.len() as u16).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    for section in [directory, nodes, rules, animations, scoped] {
        out.extend(section);
    }
    Ok(out)
}

pub fn write_package_with_scopes(input: &PackageInput, scopes: &[ComponentScopeInput]) -> Vec<u8> {
    try_write_package(input, scopes).expect("unrepresentable package")
}

pub fn write_package(input: &PackageInput) -> Vec<u8> {
    write_package_with_scopes(input, &[])
}
