//! Ordered analysis variations, bound to immutable game content.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    GameId, MAX_GAME_NODES, MAX_PORTABLE_BYTES, MAX_RAV_DEPTH, MAX_TEXT_BYTES, Move, Position,
    RecordHash, RecordedGame, game_id_text,
};

pub const TREE_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub u32);

pub const ROOT_NODE: NodeId = NodeId(0);

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum NodeNote {
    Comment(String),
    Nag(u8),
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeNotes {
    pub before: Vec<String>,
    pub after: Vec<NodeNote>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisNodeDto {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub uci: Option<String>,
    pub san: Option<String>,
    pub notes: NodeNotes,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisTreeDto {
    pub record_version: u16,
    pub game_id: String,
    pub game_hash: RecordHash,
    pub cursor: NodeId,
    pub next_id: u32,
    pub nodes: Vec<AnalysisNodeDto>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TreeError {
    Limit,
    Json,
    Version,
    WrongGame,
    MissingNode,
    InvalidLink,
    DuplicateNode,
    DuplicateMove,
    IllegalMove,
    InvalidComment,
    Mainline,
    ConfirmationRequired,
}

impl fmt::Display for TreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid analysis tree operation ({self:?})")
    }
}

impl std::error::Error for TreeError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnalysisNode {
    dto: AnalysisNodeDto,
    position: Position,
    rav_depth: usize,
    ply: u32,
}

impl AnalysisNode {
    pub fn dto(&self) -> &AnalysisNodeDto {
        &self.dto
    }
    pub fn position(&self) -> &Position {
        &self.position
    }
    pub fn ply(&self) -> u32 {
        self.ply
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnalysisTree {
    game_id: GameId,
    game_hash: RecordHash,
    nodes: BTreeMap<NodeId, AnalysisNode>,
    record_line: BTreeSet<NodeId>,
    next_id: u32,
    cursor: NodeId,
    note_bytes: usize,
}

impl AnalysisTree {
    pub fn belongs_to(&self, record: &RecordedGame) -> bool {
        self.game_id == record.id() && self.game_hash == record.hash()
    }

    pub fn from_record(record: &RecordedGame) -> Result<Self, TreeError> {
        let mut tree = Self::unbound(record.id(), record.initial_position().clone());
        let mut current = ROOT_NODE;
        for mv in &record.dto().moves {
            let intent = tree
                .node(current)?
                .position
                .parse_uci(&mv.uci)
                .map_err(|_| TreeError::IllegalMove)?;
            current = tree.add_at(current, intent)?;
        }
        tree.bind(record)?;
        Ok(tree)
    }

    pub(crate) fn unbound(game_id: GameId, position: Position) -> Self {
        let root = AnalysisNode {
            dto: AnalysisNodeDto {
                id: ROOT_NODE,
                parent: None,
                children: Vec::new(),
                uci: None,
                san: None,
                notes: NodeNotes::default(),
            },
            position,
            rav_depth: 0,
            ply: 0,
        };
        Self {
            game_id,
            game_hash: [0; 32],
            nodes: [(ROOT_NODE, root)].into(),
            record_line: BTreeSet::new(),
            cursor: ROOT_NODE,
            next_id: 1,
            note_bytes: 0,
        }
    }

    pub fn from_json(record: &RecordedGame, bytes: &[u8]) -> Result<Self, TreeError> {
        if bytes.len() > MAX_PORTABLE_BYTES {
            return Err(TreeError::Limit);
        }
        Self::from_dto(
            record,
            serde_json::from_slice(bytes).map_err(|_| TreeError::Json)?,
        )
    }

    pub fn from_dto(record: &RecordedGame, dto: AnalysisTreeDto) -> Result<Self, TreeError> {
        if dto.record_version != TREE_VERSION {
            return Err(TreeError::Version);
        }
        if dto.game_id != game_id_text(record.id()) || dto.game_hash != record.hash() {
            return Err(TreeError::WrongGame);
        }
        if dto.nodes.len() > MAX_GAME_NODES {
            return Err(TreeError::Limit);
        }
        let mut raw = BTreeMap::new();
        for node in dto.nodes {
            if node.id.0 >= dto.next_id {
                return Err(TreeError::InvalidLink);
            }
            if raw.insert(node.id, node).is_some() {
                return Err(TreeError::DuplicateNode);
            }
        }

        let mut tree = Self::unbound(record.id(), record.initial_position().clone());
        let root = raw.remove(&ROOT_NODE).ok_or(TreeError::MissingNode)?;
        if root.parent.is_some()
            || root.uci.is_some()
            || root.san.is_some()
            || root
                .notes
                .after
                .iter()
                .any(|note| matches!(note, NodeNote::Nag(_)))
        {
            return Err(TreeError::InvalidLink);
        }
        tree.note_bytes = notes_size(&root.notes)?;
        tree.nodes
            .get_mut(&ROOT_NODE)
            .ok_or(TreeError::MissingNode)?
            .dto = root;
        let mut parents = vec![ROOT_NODE];
        while let Some(parent_id) = parents.pop() {
            let parent = tree.node(parent_id)?;
            let position = parent.position.clone();
            let depth = parent.rav_depth;
            let ply = parent.ply + 1;
            let mut siblings = HashSet::new();
            for (index, id) in parent.dto.children.clone().into_iter().enumerate() {
                let node = raw.remove(&id).ok_or(TreeError::InvalidLink)?;
                if node.parent != Some(parent_id) {
                    return Err(TreeError::InvalidLink);
                }
                let uci = node.uci.as_deref().ok_or(TreeError::IllegalMove)?;
                let mv = position
                    .parse_uci(uci)
                    .map_err(|_| TreeError::IllegalMove)?;
                if node.san != Some(position.san(mv).map_err(|_| TreeError::IllegalMove)?) {
                    return Err(TreeError::IllegalMove);
                }
                if !siblings.insert(uci.to_owned()) {
                    return Err(TreeError::DuplicateMove);
                }
                let rav_depth = depth + usize::from(index != 0);
                tree.note_bytes = bounded_notes(tree.note_bytes, notes_size(&node.notes)?)?;
                if rav_depth > MAX_RAV_DEPTH {
                    return Err(TreeError::Limit);
                }
                let next = position.after(mv).map_err(|_| TreeError::IllegalMove)?;
                tree.nodes.insert(
                    id,
                    AnalysisNode {
                        dto: node,
                        position: next,
                        ply,
                        rav_depth,
                    },
                );
                parents.push(id);
            }
        }
        if !raw.is_empty() {
            return Err(TreeError::InvalidLink);
        }
        tree.next_id = dto.next_id;
        tree.select(dto.cursor)?;
        tree.bind(record)?;
        Ok(tree)
    }

    pub fn to_dto(&self) -> AnalysisTreeDto {
        AnalysisTreeDto {
            record_version: TREE_VERSION,
            game_id: game_id_text(self.game_id),
            game_hash: self.game_hash,
            cursor: self.cursor,
            next_id: self.next_id,
            nodes: self.nodes.values().map(|node| node.dto.clone()).collect(),
        }
    }

    pub fn to_json(&self) -> Result<Vec<u8>, TreeError> {
        let bytes = serde_json::to_vec(&self.to_dto()).map_err(|_| TreeError::Json)?;
        if bytes.len() > MAX_PORTABLE_BYTES {
            return Err(TreeError::Limit);
        }
        Ok(bytes)
    }

    pub fn root(&self) -> NodeId {
        ROOT_NODE
    }
    pub fn cursor(&self) -> NodeId {
        self.cursor
    }
    pub fn len(&self) -> usize {
        self.nodes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
    pub fn node(&self, id: NodeId) -> Result<&AnalysisNode, TreeError> {
        self.nodes.get(&id).ok_or(TreeError::MissingNode)
    }

    pub fn select(&mut self, id: NodeId) -> Result<(), TreeError> {
        self.node(id)?;
        self.cursor = id;
        Ok(())
    }

    pub fn path_to(&self, mut id: NodeId) -> Result<Vec<NodeId>, TreeError> {
        let mut path = vec![id];
        while let Some(parent) = self.node(id)?.dto.parent {
            path.push(parent);
            id = parent;
        }
        path.reverse();
        Ok(path)
    }

    pub fn add_move(&mut self, mv: Move) -> Result<NodeId, TreeError> {
        let child = self.add_at(self.cursor, mv)?;
        self.cursor = child;
        Ok(child)
    }

    pub(crate) fn add_at(&mut self, parent: NodeId, mv: Move) -> Result<NodeId, TreeError> {
        let head = self.node(parent)?;
        let position = &head.position;
        let uci = position.uci(mv).map_err(|_| TreeError::IllegalMove)?;
        if let Some(child) = self.child_with_uci(parent, &uci)? {
            return Ok(child);
        }
        let rav_depth = head.rav_depth + usize::from(!head.dto.children.is_empty());
        if self.nodes.len() >= MAX_GAME_NODES || rav_depth > MAX_RAV_DEPTH {
            return Err(TreeError::Limit);
        }
        let id = NodeId(self.next_id);
        let next_id = self.next_id.checked_add(1).ok_or(TreeError::Limit)?;
        let san = position.san(mv).map_err(|_| TreeError::IllegalMove)?;
        let next = position.after(mv).map_err(|_| TreeError::IllegalMove)?;
        let ply = head.ply + 1;
        let node = AnalysisNode {
            dto: AnalysisNodeDto {
                id,
                parent: Some(parent),
                children: Vec::new(),
                uci: Some(uci),
                san: Some(san),
                notes: NodeNotes::default(),
            },
            position: next,
            ply,
            rav_depth,
        };
        self.nodes
            .get_mut(&parent)
            .ok_or(TreeError::MissingNode)?
            .dto
            .children
            .push(id);
        self.nodes.insert(id, node);
        self.next_id = next_id;
        Ok(id)
    }

    pub fn set_notes(&mut self, node: NodeId, notes: NodeNotes) -> Result<(), TreeError> {
        if node == ROOT_NODE
            && notes
                .after
                .iter()
                .any(|note| matches!(note, NodeNote::Nag(_)))
        {
            return Err(TreeError::InvalidComment);
        }
        let old = notes_size(&self.node(node)?.dto.notes)?;
        let next = bounded_notes(self.note_bytes - old, notes_size(&notes)?)?;
        self.nodes
            .get_mut(&node)
            .ok_or(TreeError::MissingNode)?
            .dto
            .notes = notes;
        self.note_bytes = next;
        Ok(())
    }

    pub(crate) fn push_before(&mut self, node: NodeId, text: String) -> Result<(), TreeError> {
        let new_total = bounded_notes(self.note_bytes, comment_size(&text)?)?;
        self.nodes
            .get_mut(&node)
            .ok_or(TreeError::MissingNode)?
            .dto
            .notes
            .before
            .push(text);
        self.note_bytes = new_total;
        Ok(())
    }

    pub(crate) fn push_after(&mut self, node: NodeId, note: NodeNote) -> Result<(), TreeError> {
        let size = match &note {
            NodeNote::Comment(text) => comment_size(text)?,
            NodeNote::Nag(_) => size_of::<NodeNote>(),
        };
        let new_total = bounded_notes(self.note_bytes, size)?;
        self.nodes
            .get_mut(&node)
            .ok_or(TreeError::MissingNode)?
            .dto
            .notes
            .after
            .push(note);
        self.note_bytes = new_total;
        Ok(())
    }

    pub fn delete_branch(&mut self, id: NodeId, confirmed: bool) -> Result<(), TreeError> {
        if !confirmed {
            return Err(TreeError::ConfirmationRequired);
        }
        let parent = self.node(id)?.dto.parent.ok_or(TreeError::Mainline)?;
        if self.record_line.contains(&id) {
            return Err(TreeError::Mainline);
        }
        let mut pending = vec![id];
        let mut remove = Vec::new();
        let mut bytes = 0;
        while let Some(next) = pending.pop() {
            let node = self.node(next)?;
            bytes += notes_size(&node.dto.notes)?;
            pending.extend(&node.dto.children);
            remove.push(next);
        }
        self.nodes
            .get_mut(&parent)
            .ok_or(TreeError::MissingNode)?
            .dto
            .children
            .retain(|child| *child != id);
        for node in remove {
            self.nodes.remove(&node);
            if self.cursor == node {
                self.cursor = parent;
            }
        }
        self.note_bytes -= bytes;
        // When a first child is removed a sibling becomes the principal continuation.
        self.refresh_rav_depths()?;
        Ok(())
    }

    pub fn promote_branch(&mut self, id: NodeId) -> Result<(), TreeError> {
        let path = self.path_to(id)?;
        let mut changes = Vec::new();
        for edge in path.windows(2) {
            let parent = self.nodes.get_mut(&edge[0]).ok_or(TreeError::MissingNode)?;
            let place = parent
                .dto
                .children
                .iter()
                .position(|child| *child == edge[1])
                .ok_or(TreeError::InvalidLink)?;
            if place != 0 {
                parent.dto.children[..=place].rotate_right(1);
                changes.push((edge[0], place));
            }
        }
        if let Err(error) = self.refresh_rav_depths() {
            for (parent, place) in changes {
                self.nodes
                    .get_mut(&parent)
                    .ok_or(TreeError::MissingNode)?
                    .dto
                    .children[..=place]
                    .rotate_left(1);
            }
            return Err(error);
        }
        Ok(())
    }

    pub(crate) fn bind(&mut self, record: &RecordedGame) -> Result<(), TreeError> {
        if self.game_id != record.id()
            || self.node(ROOT_NODE)?.position != *record.initial_position()
        {
            return Err(TreeError::WrongGame);
        }
        let mut pinned = BTreeSet::from([ROOT_NODE]);
        let mut id = ROOT_NODE;
        for mv in &record.dto().moves {
            id = self
                .child_with_uci(id, &mv.uci)?
                .ok_or(TreeError::Mainline)?;
            pinned.insert(id);
        }
        self.record_line = pinned;
        self.game_hash = record.hash();
        Ok(())
    }

    pub(crate) fn bound_to(&self, record: &RecordedGame) -> bool {
        self.game_id == record.id() && self.game_hash == record.hash()
    }

    fn child_with_uci(&self, parent: NodeId, uci: &str) -> Result<Option<NodeId>, TreeError> {
        for &child in &self.node(parent)?.dto.children {
            if self.node(child)?.dto.uci.as_deref() == Some(uci) {
                return Ok(Some(child));
            }
        }
        Ok(None)
    }

    fn refresh_rav_depths(&mut self) -> Result<(), TreeError> {
        let mut pending = vec![(ROOT_NODE, 0)];
        let mut depths = Vec::with_capacity(self.nodes.len());
        while let Some((id, depth)) = pending.pop() {
            if depth > MAX_RAV_DEPTH {
                return Err(TreeError::Limit);
            }
            depths.push((id, depth));
            let children = &self.node(id)?.dto.children;
            pending.extend(
                children
                    .iter()
                    .enumerate()
                    .map(|(index, &id)| (id, depth + usize::from(index != 0))),
            );
        }
        for (id, depth) in depths {
            self.nodes
                .get_mut(&id)
                .ok_or(TreeError::MissingNode)?
                .rav_depth = depth;
        }
        Ok(())
    }
}

fn comment_size(text: &str) -> Result<usize, TreeError> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(TreeError::Limit);
    }
    if text.contains('\0') || (text.contains('}') && text.contains(['\r', '\n'])) {
        return Err(TreeError::InvalidComment);
    }
    // Include an entry cost so empty comments are bounded too.
    Ok(text.len() + size_of::<String>())
}

fn notes_size(notes: &NodeNotes) -> Result<usize, TreeError> {
    let mut total = 0;
    for text in &notes.before {
        total = bounded_notes(total, comment_size(text)?)?;
    }
    for note in &notes.after {
        let size = match note {
            NodeNote::Comment(text) => comment_size(text)?,
            NodeNote::Nag(_) => size_of::<NodeNote>(),
        };
        total = bounded_notes(total, size)?;
    }
    Ok(total)
}

fn bounded_notes(previous: usize, additional: usize) -> Result<usize, TreeError> {
    let total = previous.saturating_add(additional);
    if total > MAX_PORTABLE_BYTES {
        Err(TreeError::Limit)
    } else {
        Ok(total)
    }
}
