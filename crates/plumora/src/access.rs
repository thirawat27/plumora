//! Turns what a view tells into the tree that a screen reader gets from the system. What the views tell is in
//! `shell::told`.

use crate::shell::told::{Part, is_control};
use accesskit::{
    Action, ActionData, ActionRequest, Affine, Live, Node, NodeId, Rect, Role as Kind, TextPosition,
    TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use alovira::access::{AccessNode, AccessRequest, Role};
use alovira::prelude::{Id, Vec2};

/// No part of a view has the number zero.
const ROOT: NodeId = NodeId(0);

fn kind(role: Role) -> Kind {
    match role {
        Role::Label => Kind::Label,
        Role::Heading => Kind::Heading,
        Role::Button => Kind::Button,
        Role::Link => Kind::Link,
        Role::Switch => Kind::Switch,
        Role::CheckBox => Kind::CheckBox,
        Role::Radio => Kind::RadioButton,
        Role::Slider => Kind::Slider,
        Role::SpinButton => Kind::SpinButton,
        Role::Tab => Kind::Tab,
        Role::MenuItem => Kind::MenuItem,
        Role::ComboBox => Kind::ComboBox,
        Role::TextInput => Kind::TextInput,
        Role::MultilineTextInput => Kind::MultilineTextInput,
        Role::SearchInput => Kind::SearchInput,
        Role::PasswordInput => Kind::PasswordInput,
        Role::Progress => Kind::ProgressIndicator,
        Role::Meter => Kind::Meter,
        Role::ColorWell => Kind::ColorWell,
        Role::Image => Kind::Image,
        Role::ListItem => Kind::ListItem,
        _ => Kind::Group,
    }
}

fn is_text(role: Role) -> bool {
    matches!(role, Role::TextInput | Role::MultilineTextInput | Role::SearchInput | Role::PasswordInput)
}

fn area(place: alovira::prelude::Rect) -> Rect {
    Rect::new(place.min.x.into(), place.min.y.into(), place.max.x.into(), place.max.y.into())
}

fn node(part: &AccessNode, can_focus: bool) -> Node {
    let mut node = Node::new(kind(part.role));
    node.set_bounds(area(part.rect));
    if part.role == Role::Label {
        // The words of a text are its value.
        node.set_value(part.name.clone());
    } else {
        node.set_label(part.name.clone());
        if let Some(value) = part.value.as_ref().filter(|_| !is_text(part.role)) {
            node.set_value(value.clone());
        }
    }
    if let Some(number) = part.number {
        node.set_numeric_value(number.now);
        node.set_min_numeric_value(number.min);
        node.set_max_numeric_value(number.max);
        node.set_numeric_value_step(number.step);
    }
    if let Some(on) = part.toggled {
        node.set_toggled(Toggled::from(on));
    }
    if let Some(on) = part.selected {
        node.set_selected(on);
        if part.role == Role::Radio {
            node.set_toggled(Toggled::from(on));
        }
    }
    if let Some(on) = part.expanded {
        node.set_expanded(on);
    }
    if part.disabled {
        node.set_disabled();
        return node;
    }
    match part.role {
        Role::Slider | Role::SpinButton if part.number.is_some() => {
            for action in [Action::Increment, Action::Decrement, Action::SetValue] {
                node.add_action(action);
            }
        }
        role if is_text(role) => node.add_action(Action::SetValue),
        role if is_control(role) => node.add_action(Action::Click),
        _ => {}
    }
    if can_focus {
        node.add_action(Action::Focus);
    }
    node
}

/// What is written in a field, as a part of its own. The place of the caret is not known, so it is said to be
/// at the end, where people type.
fn written(field: &AccessNode, node: &mut Node) -> (NodeId, Node) {
    let id = NodeId(field.id.with("written").value());
    let text = field.value.clone().unwrap_or_default();
    let lengths: Vec<u8> = text.chars().map(|letter| letter.len_utf8() as u8).collect();
    let starts = text.chars().scan(' ', |before, now| {
        Some(std::mem::replace(before, now).is_whitespace() && !now.is_whitespace())
    });
    let starts = starts.enumerate().filter_map(|(index, is_start)| is_start.then_some(index));
    let end = TextPosition { node: id, character_index: lengths.len() };
    let mut run = Node::new(Kind::TextRun);
    run.set_bounds(area(field.rect));
    // Longer lines have more words than fit into the numbers of the list.
    run.set_word_starts(starts.filter_map(|start| u8::try_from(start).ok()).collect::<Vec<_>>());
    run.set_character_lengths(lengths);
    run.set_value(text);
    node.set_text_selection(TextSelection { anchor: end, focus: end });
    node.push_child(id);
    (id, run)
}

/// The tree of a view. Without its news when it is new, because only what comes later is read out.
pub fn tree(
    title: &str,
    size: Vec2,
    scale: f32,
    parts: &[Part],
    focus: Option<Id>,
    has_news: bool,
) -> TreeUpdate {
    let mut root = Node::new(Kind::Window);
    root.set_label(title);
    root.set_bounds(Rect::new(0.0, 0.0, size.x.into(), size.y.into()));
    root.set_transform(Affine::scale(scale.into()));
    let mut all: Vec<(NodeId, Node)> = Vec::with_capacity(parts.len() + 2);
    // The place of every part in the list above.
    let mut places: Vec<Option<usize>> = Vec::with_capacity(parts.len());
    for part in parts {
        let id = NodeId(part.node.id.value());
        if part.is_news {
            places.push(None);
            if has_news {
                let mut news = Node::new(Kind::Alert);
                news.set_label(part.node.name.clone());
                news.set_live(Live::Polite);
                all.push((id, news));
                root.push_child(id);
            }
            continue;
        }
        let mut own = node(&part.node, part.can_focus);
        let below = is_text(part.node.role).then(|| written(&part.node, &mut own));
        // Which one it is of how many: only where all of them are here.
        let set = |other: &&Part| other.group == part.group && other.node.role == part.node.role;
        if part.group.is_some() && matches!(part.node.role, Role::Radio | Role::Tab)
            || part.node.role == Role::MenuItem
        {
            let index = parts.iter().filter(set).position(|other| other.node.id == part.node.id);
            own.set_position_in_set(index.unwrap_or_default());
            let group = part.group.and_then(|group| places[group]);
            group
                .map_or(&mut root, |group| &mut all[group].1)
                .set_size_of_set(parts.iter().filter(set).count());
        }
        match part.group.and_then(|group| places[group]) {
            Some(group) => all[group].1.push_child(id),
            None => root.push_child(id),
        }
        places.push(Some(all.len()));
        all.push((id, own));
        all.extend(below);
    }
    let is_known = |focus: &NodeId| all.iter().any(|(id, _)| id == focus);
    let focus = focus.map(|focus| NodeId(focus.value())).filter(is_known).unwrap_or(ROOT);
    all.push((ROOT, root));
    TreeUpdate { nodes: all, tree: Some(TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus }
}

/// What a screen reader wants from a part, if that is something that parts can do.
pub fn request(asked: ActionRequest) -> Option<(u64, AccessRequest)> {
    let what = match (asked.action, asked.data) {
        (Action::Click | Action::Expand | Action::Collapse, _) => AccessRequest::Click,
        (Action::Focus, _) => AccessRequest::Focus,
        (Action::Increment, _) => AccessRequest::Increment,
        (Action::Decrement, _) => AccessRequest::Decrement,
        (Action::SetValue, Some(ActionData::Value(text))) => AccessRequest::SetText(text.into()),
        (Action::SetValue, Some(ActionData::NumericValue(number))) if number.is_finite() => {
            AccessRequest::SetNumber(number)
        }
        _ => return None,
    };
    Some((asked.target_node.0, what))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alovira::prelude::{rect, vec2};
    use std::collections::HashSet;

    fn part(name: &str, role: Role, group: Option<usize>) -> Part {
        let node = AccessNode::new(Id::new(name), role, rect(0.0, 0.0, 9.0, 9.0), name);
        Part { node, group, is_news: name == "news", can_focus: is_control(role), is_at: false, ends: None }
    }

    fn of(tree: &TreeUpdate, name: &str) -> Node {
        let id = NodeId(Id::new(name).value());
        tree.nodes.iter().find(|(known, _)| *known == id).unwrap().1.clone()
    }

    #[test]
    fn every_part_is_in_the_tree_once_and_groups_hold_theirs() {
        let parts = [
            part("way", Role::Group, None),
            part("one", Role::Radio, Some(0)),
            part("two", Role::Radio, Some(0)),
            part("close", Role::Button, None),
            part("news", Role::Label, None),
        ];
        let tree = tree("Settings", vec2(10.0, 10.0), 2.0, &parts, Some(Id::new("two")), true);
        let known: HashSet<NodeId> = tree.nodes.iter().map(|(id, _)| *id).collect();
        assert_eq!(known.len(), tree.nodes.len());
        let mut held: Vec<NodeId> =
            tree.nodes.iter().flat_map(|(_, node)| node.children().to_vec()).collect();
        assert_eq!(held.len(), parts.len());
        held.retain(|id| known.contains(id));
        assert_eq!(held.len(), parts.len());
        assert_eq!((of(&tree, "way").children().len(), of(&tree, "way").size_of_set()), (2, Some(2)));
        assert_eq!(of(&tree, "two").position_in_set(), Some(1));
        assert_eq!(tree.focus, NodeId(Id::new("two").value()));
        assert_eq!(of(&tree, "news").live(), Some(Live::Polite));
    }

    #[test]
    fn news_wait_for_the_second_tree_and_a_lost_focus_goes_to_the_view() {
        let parts = [part("news", Role::Label, None)];
        let tree = tree("Card", vec2(10.0, 10.0), 1.0, &parts, Some(Id::new("gone")), false);
        assert_eq!((tree.nodes.len(), tree.focus), (1, ROOT));
    }

    #[test]
    fn what_is_written_can_be_read_letter_by_letter() {
        let mut field = part("find", Role::TextInput, None);
        field.node.value = Some("ที่ two".to_string());
        let tree = tree("Start", vec2(10.0, 10.0), 1.0, &[field], None, true);
        let run = &tree.nodes[1].1;
        assert_eq!(run.character_lengths(), [3, 3, 3, 1, 1, 1, 1]);
        assert_eq!(run.word_starts(), [0, 4]);
        assert_eq!(of(&tree, "find").text_selection().unwrap().focus.character_index, 7);
    }
}
