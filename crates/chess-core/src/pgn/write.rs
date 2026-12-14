use std::fmt::{self, Write as _};

use crate::{
    Action, AnalysisTree, Color, GameCommand, GameResult, GameStatus, MAX_PORTABLE_BYTES,
    MonotonicMs, MoveProvenance, NodeId, NodeNote, PgnTag, Position, ROOT_NODE, RecordedGame,
    TreeError, Variant, analysis_game,
};

use super::tag;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PgnExportError {
    Limit,
    IllegalMainline,
    Tree(TreeError),
}

impl fmt::Display for PgnExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot export PGN ({self:?})")
    }
}

impl std::error::Error for PgnExportError {}

impl From<TreeError> for PgnExportError {
    fn from(error: TreeError) -> Self {
        Self::Tree(error)
    }
}

impl From<fmt::Error> for PgnExportError {
    fn from(_: fmt::Error) -> Self {
        Self::Limit
    }
}

impl RecordedGame {
    /// Export the immutable mainline with canonical tags and SAN.
    pub fn export_canonical_pgn(&self) -> Result<String, PgnExportError> {
        AnalysisTree::from_record(self)?.export_annotated_pgn(self)
    }
}

impl AnalysisTree {
    /// Export this analysis copy. A promoted line gets its own result from replay.
    pub fn export_annotated_pgn(&self, record: &RecordedGame) -> Result<String, PgnExportError> {
        if !self.belongs_to(record) {
            return Err(TreeError::WrongGame.into());
        }
        let result = result_text(principal_result(self, record)?);
        let mut out = LimitedText::default();
        write_tags(record, result, &mut out)?;

        let root = self.node(ROOT_NODE)?.dto();
        for comment in &root.notes.before {
            out.comment(comment)?;
        }
        if let Some(&first) = root.children.first() {
            write_line(self, ROOT_NODE, first, true, &mut out)?;
        }
        write!(out, "{result}")?;
        for note in &root.notes.after {
            out.note(note)?;
        }
        writeln!(out)?;
        Ok(out.0)
    }
}

fn principal_result(
    tree: &AnalysisTree,
    record: &RecordedGame,
) -> Result<GameResult, PgnExportError> {
    let mut id = ROOT_NODE;
    let mut principal = Vec::new();
    while let Some(&child) = tree.node(id)?.dto().children.first() {
        let uci = tree
            .node(child)?
            .dto()
            .uci
            .as_deref()
            .ok_or(TreeError::IllegalMove)?;
        principal.push(uci);
        id = child;
    }
    if principal
        .iter()
        .copied()
        .eq(record.dto().moves.iter().map(|mv| mv.uci.as_str()))
    {
        return Ok(record.dto().outcome.result);
    }
    let mut game = analysis_game(record.id(), record.initial_position())
        .map_err(|_| PgnExportError::IllegalMainline)?;
    for uci in principal {
        let mv = game
            .position()
            .parse_uci(uci)
            .map_err(|_| PgnExportError::IllegalMainline)?;
        game.apply(GameCommand {
            game_id: record.id(),
            expected_revision: game.revision(),
            now: MonotonicMs(0),
            action: Action::Play {
                mv,
                provenance: MoveProvenance::Human,
            },
        })
        .map_err(|_| PgnExportError::IllegalMainline)?;
    }
    Ok(match game.status() {
        GameStatus::Finished(outcome) => outcome.result,
        _ => GameResult::Unfinished,
    })
}

fn write_tags(record: &RecordedGame, result: &str, out: &mut LimitedText) -> fmt::Result {
    let dto = record.dto();
    for PgnTag { name, value } in &dto.tags {
        if !matches!(
            name.as_str(),
            "Result" | "Variant" | "SetUp" | "FEN" | "Chess960Index"
        ) {
            out.tag(name, value)?;
        }
    }
    if let Some(sides) = &dto.metadata.participants {
        for (name, side) in ["White", "Black"].into_iter().zip(sides) {
            if tag(&dto.tags, name).is_none()
                && let Some(label) = &side.label
            {
                out.tag(name, label)?;
            }
        }
    }
    if let Some(control) = dto.time_control
        && tag(&dto.tags, "TimeControl").is_none()
        && control.base_ms.is_multiple_of(1000)
        && control.increment_ms.is_multiple_of(1000)
    {
        out.tag(
            "TimeControl",
            &format!("{}+{}", control.base_ms / 1000, control.increment_ms / 1000),
        )?;
    }
    if dto.variant == Variant::Chess960 {
        out.tag("Variant", "Chess960")?;
    } else if tag(&dto.tags, "Variant").is_some() {
        out.tag("Variant", "Standard")?;
    }
    if dto.variant == Variant::Chess960
        || record.initial_position() != &Position::default()
        || tag(&dto.tags, "SetUp") == Some("1")
    {
        out.tag("SetUp", "1")?;
        out.tag("FEN", &dto.initial_fen)?;
        if let Some(index) = dto.indexed_start {
            out.tag("Chess960Index", &index.index.to_string())?;
        }
    }
    out.tag("Result", result)?;
    writeln!(out)
}

fn write_line(
    tree: &AnalysisTree,
    mut parent: NodeId,
    mut current: NodeId,
    mut include_siblings: bool,
    out: &mut LimitedText,
) -> Result<(), PgnExportError> {
    // Recursion tracks nested RAVs only. The length of the principal or variation line
    // does not add stack frames. The tree validates and bounds RAV depth independently.
    loop {
        let before = tree.node(parent)?;
        let node = tree.node(current)?.dto();
        let dots = if before.position().side_to_move() == Color::White {
            "."
        } else {
            "..."
        };
        write!(out, "{}{dots} ", before.position().fullmove_number())?;
        for comment in &node.notes.before {
            out.comment(comment)?;
        }
        write!(
            out,
            "{} ",
            node.san.as_deref().ok_or(TreeError::IllegalMove)?
        )?;
        for note in &node.notes.after {
            out.note(note)?;
        }
        if include_siblings {
            for &sibling in before.dto().children.iter().skip(1) {
                write!(out, "(")?;
                write_line(tree, parent, sibling, false, out)?;
                write!(out, ") ")?;
            }
        }
        let Some(&next) = node.children.first() else {
            return Ok(());
        };
        parent = current;
        current = next;
        include_siblings = true;
    }
}

fn result_text(result: GameResult) -> &'static str {
    match result {
        GameResult::Win(Color::White) => "1-0",
        GameResult::Win(Color::Black) => "0-1",
        GameResult::Draw => "1/2-1/2",
        GameResult::Unfinished => "*",
    }
}

#[derive(Default)]
struct LimitedText(String);

impl fmt::Write for LimitedText {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if text.len() > MAX_PORTABLE_BYTES - self.0.len() {
            return Err(fmt::Error);
        }
        self.0.push_str(text);
        Ok(())
    }
}

impl LimitedText {
    fn tag(&mut self, name: &str, value: &str) -> fmt::Result {
        write!(self, "[{name} \"")?;
        for ch in value.chars() {
            if matches!(ch, '\\' | '"') {
                self.write_char('\\')?;
            }
            self.write_char(ch)?;
        }
        writeln!(self, "\"]")
    }

    fn comment(&mut self, text: &str) -> fmt::Result {
        if text.contains('}') {
            writeln!(self, " ;{text}")
        } else {
            write!(self, " {{{text}}} ")
        }
    }

    fn note(&mut self, note: &NodeNote) -> fmt::Result {
        match note {
            NodeNote::Comment(text) => self.comment(text),
            NodeNote::Nag(nag) => write!(self, " ${nag} "),
        }
    }
}
