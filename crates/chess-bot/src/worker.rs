//! The compat transport runs the same scalar search under the wire budget.

use chess_core::worker::{
    self, Bound, Budget, Identity, Line, Outcome, Profile, Progress, Score, Side, WorkerError,
};
use chess_core::{Color, MonotonicMs, PositionError};

use crate::search::search_observed;
use crate::{
    Eval, MIN_SEARCH_MEMORY_BYTES, SCALAR_ENGINE_VERSION, SCALAR_EVAL_VERSION, ScoreBound,
    SearchBudget, SearchHistory, SearchSignal, SearchStatus,
};

pub fn execute(
    identity: &Identity,
    job: worker::Search,
    mut now: impl FnMut() -> u64,
    mut progress: impl FnMut(Progress),
) -> Result<worker::SearchResult, WorkerError> {
    let watchdog = now().saturating_add(worker::JOB_LIMIT_MS);
    let deadline = job.budget.deadline_ms.unwrap_or(watchdog).min(watchdog);
    let budget = search_budget(job.budget, deadline)?;
    let mut position = job
        .checked_start(identity)
        .ok_or_else(|| error("invalid_position", "Invalid initial FEN or position key"))?;
    let mut history = SearchHistory::new(&position);
    for notation in &job.history {
        if now() >= deadline {
            return Err(error("deadline", "Deadline elapsed during replay"));
        }
        if history.is_terminal() {
            return Err(error(
                "invalid_history",
                "History continues after termination",
            ));
        }
        let mv = worker::canonical_move(&position, notation)
            .ok_or_else(|| error("invalid_history", "Illegal or noncanonical history move"))?;
        position = position.after(mv).map_err(invalid_history)?;
        history.play(mv).map_err(invalid_history)?;
    }
    if now() >= deadline {
        return Err(error("deadline", "Deadline elapsed before search"));
    }
    progress(Progress::default());
    let result = search_observed(
        &history,
        budget,
        || SearchSignal {
            now: MonotonicMs(now()),
            cancelled: false,
        },
        |nodes, completed_depth| {
            progress(Progress {
                nodes,
                completed_depth,
            })
        },
    )
    .map_err(|_| error("search_failed", "Search could not finish"))?;
    let best_move = result
        .best_move
        .map(|mv| position.uci(mv))
        .transpose()
        .map_err(invalid_history)?;
    let mut lines = Vec::with_capacity(result.lines.len());
    for line in result.lines {
        let mut cursor = position.clone();
        let pv = line
            .pv
            .iter()
            .map(|&mv| {
                let encoded = cursor.uci(mv)?;
                cursor = cursor.after(mv)?;
                Ok(encoded)
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(invalid_history)?;
        let first = pv
            .first()
            .ok_or_else(|| error("search_failed", "Missing search line"))?;
        let eval = match line.eval {
            Eval::Cp(value) => Score::Cp { value },
            Eval::Mate { side, plies } => Score::Mate {
                side: if side == Color::White {
                    Side::White
                } else {
                    Side::Black
                },
                plies,
            },
        };
        let bound = match line.bound {
            ScoreBound::Exact => Bound::Exact,
            ScoreBound::Lower => Bound::Lower,
            ScoreBound::Upper => Bound::Upper,
        };
        lines.push(Line {
            r#move: first.clone(),
            eval,
            bound,
            pv,
        });
    }
    let outcome = match result.status {
        SearchStatus::Complete => Outcome::Complete,
        SearchStatus::Partial(_) => Outcome::Partial,
        SearchStatus::Cancelled => Outcome::Cancelled,
    };
    Ok(worker::SearchResult {
        best_move,
        terminal: result.terminal.is_some(),
        lines,
        completed_depth: result.completed_depth,
        nodes: result.nodes,
        elapsed_ms: result.elapsed_ms,
        runtime_profile: Profile::Compat,
        engine_version: result.versions.engine.into(),
        eval_version: result.versions.evaluator.into(),
        asset_version: worker::NO_ASSET.into(),
        outcome,
    })
}

pub fn cancelled() -> worker::SearchResult {
    worker::SearchResult {
        best_move: None,
        terminal: false,
        lines: Vec::new(),
        completed_depth: 0,
        nodes: 0,
        elapsed_ms: 0,
        runtime_profile: Profile::Compat,
        engine_version: SCALAR_ENGINE_VERSION.into(),
        eval_version: SCALAR_EVAL_VERSION.into(),
        asset_version: worker::NO_ASSET.into(),
        outcome: Outcome::Cancelled,
    }
}

fn search_budget(wire: Budget, deadline: u64) -> Result<SearchBudget, WorkerError> {
    let minimum = MIN_SEARCH_MEMORY_BYTES as u64;
    if wire.memory_cap_bytes < minimum {
        return Err(error(
            "invalid_budget",
            "Memory cap is below the compat reserve",
        ));
    }
    Ok(SearchBudget {
        max_nodes: wire.max_nodes,
        max_depth: wire.max_depth,
        deadline_ms: Some(MonotonicMs(deadline)),
        multi_pv: wire.multi_pv,
        max_memory_bytes: wire
            .memory_cap_bytes
            .min(SearchBudget::default().max_memory_bytes as u64)
            as usize,
        thread_cap: 1,
    })
}

fn invalid_history(_: PositionError) -> WorkerError {
    error("invalid_history", "Invalid position transition")
}

fn error(code: &str, message: &str) -> WorkerError {
    WorkerError {
        code: code.into(),
        message: message.into(),
    }
}
