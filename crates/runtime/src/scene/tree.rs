use super::{NodeId, Scene};

pub fn append_child(scene: &mut Scene, parent: NodeId, child: NodeId) -> Result<(), String> {
    attach(scene, parent, child, None)
}

pub fn insert_before(
    scene: &mut Scene,
    parent: NodeId,
    child: NodeId,
    sibling: NodeId,
) -> Result<(), String> {
    attach(scene, parent, child, sibling.is_valid().then_some(sibling))
}

fn attach(
    scene: &mut Scene,
    parent: NodeId,
    child: NodeId,
    before: Option<NodeId>,
) -> Result<(), String> {
    let destination = scene.get(parent).ok_or("parent not live")?;
    let branch = scene.get(child).ok_or("child not live")?;
    if let Some(owner) = branch.parent {
        return if owner == parent && before.is_none() {
            Ok(())
        } else {
            Err("child already has parent".into())
        };
    }
    if child == parent
        || (!branch.children.is_empty()
            && std::iter::successors(destination.parent, |id| scene.get(*id)?.parent)
                .any(|id| id == child))
    {
        return Err("attaching an ancestor would create a cycle".into());
    }
    let position = match before {
        None => destination.children.len(),
        Some(sibling) => destination
            .children
            .iter()
            .position(|id| *id == sibling)
            .ok_or("reference is not a child of this parent")?,
    };

    scene
        .get_mut(parent)
        .unwrap()
        .children
        .insert(position, child);
    scene.get_mut(child).unwrap().parent = Some(parent);
    scene.roots.retain(|id| *id != child);
    if scene.roles.role_of(child) == Some(super::control::ROLE_TAB) {
        super::control::reflect_tab_stops(scene, parent);
    }
    Ok(())
}

pub fn remove_child(scene: &mut Scene, parent: NodeId, child: NodeId) -> Result<(), String> {
    if scene.get(child).ok_or("child not live")?.parent != Some(parent) {
        return Err("child is not a direct child of this parent".into());
    }
    let siblings = &mut scene.get_mut(parent).ok_or("parent not live")?.children;
    let position = siblings
        .iter()
        .position(|id| *id == child)
        .ok_or("missing child")?;
    siblings.remove(position);
    scene.get_mut(child).unwrap().parent = None;
    if scene.roles.role_of(child) == Some(super::control::ROLE_TAB) {
        super::control::reflect_tab_stops(scene, parent);
    }
    Ok(())
}

pub(crate) fn set_child_index(
    scene: &mut Scene,
    parent: NodeId,
    child: NodeId,
    index: usize,
) -> Result<(), String> {
    let siblings = &mut scene.get_mut(parent).ok_or("parent not live")?.children;
    let current = siblings
        .iter()
        .position(|id| *id == child)
        .ok_or("not a direct child")?;
    if index >= siblings.len() {
        return Err("child index out of range".into());
    }
    if current != index {
        siblings.remove(current);
        siblings.insert(index, child);
        if scene.roles.role_of(child) == Some(super::control::ROLE_TAB) {
            super::control::reflect_tab_stops(scene, parent);
        }
    }
    Ok(())
}

pub(crate) fn swap_children(
    scene: &mut Scene,
    parent: NodeId,
    first: NodeId,
    second: NodeId,
) -> Result<(), String> {
    let siblings = &mut scene.get_mut(parent).ok_or("parent not live")?.children;
    let first_index = siblings
        .iter()
        .position(|id| *id == first)
        .ok_or("not a direct child")?;
    let second_index = siblings
        .iter()
        .position(|id| *id == second)
        .ok_or("not a direct child")?;
    if first_index != second_index {
        siblings.swap(first_index, second_index);
        if [first, second]
            .iter()
            .any(|&id| scene.roles.role_of(id) == Some(super::control::ROLE_TAB))
        {
            super::control::reflect_tab_stops(scene, parent);
        }
    }
    Ok(())
}
