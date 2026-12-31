//! What a screen reader hears of a layer, and what it does there in the place of somebody's hands.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use accesskit::{
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, Affine, DeactivationHandler, Node, NodeId,
    Rect as Bounds, Role as Kind, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use alovira::access::{AccessNode, AccessRequest, Role};
use alovira::{Id, Order, Rect};
use nexaccess_unix::Adapter;
use plumora_base::complain;
use plumora_surface::LayerId;

/// No widget has it.
const ROOT: NodeId = NodeId(0);

/// Wakes the program when a reader comes, goes or asks for something: all of that happens in threads.
pub(crate) struct Readers {
    bell: UnixStream,
    ringer: Arc<Ringer>,
}

struct Ringer {
    bell: UnixStream,
    asked: Mutex<Vec<(LayerId, Id, AccessRequest)>>,
}

impl Ringer {
    fn ring(&self) {
        // One that is full rings already.
        let _ = (&self.bell).write(&[1]);
    }
}

impl Readers {
    pub(crate) fn new() -> Option<Self> {
        let pair = UnixStream::pair().and_then(|(bell, ringer)| {
            bell.set_nonblocking(true)?;
            ringer.set_nonblocking(true)?;
            Ok((bell, ringer))
        });
        match pair {
            Ok((bell, ringer)) => {
                Some(Self { bell, ringer: Arc::new(Ringer { bell: ringer, asked: Mutex::default() }) })
            }
            Err(error) => {
                complain!("plumora: screen readers hear nothing: {error}");
                None
            }
        }
    }

    pub(crate) fn bell(&self) -> BorrowedFd<'_> {
        self.bell.as_fd()
    }

    /// What was asked since the last time. Nothing if the bell has not rung.
    pub(crate) fn asked(&self) -> Option<Vec<(LayerId, Id, AccessRequest)>> {
        let mut rings = [0; 64];
        let mut has_rung = false;
        while (&self.bell).read(&mut rings).is_ok_and(|count| count > 0) {
            has_rung = true;
        }
        has_rung.then(|| std::mem::take(&mut *self.ringer.asked.lock().unwrap_or_else(PoisonError::into_inner)))
    }

    pub(crate) fn listen(&self, layer: LayerId) -> Listener {
        let is_heard = Arc::new(AtomicBool::new(false));
        let hears = |is| Hears { is, is_heard: Arc::clone(&is_heard), ringer: Arc::clone(&self.ringer) };
        let hands = Hands { layer, ringer: Arc::clone(&self.ringer) };
        Listener { adapter: Adapter::new(hears(true), hands, hears(false)), is_heard }
    }
}

struct Hears {
    is: bool,
    is_heard: Arc<AtomicBool>,
    ringer: Arc<Ringer>,
}

impl Hears {
    fn tell(&self) {
        self.is_heard.store(self.is, Ordering::Relaxed);
        self.ringer.ring();
    }
}

impl ActivationHandler for Hears {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        // It comes with the next picture.
        self.tell();
        None
    }
}

impl DeactivationHandler for Hears {
    fn deactivate_accessibility(&mut self) {
        self.tell();
    }
}

struct Hands {
    layer: LayerId,
    ringer: Arc<Ringer>,
}

impl ActionHandler for Hands {
    fn do_action(&mut self, request: ActionRequest) {
        let id = Id::from_value(request.target_node.0);
        if let Some(what) = wish(request) {
            let mut asked = self.ringer.asked.lock().unwrap_or_else(PoisonError::into_inner);
            asked.push((self.layer, id, what));
            drop(asked);
            self.ringer.ring();
        }
    }
}

fn wish(request: ActionRequest) -> Option<AccessRequest> {
    Some(match (request.action, request.data) {
        (Action::Click | Action::Expand | Action::Collapse, _) => AccessRequest::Click,
        (Action::Focus, _) => AccessRequest::Focus,
        (Action::Increment, _) => AccessRequest::Increment,
        (Action::Decrement, _) => AccessRequest::Decrement,
        (Action::SetValue, Some(ActionData::Value(text))) => AccessRequest::SetText(text.into()),
        (Action::SetValue, Some(ActionData::NumericValue(number))) => AccessRequest::SetNumber(number),
        _ => return None,
    })
}

/// One layer for the readers.
pub(crate) struct Listener {
    adapter: Adapter,
    is_heard: Arc<AtomicBool>,
}

