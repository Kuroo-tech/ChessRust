//! Translates input to bound move requests. Board and clock mutation stay in chess-core.

use chess_core::{
    Action, ChessGame, Color, GameCommand, GameError, GameEvent, GameId, GameStatus,
    GameTransition, MonotonicMs, Move, MoveProvenance, Piece, Position, Promotion, Revision,
    Square, Variant,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContextKey {
    pub game: GameId,
    pub revision: Revision,
    pub variant: Variant,
}

impl ContextKey {
    pub fn for_game(game: &ChessGame) -> Self {
        Self {
            game: game.id(),
            revision: game.revision(),
            variant: game.variant(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Inspect,
    Analysis,
    Hotseat,
    Practice(Color),
    Realtime(Color),
    Correspondence(Color),
}

#[derive(Clone, Copy)]
pub struct BoardContext<'a> {
    pub key: ContextKey,
    pub position: &'a Position,
    pub mode: Mode,
    pub available: bool,
}

impl BoardContext<'_> {
    fn side(self) -> Color {
        match self.mode {
            Mode::Practice(side) | Mode::Realtime(side) | Mode::Correspondence(side) => side,
            _ => self.position.side_to_move(),
        }
    }

    fn turn(self) -> bool {
        self.side() == self.position.side_to_move()
    }

    fn owns(self, square: Square) -> bool {
        self.position
            .piece_at(square)
            .is_some_and(|(side, _)| side == self.side())
    }

    fn can_queue(self) -> bool {
        self.available && matches!(self.mode, Mode::Practice(_) | Mode::Realtime(_))
    }

    fn bind(self, mv: Move) -> MoveRequest {
        MoveRequest {
            key: self.key,
            mv,
            mode: self.mode,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MoveRequest {
    pub key: ContextKey,
    pub mv: Move,
    mode: Mode,
}

impl MoveRequest {
    pub fn apply_local(
        self,
        game: &mut ChessGame,
        now: MonotonicMs,
    ) -> Result<GameTransition, GameError> {
        if game.is_ranked()
            || !matches!(self.mode, Mode::Practice(_) | Mode::Hotseat)
            || self.key.variant != game.variant()
            || matches!(self.mode, Mode::Practice(side) if side != game.position().side_to_move())
        {
            return Err(GameError::InvalidState);
        }
        game.apply(GameCommand {
            game_id: self.key.game,
            expected_revision: self.key.revision,
            now,
            action: Action::Play {
                mv: self.mv,
                provenance: MoveProvenance::Human,
            },
        })
    }

    /// The transport supplies normal command identity, authentication and delivery.
    pub fn authority_intent(self) -> Option<(ContextKey, Move)> {
        matches!(self.mode, Mode::Realtime(_) | Mode::Correspondence(_))
            .then_some((self.key, self.mv))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Ink {
    #[default]
    Green,
    Gold,
    Blue,
    Red,
}

impl Ink {
    pub const ALL: [Self; 4] = [Self::Green, Self::Gold, Self::Blue, Self::Red];

    pub fn label(self) -> &'static str {
        match self {
            Self::Green => "Green",
            Self::Gold => "Gold",
            Self::Blue => "Blue",
            Self::Red => "Red",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Mark {
    pub from: Square,
    pub to: Square,
    pub ink: Ink,
}

pub const MARK_LIMIT: usize = 64;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DrawTool {
    #[default]
    Move,
    Arrow,
    Square,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Button {
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub id: i32,
    pub square: Option<Square>,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct PointerBinding {
    pub button: Button,
    pub touch: bool,
    pub modifier_draw: bool,
    pub ink_override: Option<Ink>,
}

#[derive(Clone, Copy, Debug)]
struct Gesture {
    start: Pointer,
    from: Square,
    key: ContextKey,
    threshold: f64,
    crossed: bool,
    movable: bool,
    hover: Option<Square>,
    draw: Option<(DrawTool, Ink)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Premove {
    request: MoveRequest,
    from: Square,
    to: Square,
    piece: (Color, Piece),
    acknowledged: Option<Revision>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PendingPromotion {
    key: ContextKey,
    mode: Mode,
    from: Square,
    to: Square,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Feedback {
    #[default]
    None,
    Invalid,
    PremoveQueued,
    PremoveCancelled,
    MarkLimit,
}

#[derive(Default)]
pub struct BoardInteraction {
    selected: Option<Square>,
    gesture: Option<Gesture>,
    promotion: Option<PendingPromotion>,
    premove: Option<Premove>,
    marks: Vec<Mark>,
    draw_start: Option<Square>,
    tool: DrawTool,
    ink: Ink,
    retain_marks: bool,
    premove_enabled: bool,
    feedback: Feedback,
}

impl BoardInteraction {
    pub fn selected(&self) -> Option<Square> {
        self.selected.or(self.draw_start)
    }
    pub fn tool(&self) -> DrawTool {
        self.tool
    }
    pub fn ink(&self) -> Ink {
        self.ink
    }
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }
    pub fn feedback(&self) -> Feedback {
        self.feedback
    }
    pub fn promotion_target(&self) -> Option<Square> {
        self.promotion.map(|p| p.to)
    }
    pub fn queued_squares(&self) -> Option<(Square, Square)> {
        self.premove.map(|p| (p.from, p.to))
    }
    pub fn captured_pointer(&self) -> Option<i32> {
        self.gesture.map(|g| g.start.id)
    }

    pub fn set_tool(&mut self, tool: DrawTool) {
        self.cancel_gesture();
        self.tool = tool;
    }

    pub fn set_ink(&mut self, ink: Ink) {
        self.ink = ink;
    }
    pub fn set_retain_marks(&mut self, retain: bool) {
        self.retain_marks = retain;
    }
    pub fn set_premove_enabled(&mut self, enabled: bool) {
        self.premove_enabled = enabled;
        if !enabled {
            self.cancel_premove();
        }
    }

    pub fn replace_marks(&mut self, marks: impl IntoIterator<Item = Mark>) {
        self.marks.clear();
        for mark in marks.into_iter().take(MARK_LIMIT) {
            if !self.marks.contains(&mark) {
                self.marks.push(mark);
            }
        }
    }

    pub fn clear_marks(&mut self) {
        self.marks.clear();
        self.draw_start = None;
    }

    fn toggle_mark(&mut self, mark: Mark) {
        self.feedback = Feedback::None;
        if let Some(index) = self.marks.iter().position(|existing| *existing == mark) {
            self.marks.remove(index);
        } else if self.marks.len() < MARK_LIMIT {
            self.marks.push(mark);
        } else {
            self.feedback = Feedback::MarkLimit;
        }
    }

    pub fn cancel_premove(&mut self) {
        if self.premove.take().is_some() {
            self.feedback = Feedback::PremoveCancelled;
        }
    }

    pub fn cancel_gesture(&mut self) {
        self.gesture = None;
        self.promotion = None;
        self.selected = None;
        self.draw_start = None;
    }

    pub fn cancel_pointer(&mut self, id: i32) {
        if self.captured_pointer() == Some(id) {
            self.gesture = None;
        }
    }

    /// A new position/context invalidates active gestures. Acknowledgement is a
    /// separate input so rendering a predicted position cannot trigger a premove.
    pub fn position_changed(&mut self, accepted_move: bool) {
        self.cancel_gesture();
        if !accepted_move || !self.retain_marks {
            self.clear_marks();
        }
        if !accepted_move {
            self.cancel_premove();
        }
    }

    pub fn down(&mut self, ctx: BoardContext<'_>, point: Pointer, binding: PointerBinding) -> bool {
        let Some(from) = point.square else {
            return false;
        };
        if self.gesture.is_some() || self.promotion.is_some() {
            return false;
        }
        let tool = match (binding.button, self.tool, binding.modifier_draw) {
            (Button::Secondary, _, _) | (_, DrawTool::Move, true) => DrawTool::Arrow,
            (_, tool, _) => tool,
        };
        self.gesture = Some(Gesture {
            start: point,
            from,
            key: ctx.key,
            threshold: if binding.touch { 8.0 } else { 4.0 },
            crossed: false,
            movable: ctx.mode != Mode::Inspect
                && ctx.available
                && ctx.owns(from)
                && (ctx.turn() || self.premove_enabled && ctx.can_queue()),
            hover: point.square,
            draw: (tool != DrawTool::Move)
                .then_some((tool, binding.ink_override.unwrap_or(self.ink))),
        });
        true
    }

    pub fn motion(&mut self, point: Pointer) {
        if let Some(gesture) = self.gesture.as_mut().filter(|g| g.start.id == point.id) {
            let x = gesture.start.x - point.x;
            let y = gesture.start.y - point.y;
            gesture.crossed |= x * x + y * y >= gesture.threshold * gesture.threshold;
            gesture.hover = point.square;
        }
    }

    pub fn drag_squares(&self) -> Option<(Square, Option<Square>)> {
        let gesture = self
            .gesture
            .filter(|g| g.crossed && g.movable && g.draw.is_none())?;
        Some((gesture.from, gesture.hover))
    }

    pub fn mark_preview(&self) -> Option<Mark> {
        let gesture = self.gesture.filter(|g| g.crossed)?;
        let (tool, ink) = gesture.draw?;
        let hover = gesture.hover?;
        Some(Mark {
            from: gesture.from,
            to: if tool == DrawTool::Square {
                gesture.from
            } else {
                hover
            },
            ink,
        })
    }

    pub fn up(&mut self, ctx: BoardContext<'_>, point: Pointer) -> Option<MoveRequest> {
        if self.captured_pointer() != Some(point.id) {
            return None;
        }
        self.motion(point);
        let gesture = self.gesture.take()?;
        let to = point.square?;
        if gesture.key != ctx.key {
            return None;
        }
        if let Some((tool, ink)) = gesture.draw {
            let end = if tool == DrawTool::Square || !gesture.crossed {
                gesture.from
            } else {
                to
            };
            self.toggle_mark(Mark {
                from: gesture.from,
                to: end,
                ink,
            });
            return None;
        }
        if gesture.crossed && gesture.from != to {
            if gesture.movable {
                return self.destination(ctx, gesture.from, to);
            }
            return None;
        }
        self.activate(ctx, gesture.from)
    }

    pub fn activate(&mut self, ctx: BoardContext<'_>, square: Square) -> Option<MoveRequest> {
        if self.gesture.is_some() || self.promotion.is_some() {
            return None;
        }
        self.feedback = Feedback::None;
        if self.tool != DrawTool::Move {
            let mark = |from| Mark {
                from,
                to: square,
                ink: self.ink,
            };
            if self.tool == DrawTool::Square {
                self.toggle_mark(mark(square));
            } else if let Some(from) = self.draw_start.take() {
                self.toggle_mark(mark(from));
            } else {
                self.draw_start = Some(square);
            }
            return None;
        }
        if ctx.mode == Mode::Inspect {
            self.selected = (self.selected != Some(square)).then_some(square);
            return None;
        }
        if !(ctx.available && (ctx.turn() || self.premove_enabled && ctx.can_queue())) {
            return None;
        }
        if let Some(from) = self.selected {
            if from == square {
                self.selected = None;
            } else if ctx.owns(square) && castle_target(ctx, from, square).is_none() {
                self.selected = Some(square);
            } else {
                return self.destination(ctx, from, square);
            }
        } else if ctx.owns(square) {
            self.selected = Some(square);
        }
        None
    }

    fn destination(
        &mut self,
        ctx: BoardContext<'_>,
        from: Square,
        to: Square,
    ) -> Option<MoveRequest> {
        let (color, piece) = ctx.position.piece_at(from)?;
        if !(ctx.available
            && color == ctx.side()
            && (ctx.turn() || self.premove_enabled && ctx.can_queue()))
        {
            return None;
        }
        let castle = castle_target(ctx, from, to);
        if piece == Piece::Pawn && to.rank() as usize == if color == Color::White { 7 } else { 0 } {
            let probe = Move::Promotion {
                from,
                to,
                piece: Promotion::Queen,
            };
            if Self::valid(ctx, from, to, piece, probe) {
                self.promotion = Some(PendingPromotion {
                    key: ctx.key,
                    mode: ctx.mode,
                    from,
                    to,
                });
                self.selected = None;
            } else {
                self.feedback = Feedback::Invalid;
            }
            return None;
        }
        let mv = castle.unwrap_or(Move::Ordinary { from, to });
        if !Self::valid(ctx, from, to, piece, mv) {
            self.feedback = Feedback::Invalid;
            return None;
        }
        self.admit(ctx, from, to, (color, piece), mv)
    }

    pub fn promote(&mut self, ctx: BoardContext<'_>, promotion: Promotion) -> Option<MoveRequest> {
        let p = self.promotion.take()?;
        let expected = (ctx.side(), Piece::Pawn);
        let mv = Move::Promotion {
            from: p.from,
            to: p.to,
            piece: promotion,
        };
        let allowed = ctx.available && (ctx.turn() || self.premove_enabled && ctx.can_queue());
        if !allowed
            || p.key != ctx.key
            || p.mode != ctx.mode
            || ctx.position.piece_at(p.from) != Some(expected)
            || !Self::valid(ctx, p.from, p.to, Piece::Pawn, mv)
        {
            self.feedback = Feedback::Invalid;
            return None;
        }
        self.admit(ctx, p.from, p.to, expected, mv)
    }

    fn valid(ctx: BoardContext<'_>, from: Square, to: Square, piece: Piece, mv: Move) -> bool {
        if ctx.turn() {
            return ctx.position.uci(mv).is_ok();
        }
        matches!(mv, Move::Castle { .. }) || plausible_geometry(piece, ctx.side(), from, to)
    }

    fn admit(
        &mut self,
        ctx: BoardContext<'_>,
        from: Square,
        to: Square,
        piece: (Color, Piece),
        mv: Move,
    ) -> Option<MoveRequest> {
        self.selected = None;
        let request = ctx.bind(mv);
        if ctx.turn() {
            self.premove = None;
            self.feedback = Feedback::None;
            return Some(request);
        }
        self.premove = Some(Premove {
            request,
            from,
            to,
            piece,
            acknowledged: None,
        });
        self.feedback = Feedback::PremoveQueued;
        None
    }

    pub fn choose_move(&mut self, ctx: BoardContext<'_>, mv: Move) -> Option<MoveRequest> {
        if self.gesture.is_some()
            || self.promotion.is_some()
            || self.tool != DrawTool::Move
            || !ctx.available
            || !ctx.turn()
            || ctx.mode == Mode::Inspect
            || ctx.position.uci(mv).is_err()
        {
            return None;
        }
        self.selected = None;
        self.premove = None;
        self.feedback = Feedback::None;
        Some(ctx.bind(mv))
    }

    /// Call only for committed domain transitions or validated authoritative events.
    pub fn acknowledge(&mut self, ctx: BoardContext<'_>, event: GameTransition) -> bool {
        let accepted = matches!(event.event, GameEvent::MovePlayed(_));
        self.position_changed(accepted);
        let Some(mut queued) = self.premove else {
            return false;
        };
        let original = queued.request.key;
        if !accepted
            || event.status != GameStatus::Ongoing
            || event.revision != ctx.key.revision
            || queued.acknowledged.is_some()
            || !ctx.can_queue()
            || !ctx.turn()
            || ctx.mode != queued.request.mode
            || ctx.key.game != original.game
            || ctx.key.variant != original.variant
            || original.revision.0.checked_add(1) != Some(ctx.key.revision.0)
            || !Self::still_legal(ctx, queued)
        {
            self.cancel_premove();
            return false;
        }
        queued.acknowledged = Some(ctx.key.revision);
        self.premove = Some(queued);
        true
    }

    /// The adapter samples actual time and supplies deadline state immediately before dispatch.
    pub fn release_premove(
        &mut self,
        ctx: BoardContext<'_>,
        before_deadline: bool,
    ) -> Option<MoveRequest> {
        let queued = self.premove?;
        let revision = queued.acknowledged?;
        if !before_deadline
            || !ctx.can_queue()
            || !ctx.turn()
            || ctx.mode != queued.request.mode
            || ctx.key.game != queued.request.key.game
            || ctx.key.variant != queued.request.key.variant
            || ctx.key.revision != revision
            || !Self::still_legal(ctx, queued)
        {
            self.cancel_premove();
            return None;
        }
        self.premove = None;
        self.feedback = Feedback::None;
        Some(ctx.bind(queued.request.mv))
    }

    fn still_legal(ctx: BoardContext<'_>, queued: Premove) -> bool {
        ctx.position.piece_at(queued.from) == Some(queued.piece)
            && ctx.position.uci(queued.request.mv).is_ok()
    }
}

pub fn move_squares(position: &Position, mv: Move) -> Option<(Square, Square)> {
    match mv {
        Move::Ordinary { from, to } | Move::Promotion { from, to, .. } => Some((from, to)),
        Move::Castle { king, rook } if position.variant() == Variant::Chess960 => {
            Some((king, rook))
        }
        Move::Castle { king, .. } => Some((king, position.castle_squares(mv).ok()?.king_to)),
    }
}

fn castle_target(ctx: BoardContext<'_>, king: Square, to: Square) -> Option<Move> {
    if ctx.position.piece_at(king) != Some((ctx.side(), Piece::King)) || king.rank() != to.rank() {
        return None;
    }
    let rooks = ctx.position.castle_rooks(ctx.side());
    let rook = if ctx.key.variant == Variant::Chess960 {
        [rooks.king_side, rooks.queen_side]
            .into_iter()
            .flatten()
            .find(|rook| *rook == to)
    } else {
        match to.file() as usize {
            6 => rooks.king_side,
            2 => rooks.queen_side,
            _ => None,
        }
    }?;
    Some(Move::Castle { king, rook })
}

fn plausible_geometry(piece: Piece, side: Color, from: Square, to: Square) -> bool {
    let x = (from.file() as i32 - to.file() as i32).abs();
    let y = to.rank() as i32 - from.rank() as i32;
    let dy = y.abs();
    if x == 0 && dy == 0 {
        return false;
    }
    match piece {
        Piece::Pawn => {
            let (step, home) = if side == Color::White {
                (1, 1)
            } else {
                (-1, 6)
            };
            (x <= 1 && y == step) || (x == 0 && y == 2 * step && from.rank() as i32 == home)
        }
        Piece::Knight => x * dy == 2,
        Piece::Bishop => x == dy,
        Piece::Rook => x == 0 || dy == 0,
        Piece::Queen => x == dy || x == 0 || dy == 0,
        Piece::King => x <= 1 && dy <= 1,
    }
}
