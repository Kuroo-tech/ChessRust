//! Bounded PGN import and export. Chess legality always comes from the canonical board.

mod lexer;
mod write;
pub use write::PgnExportError;

use std::collections::HashSet;
use std::fmt;

use crate::{
    Action, AnalysisTree, Color, GameCommand, GameId, GameMetadata, GameMode, GameRecordDto,
    GameResult, GameStatus, IndexedStartDto, MAX_GAME_NODES, MAX_PORTABLE_BYTES, MAX_RAV_DEPTH,
    MAX_TAGS, MonotonicMs, MoveProvenance, NodeId, NodeNote, Outcome, Participant, ParticipantKind,
    PgnTag, Position, RECORD_VERSION, ROOT_NODE, RULES_VERSION, RecordError, RecordSource,
    RecordedGame, RecordedMove, ScharnaglIndex, StartSelection, TerminationReason, TreeError,
    Variant, analysis_game, game_id_text,
};

use lexer::{Scanner, Token};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PgnErrorKind {
    Limit,
    Utf8,
    Empty,
    DuplicateGameId,
    InvalidTag,
    DuplicateTag,
    InitialPosition,
    UnexpectedToken,
    UnexpectedEnd,
    MoveNumber,
    InvalidSan,
    InvalidNag,
    InvalidVariation,
    ResultMismatch,
    Tree(TreeError),
    Record(RecordError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PgnError {
    /// One-based game index, relative to the source document.
    pub game: usize,
    /// One-based move index for move errors. Zero denotes the initial position and headers.
    pub ply: u32,
    pub offset: usize,
    pub kind: PgnErrorKind,
}

impl fmt::Display for PgnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "PGN game {}, ply {}, byte {} ({:?})",
            self.game, self.ply, self.offset, self.kind
        )
    }
}

impl std::error::Error for PgnError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportedGame {
    record: RecordedGame,
    tree: AnalysisTree,
}

impl ImportedGame {
    pub fn record(&self) -> &RecordedGame {
        &self.record
    }
    pub fn tree(&self) -> &AnalysisTree {
        &self.tree
    }
    pub fn into_parts(self) -> (RecordedGame, AnalysisTree) {
        (self.record, self.tree)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportedPgn {
    original: Vec<u8>,
    games: Vec<ImportedGame>,
}

impl ImportedPgn {
    pub fn original(&self) -> &[u8] {
        &self.original
    }
    pub fn games(&self) -> &[ImportedGame] {
        &self.games
    }
    pub fn into_games(self) -> Vec<ImportedGame> {
        self.games
    }
}

/// Import is all-or-nothing. The caller supplies stable distinct IDs for games,
/// and no PGN text can grant official match provenance.
pub fn import_pgn(
    bytes: &[u8],
    mut id_for_game: impl FnMut(usize) -> GameId,
) -> Result<ImportedPgn, PgnError> {
    let first_error = |kind| PgnError {
        game: 1,
        ply: 0,
        offset: 0,
        kind,
    };
    if bytes.len() > MAX_PORTABLE_BYTES {
        return Err(first_error(PgnErrorKind::Limit));
    }
    let text = std::str::from_utf8(bytes).map_err(|error| PgnError {
        offset: error.valid_up_to(),
        ..first_error(PgnErrorKind::Utf8)
    })?;
    let mut parser = Parser {
        scanner: Scanner::new(text),
        game: 1,
        remaining: MAX_GAME_NODES,
    };
    let mut ids = HashSet::new();
    let mut games = Vec::new();
    let mut raw_start = 0;
    while parser.scanner.peek().is_some() {
        let offset = parser.scanner.offset;
        if parser.remaining == 0 {
            return Err(parser.error(PgnErrorKind::Limit, 0, offset));
        }
        parser.remaining -= 1;
        let id = id_for_game(parser.game);
        if !ids.insert(id.0) {
            return Err(parser.error(PgnErrorKind::DuplicateGameId, 0, offset));
        }
        games.push(parser.game(text, raw_start, id)?);
        raw_start = parser.scanner.offset;
        parser.game += 1;
    }
    if games.is_empty() {
        return Err(first_error(PgnErrorKind::Empty));
    }
    Ok(ImportedPgn {
        original: bytes.to_vec(),
        games,
    })
}

struct Parser<'a> {
    scanner: Scanner<'a>,
    game: usize,
    remaining: usize,
}

#[derive(Clone, Copy)]
struct Line {
    current: NodeId,
    moved: bool,
    pending_number: bool,
}

impl Line {
    fn from(current: NodeId) -> Self {
        Self {
            current,
            moved: false,
            pending_number: false,
        }
    }
}

impl<'a> Parser<'a> {
    fn error(&self, kind: PgnErrorKind, ply: u32, offset: usize) -> PgnError {
        PgnError {
            game: self.game,
            ply,
            offset,
            kind,
        }
    }

