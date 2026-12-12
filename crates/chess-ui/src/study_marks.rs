use chess_core::{AnalysisTree, NodeId, NodeNote, RecordedGame};
use chess_store::records::{Data, Record};
use chess_ui::interaction::{BoardInteraction, Ink, MARK_LIMIT, Mark};
use leptos::{prelude::*, task::spawn_local};

const PREFIX: &str = "[%chessrust-marks ";
const PENDING: &str = "Loading study annotations";
const SAVING: &str = "Saving study annotations";

pub(crate) fn mount(
    game: RecordedGame,
    base: AnalysisTree,
    node: NodeId,
    input: RwSignal<BoardInteraction>,
) -> (Callback<Vec<Mark>>, Signal<&'static str>) {
    let id = format!("marks-{}", game.dto().id);
    let saved = RwSignal::new(None::<(Option<u64>, AnalysisTree)>);
    let status = RwSignal::new(PENDING);
    let source = StoredValue::new((id, game));
    let read = async move {
        let id = source.with_value(|(id, _)| id.clone());
        let current = chess_store::web::load_study_tree(&id).await;
        let loaded = match current {
            Ok(None) => Some((None, base)),
            Ok(Some(Record {
                data: Data::AnalysisTree(dto),
                revision,
                ..
            })) => source
                .try_with_value(|(_, game)| AnalysisTree::from_dto(game, dto).ok())
                .flatten()
                .map(|tree| (Some(revision), tree)),
            _ => None,
        };
        let Some((revision, tree)) = loaded else {
            status.try_set("Could not open saved study annotations");
            return;
        };
        let Ok(current_node) = tree.node(node) else {
            status.try_set("Could not find the study node");
            return;
        };
        let marks = read_marks(&current_node.dto().notes.after);
        input.try_update(|input| {
            if input.marks().is_empty() {
                input.replace_marks(marks);
            }
        });
        saved.try_set(Some((revision, tree)));
        status.try_set("");
    };
    spawn_local(read);
    let save = Callback::new(move |marks: Vec<Mark>| {
        if matches!(status.get_untracked(), PENDING | SAVING) {
            return;
        }
        let Some((revision, mut tree)) = saved.get_untracked() else {
            return;
        };
        let Ok(current) = tree.node(node) else {
            return;
        };
        let mut notes = current.dto().notes.clone();
        replace_marks(&mut notes.after, &marks);
        let Some(next) = revision.map_or(Some(0), |n| n.checked_add(1)) else {
            return;
        };
        if tree.set_notes(node, notes).is_err() {
            status.set("Could not save study annotations");
            return;
        }
        let (id, game) = source.get_value();
        let record = Record {
            id,
            revision: next,
            data: Data::AnalysisTree(tree.to_dto()),
        };
        status.set(SAVING);
        spawn_local(async move {
            if chess_store::web::save_study_tree(game.dto(), record, revision)
                .await
                .is_ok()
            {
                saved.try_set(Some((Some(next), tree)));
                status.try_set("Study annotations saved");
            } else {
                status.try_set("Save failed. Reopen this replay to load the latest saved tree.");
            }
        });
    });
    (save, status.into())
}

pub(crate) fn replace_marks(notes: &mut Vec<NodeNote>, marks: &[Mark]) {
    notes.retain(|note| !is_mark(note));
    if !marks.is_empty() {
        notes.push(NodeNote::Comment(write_marks(marks)));
    }
}

pub(crate) fn is_mark(note: &NodeNote) -> bool {
    matches!(note, NodeNote::Comment(text) if text.starts_with(PREFIX))
}

fn write_marks(marks: &[Mark]) -> String {
    use std::fmt::Write;
    let mut out = PREFIX.to_owned();
    for mark in marks.iter().take(MARK_LIMIT) {
        let color = match mark.ink {
            Ink::Green => 'G',
            Ink::Gold => 'Y',
            Ink::Blue => 'B',
            Ink::Red => 'R',
        };
        let _ = write!(out, "{color}{}{} ", mark.from, mark.to);
    }
    out.push(']');
    out
}

pub(crate) fn read_marks(notes: &[NodeNote]) -> Vec<Mark> {
    notes
        .iter()
        .find_map(|note| {
            let NodeNote::Comment(text) = note else {
                return None;
            };
            let encoded = text.strip_prefix(PREFIX)?.strip_suffix(']')?;
            Some(
                encoded
                    .split_ascii_whitespace()
                    .take(MARK_LIMIT)
                    .filter_map(|token| {
                        let ink = match token.as_bytes().first()? {
                            b'G' => Ink::Green,
                            b'Y' => Ink::Gold,
                            b'B' => Ink::Blue,
                            b'R' => Ink::Red,
                            _ => return None,
                        };
                        if token.len() != 5 {
                            return None;
                        }
                        Some(Mark {
                            ink,
                            from: token.get(1..3)?.parse().ok()?,
                            to: token.get(3..5)?.parse().ok()?,
                        })
                    })
                    .collect(),
            )
        })
        .unwrap_or_default()
}