impl Listener {
    /// Only then the widgets have to say what they are.
    pub(crate) fn is_heard(&self) -> bool {
        self.is_heard.load(Ordering::Relaxed)
    }

    pub(crate) fn has_keys(&mut self, has: bool) {
        self.adapter.update_window_focus_state(has);
    }

    pub(crate) fn tell(&mut self, seen: &Seen, scale: f32) {
        self.adapter.update_if_active(|| tree(seen, scale));
    }
}

/// What is in a picture.
#[derive(Default)]
pub(crate) struct Seen {
    pub(crate) title: String,
    pub(crate) area: Option<Rect>,
    pub(crate) nodes: Vec<AccessNode>,
    pub(crate) focus: Option<Id>,
}

fn bounds(area: Rect) -> Bounds {
    Bounds::new(area.min.x.into(), area.min.y.into(), area.max.x.into(), area.max.y.into())
}

/// The widgets, in groups by what they lie on: the window itself, or a menu above it.
fn tree(seen: &Seen, scale: f32) -> TreeUpdate {
    let mut known = HashSet::from([ROOT.0]);
    let mut nodes = Vec::with_capacity(seen.nodes.len() + 4);
    let mut groups: Vec<((Order, Id), Rect, Vec<NodeId>)> = Vec::new();
    for one in seen.nodes.iter().filter(|one| known.insert(one.id.value())) {
        let id = NodeId(one.id.value());
        match groups.iter_mut().find(|group| group.0 == one.layer) {
            Some((_, area, all)) => {
                *area = area.union(one.rect);
                all.push(id);
            }
            None => groups.push((one.layer, one.rect, vec![id])),
        }
        nodes.push((id, node(one)));
    }
    groups.sort_by_key(|group| group.0.0);
    let mut root = Node::new(Kind::Window);
    root.set_label(seen.title.as_str());
    root.set_transform(Affine::scale(scale.into()));
    if let Some(area) = seen.area {
        root.set_bounds(bounds(area));
    }
    for ((order, layer), area, all) in groups {
        let id = NodeId(layer.with(("group", order)).value());
        let mut group = Node::new(match order {
            Order::Dialog => Kind::Dialog,
            Order::Toast => Kind::Alert,
            Order::Tooltip => Kind::Tooltip,
            _ => Kind::GenericContainer,
        });
        group.set_bounds(bounds(area));
        group.set_children(all);
        root.push_child(id);
        nodes.push((id, group));
    }
    nodes.push((ROOT, root));
    let focus = spoken(seen).map(Id::value).filter(|focus| known.contains(focus)).map_or(ROOT, NodeId);
    TreeUpdate { nodes, tree: Some(TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus }
}

/// What has the keyboard, or what the arrow keys have marked meanwhile.
fn spoken(seen: &Seen) -> Option<Id> {
    let role = |id: Id| seen.nodes.iter().find(|one| one.id == id).map(|one| one.role);
    let is_field = |role| matches!(role, Role::TextInput | Role::SearchInput);
    let marked = seen.nodes.iter().find(|one| one.role == Role::ListItem && one.selected == Some(true));
    match (seen.focus, marked) {
        (Some(focus), _) if role(focus).is_some_and(|role| !is_field(role)) => Some(focus),
        (focus, marked) => marked.map(|one| one.id).or(focus),
    }
}

fn node(one: &AccessNode) -> Node {
    let (kind, actions): (_, &[Action]) = match one.role {
        Role::Label => (Kind::Label, &[]),
        Role::Heading => (Kind::Heading, &[]),
        Role::Button => (Kind::Button, &[Action::Click]),
        Role::Link => (Kind::Link, &[Action::Click]),
        Role::Switch => (Kind::Switch, &[Action::Click]),
        Role::CheckBox => (Kind::CheckBox, &[Action::Click]),
        Role::Radio => (Kind::RadioButton, &[Action::Click]),
        Role::Tab => (Kind::Tab, &[Action::Click]),
        Role::MenuItem => (Kind::MenuItem, &[Action::Click]),
        Role::ComboBox => (Kind::ComboBox, &[Action::Click]),
        Role::ListItem => (Kind::ListItem, &[Action::Click]),
        Role::ColorWell => (Kind::ColorWell, &[Action::Click]),
        Role::Slider => (Kind::Slider, &[Action::Increment, Action::Decrement, Action::SetValue]),
        Role::SpinButton => (Kind::SpinButton, &[Action::Increment, Action::Decrement, Action::SetValue]),
        Role::TextInput => (Kind::TextInput, &[Action::SetValue]),
        Role::MultilineTextInput => (Kind::MultilineTextInput, &[Action::SetValue]),
        Role::SearchInput => (Kind::SearchInput, &[Action::SetValue]),
        Role::PasswordInput => (Kind::PasswordInput, &[Action::SetValue]),
        Role::Progress => (Kind::ProgressIndicator, &[]),
        Role::Meter => (Kind::Meter, &[]),
        Role::Image => (Kind::Image, &[]),
        _ => (Kind::Group, &[]),
    };
    let mut node = Node::new(kind);
    node.set_bounds(bounds(one.rect));
    if one.role == Role::Label && one.value.is_none() {
        // Plain text is read from there.
        node.set_value(one.name.as_str());
    } else {
        node.set_label(one.name.as_str());
        if let Some(value) = &one.value {
            node.set_value(value.as_str());
        }
    }
    if let Some(number) = one.number {
        node.set_numeric_value(number.now);
        node.set_min_numeric_value(number.min);
        node.set_max_numeric_value(number.max);
        node.set_numeric_value_step(number.step);
    }
    if let Some(is) = one.toggled {
        node.set_toggled(Toggled::from(is));
    }
    if let Some(is) = one.selected {
        node.set_selected(is);
    }
    if let Some(is) = one.expanded {
        node.set_expanded(is);
    }
    if one.disabled {
        node.set_disabled();
    } else if !actions.is_empty() {
        actions.iter().for_each(|action| node.add_action(*action));
        node.add_action(Action::Focus);
    }
    node
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
    use alovira::access::{AccessNode, AccessRequest, Role};
    use alovira::{Id, rect};

    use super::{ROOT, Seen, tree, wish};

    #[test]
    fn a_reader_finds_every_widget_once_and_the_focus() {
        let area = rect(0.0, 0.0, 9.0, 9.0);
        let button = AccessNode::new(Id::new("a"), Role::Button, area, "Play");
        let mut off = AccessNode::new(Id::new("b"), Role::Switch, area, "Sound").toggled(true);
        off.disabled = true;
        let nodes = vec![button.clone(), button, off];
        let seen = Seen { title: "Player".into(), area: Some(area), nodes, focus: Some(Id::new("a")) };
        let is = tree(&seen, 2.0);
        // Each of them has a group here, as nothing has said on what it lies.
        assert_eq!((is.nodes.len(), is.focus), (5, NodeId(Id::new("a").value())));
        let known: HashSet<_> = is.nodes.iter().map(|one| one.0).collect();
        assert!(is.nodes.iter().all(|one| one.1.children().iter().all(|child| known.contains(child))));
        let named = |name: &str| is.nodes.iter().find(|one| one.1.label() == Some(name)).unwrap();
        assert!(named("Play").1.supports_action(Action::Click) && !named("Sound").1.supports_action(Action::Click));
        assert_eq!(named("Player").0, ROOT);
        let marked = AccessNode::new(Id::new("d"), Role::ListItem, area, "Firefox").selected(true);
        let field = AccessNode::new(Id::new("e"), Role::SearchInput, area, "Search");
        let search = Seen { nodes: vec![field, marked], focus: Some(Id::new("e")), ..Seen::default() };
        assert_eq!(tree(&search, 1.0).focus, NodeId(Id::new("d").value()));
        // The focus of something that is not there is that of the window.
        assert_eq!(tree(&Seen { focus: Some(Id::new("c")), ..seen }, 1.0).focus, ROOT);
    }

    #[test]
    fn a_reader_can_do_what_hands_do() {
        let ask =
            |action, data| wish(ActionRequest { action, target_tree: TreeId::ROOT, target_node: NodeId(3), data });
        assert!(matches!(ask(Action::Click, None), Some(AccessRequest::Click)));
        let text = Some(ActionData::Value("hello".into()));
        assert!(matches!(ask(Action::SetValue, text), Some(AccessRequest::SetText(text)) if text == "hello"));
        assert!(ask(Action::SetValue, None).is_none() && ask(Action::Blur, None).is_none());
    }
}