    fn spend_entry(&mut self, ply: u32, offset: usize) -> Result<(), PgnError> {
        self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or_else(|| self.error(PgnErrorKind::Limit, ply, offset))?;
        Ok(())
    }

    fn token(&mut self, ply: u32) -> Result<(usize, Token<'a>), PgnError> {
        self.scanner.peek();
        let offset = self.scanner.offset;
        let token = self
            .scanner
            .next()
            .map_err(|kind| self.error(kind, ply, offset))?
            .ok_or_else(|| self.error(PgnErrorKind::UnexpectedEnd, ply, self.scanner.offset))?;
        Ok((offset, token))
    }

    fn game(
        &mut self,
        source: &str,
        raw_start: usize,
        id: GameId,
    ) -> Result<ImportedGame, PgnError> {
        let mut tags = Vec::new();
        let mut names = HashSet::new();
        let mut leading = Vec::new();
        while matches!(self.scanner.peek(), Some(b'[' | b'{' | b';')) {
            let (offset, token) = self.token(0)?;
            self.spend_entry(0, offset)?;
            match token {
                Token::Tag(tag) => {
                    if tags.len() == MAX_TAGS {
                        return Err(self.error(PgnErrorKind::Limit, 0, offset));
                    }
                    if !names.insert(tag.name.clone()) {
                        return Err(self.error(PgnErrorKind::DuplicateTag, 0, offset));
                    }
                    tags.push(tag);
                }
                Token::Comment(text) => {
                    if leading.len() >= MAX_GAME_NODES {
                        return Err(self.error(PgnErrorKind::Limit, 0, offset));
                    }
                    leading.push(text);
                }
                _ => return Err(self.error(PgnErrorKind::UnexpectedToken, 0, offset)),
            }
        }
        let (initial, indexed_start) =
            parse_initial(&tags).map_err(|kind| self.error(kind, 0, raw_start))?;
        let mut tree = AnalysisTree::unbound(id, initial.clone());
        let mut mainline = analysis_game(id, &initial)
            .map_err(|error| self.error(PgnErrorKind::Record(error), 0, raw_start))?;
        let mut moves = Vec::new();
        for text in leading {
            tree.push_before(ROOT_NODE, text.to_owned())
                .map_err(|error| self.error(PgnErrorKind::Tree(error), 0, raw_start))?;
        }
        let mut stack = Vec::new();
        let mut line = Line::from(ROOT_NODE);
        let mut pending = Vec::new();
        let outcome = loop {
            let parent = tree
                .node(line.current)
                .map_err(|error| self.error(PgnErrorKind::Tree(error), 0, self.scanner.offset))?;
            let ply = parent.ply() + 1;
            let (offset, token) = self.token(ply)?;
            if matches!(token, Token::Comment(_) | Token::Nag(_) | Token::Atom(_)) {
                self.spend_entry(ply, offset)?;
            }
            let tree_error = |error| PgnError {
                game: self.game,
                ply,
                offset,
                kind: PgnErrorKind::Tree(error),
            };
            match token {
                Token::Comment(text) if !line.moved || line.pending_number => {
                    if pending.len() >= MAX_GAME_NODES {
                        return Err(self.error(PgnErrorKind::Limit, ply, offset));
                    }
                    pending.push(text);
                }
                Token::Comment(text) => tree
                    .push_after(line.current, NodeNote::Comment(text.to_owned()))
                    .map_err(tree_error)?,
                Token::Nag(nag) if line.moved && !line.pending_number => {
                    tree.push_after(line.current, NodeNote::Nag(nag))
                        .map_err(tree_error)?;
                }
                Token::Atom(glyph) if glyph.starts_with(['!', '?']) => {
                    let nag = glyph_nag(glyph)
                        .filter(|_| line.moved && !line.pending_number)
                        .ok_or_else(|| self.error(PgnErrorKind::InvalidNag, ply, offset))?;
                    tree.push_after(line.current, NodeNote::Nag(nag))
                        .map_err(tree_error)?;
                }
                Token::Number(number, dots) => {
                    let position = parent.position();
                    if line.pending_number
                        || number != position.fullmove_number()
                        || dots
                            != if position.side_to_move() == Color::White {
                                1
                            } else {
                                3
                            }
                    {
                        return Err(self.error(PgnErrorKind::MoveNumber, ply, offset));
                    }
                    line.pending_number = true;
                }
                Token::Open => {
                    if line.pending_number || !line.moved {
                        return Err(self.error(PgnErrorKind::InvalidVariation, ply, offset));
                    }
                    if stack.len() >= MAX_RAV_DEPTH {
                        return Err(self.error(PgnErrorKind::Limit, ply, offset));
                    }
                    let from = parent
                        .dto()
                        .parent
                        .ok_or_else(|| self.error(PgnErrorKind::InvalidVariation, ply, offset))?;
                    stack.push(line);
                    line = Line::from(from);
                }
                Token::Close => {
                    if line.pending_number || !line.moved {
                        return Err(self.error(PgnErrorKind::InvalidVariation, ply, offset));
                    }
                    line = stack
                        .pop()
                        .ok_or_else(|| self.error(PgnErrorKind::InvalidVariation, ply, offset))?;
                }
                Token::Atom(result) if parse_result(result).is_some() => {
                    if !stack.is_empty() || line.pending_number {
                        return Err(self.error(PgnErrorKind::InvalidVariation, ply, offset));
                    }
                    let result = parse_result(result)
                        .ok_or_else(|| self.error(PgnErrorKind::ResultMismatch, ply, offset))?;
                    if tag(&tags, "Result").is_some_and(|value| parse_result(value) != Some(result))
                    {
                        return Err(self.error(PgnErrorKind::ResultMismatch, ply, offset));
                    }
                    for text in pending.drain(..) {
                        tree.push_before(ROOT_NODE, text.to_owned())
                            .map_err(tree_error)?;
                    }
                    break match mainline.status() {
                        GameStatus::Finished(outcome) if outcome.result == result => outcome,
                        GameStatus::Finished(_) => {
                            return Err(self.error(PgnErrorKind::ResultMismatch, ply, offset));
                        }
                        _ => Outcome {
                            result,
                            reason: TerminationReason::Imported,
                        },
                    };
                }
                Token::Atom(atom) => {
                    let (san, nag) = split_san(atom)
                        .ok_or_else(|| self.error(PgnErrorKind::InvalidNag, ply, offset))?;
                    let mv = parent
                        .position()
                        .parse_san(san)
                        .map_err(|_| self.error(PgnErrorKind::InvalidSan, ply, offset))?;
                    let child = tree.add_at(line.current, mv).map_err(tree_error)?;
                    for text in pending.drain(..) {
                        tree.push_before(child, text.to_owned())
                            .map_err(tree_error)?;
                    }
                    if let Some(nag) = nag {
                        tree.push_after(child, NodeNote::Nag(nag))
                            .map_err(tree_error)?;
                    }
                    if stack.is_empty() {
                        mainline
                            .apply(GameCommand {
                                game_id: id,
                                expected_revision: mainline.revision(),
                                now: MonotonicMs(0),
                                action: Action::Play {
                                    mv,
                                    provenance: MoveProvenance::Human,
                                },
                            })
                            .map_err(|_| self.error(PgnErrorKind::InvalidSan, ply, offset))?;
                        let uci = tree
                            .node(child)
                            .map_err(tree_error)?
                            .dto()
                            .uci
                            .clone()
                            .ok_or_else(|| self.error(PgnErrorKind::InvalidSan, ply, offset))?;
                        moves.push(RecordedMove {
                            uci,
                            provenance: MoveProvenance::Human,
                            clock_after_ms: None,
                        });
                    }
                    line = Line {
                        current: child,
                        moved: true,
                        pending_number: false,
                    };
                }
                Token::Nag(_) => return Err(self.error(PgnErrorKind::InvalidNag, ply, offset)),
                Token::Tag(_) => {
                    return Err(self.error(PgnErrorKind::UnexpectedToken, ply, offset));
                }
            }
        };
        while matches!(self.scanner.peek(), Some(b'{' | b';')) {
            let (offset, token) = self.token(0)?;
            if let Token::Comment(text) = token {
                self.spend_entry(0, offset)?;
                tree.push_after(ROOT_NODE, NodeNote::Comment(text.to_owned()))
                    .map_err(|error| self.error(PgnErrorKind::Tree(error), 0, offset))?;
            }
        }
        let metadata = GameMetadata {
            participants: Some(["White", "Black"].map(|side| Participant {
                kind: ParticipantKind::Imported,
                label: tag(&tags, side).map(str::to_owned),
            })),
            ..GameMetadata::default()
        };
        let record = RecordedGame::checked(GameRecordDto {
            record_version: RECORD_VERSION,
            id: game_id_text(id),
            revision: 0,
            rules_version: RULES_VERSION,
            variant: initial.variant(),
            indexed_start,
            initial_fen: initial.to_string(),
            source: RecordSource::ImportedPgn,
            mode: GameMode::Casual,
            time_control: None,
            metadata,
            tags,
            moves,
            outcome,
            original_pgn: Some(source[raw_start..self.scanner.offset].to_owned()),
        })
        .map_err(|error| self.error(PgnErrorKind::Record(error), 0, raw_start))?;
        tree.bind(&record)
            .map_err(|error| self.error(PgnErrorKind::Tree(error), 0, raw_start))?;
        Ok(ImportedGame { record, tree })
    }
}

fn parse_initial(tags: &[PgnTag]) -> Result<(Position, Option<IndexedStartDto>), PgnErrorKind> {
    let error = PgnErrorKind::InitialPosition;
    let variant = match tag(tags, "Variant") {
        None | Some("Standard") => Variant::Standard,
        Some("Chess960") => Variant::Chess960,
        _ => return Err(error),
    };
    let initial = match (tag(tags, "SetUp"), tag(tags, "FEN"), variant) {
        (None | Some("0"), None, Variant::Standard) => Position::default(),
        (Some("1"), Some(fen), _) => Position::from_variant_fen(variant, fen).map_err(|_| error)?,
        _ => return Err(error),
    };
    let start = tag(tags, "Chess960Index")
        .map(|value| {
            let idx = value.parse::<u16>().map_err(|_| error)?;
            let index = ScharnaglIndex::new(idx).map_err(|_| error)?;
            if initial.scharnagl_index() != Some(index) {
                return Err(error);
            }
            Ok(IndexedStartDto {
                index: idx,
                selection: StartSelection::Explicit,
            })
        })
        .transpose()?;
    Ok((initial, start))
}

pub(super) fn tag<'a>(tags: &'a [PgnTag], name: &str) -> Option<&'a str> {
    tags.iter()
        .find(|tag| tag.name == name)
        .map(|tag| tag.value.as_str())
}

pub(super) fn parse_result(value: &str) -> Option<GameResult> {
    match value {
        "1-0" => Some(GameResult::Win(Color::White)),
        "0-1" => Some(GameResult::Win(Color::Black)),
        "1/2-1/2" => Some(GameResult::Draw),
        "*" => Some(GameResult::Unfinished),
        _ => None,
    }
}

fn glyph_nag(glyph: &str) -> Option<u8> {
    match glyph {
        "!" => Some(1),
        "?" => Some(2),
        "!!" => Some(3),
        "??" => Some(4),
        "!?" => Some(5),
        "?!" => Some(6),
        _ => None,
    }
}

fn split_san(atom: &str) -> Option<(&str, Option<u8>)> {
    let san = atom.trim_end_matches(['!', '?']);
    if san.len() == atom.len() {
        Some((san, None))
    } else {
        glyph_nag(&atom[san.len()..]).map(|nag| (san, Some(nag)))
    }
}
