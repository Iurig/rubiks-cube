pub(crate) mod memorization;
use std::{
    borrow::Cow,
    collections::{BTreeMap, VecDeque, hash_map::Entry},
    fmt::Debug,
    sync::{Arc, Mutex},
};

use rayon::prelude::*;
use rustc_hash::FxHashMap;

use crate::{
    AlgSet, Algorithm, BuildContext, BuildStepError, DynStep, Mask, PieceSet, Step, StepError,
    StepSolution,
    error::SearchStepError,
    methods::{
        context::GLOBAL,
        step::{
            StepBuilder,
            search_step::memorization::{BfsMemo, Cost},
        },
    },
    ops::Inv,
};
use crate::{Indexed, Puzzle};

/// Another thread panicked while deepening the step's memo, so the memo may be inconsistent.
#[derive(Debug, thiserror::Error)]
#[error("the step's memo is unusable: another solve panicked while deepening it")]
struct MemoPoisoned;

/// The pieces a memo brings home, and the sequences it searches with: everything a memo's
/// contents depend on.
type MemoKey<P> = (PieceSet<P>, AlgSet<P>, AlgSet<P>);

/// A memo that several steps can grow, one search at a time.
type SharedMemo<P> = Arc<Mutex<BfsMemo<P>>>;

/// One shared memo per memo key, so steps that search for the same thing with the same
/// sequences grow the same memo, even when built at different times by different methods.
#[derive(Debug, Default)]
pub struct SearchCache<P: Puzzle> {
    memos: Mutex<FxHashMap<MemoKey<P>, SharedMemo<P>>>,
}

impl<P: Puzzle> SearchCache<P> {
    /// Builds an empty [`SearchCache`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            memos: Mutex::new(FxHashMap::default()),
        }
    }

    /// The memo that brings `solved` home with these sequences, created empty on first use.
    fn memo(
        &self,
        solved: PieceSet<P>,
        search_algs: &AlgSet<P>,
        free_search_algs: &AlgSet<P>,
    ) -> SharedMemo<P> {
        // Inserting cannot leave the map half-changed, so a panic elsewhere while it was locked
        // leaves it usable.
        let mut memos = self
            .memos
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(
            memos
                .entry((
                    solved.clone(),
                    search_algs.clone(),
                    free_search_algs.clone(),
                ))
                .or_insert_with(|| Arc::new(Mutex::new(BfsMemo::new(solved)))),
        )
    }
}

/// A step that searches for the cheapest way to bring a set of pieces home, using only the
/// move sequences it was given.
///
/// The goal is the `after` [`PieceSet`]: the pieces that must end in place, and those that must
/// also be oriented. Pieces outside the set may end anywhere. Before it searches, the step
/// checks its `before` [`PieceSet`] and returns [`StepError::InvalidStartingState`] if the puzzle
/// does not meet it.
///
/// The search meets in the middle. A forward search from the puzzle meets a backward search
/// from the goal, which the step keeps in a memo. The memo keeps growing across solves, so
/// later solves are faster, and methods that share this step through an `Arc` share its memo.
pub struct SearchStep<P: Puzzle> {
    name: Cow<'static, str>,
    before: PieceSet<P>,
    after: PieceSet<P>,
    search_algs: AlgSet<P>,
    free_search_algs: AlgSet<P>,
    memo: SharedMemo<P>,
}

impl<P: Puzzle> Debug for SearchStep<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchStep")
            .field("name", &self.name)
            .field("before", &self.before)
            .field("after", &self.after)
            .field("search_algs", &self.search_algs)
            .field("free_search_algs", &self.free_search_algs)
            .finish_non_exhaustive()
    }
}

/// Builder for [`SearchStep`].
#[derive(Debug, Clone)]
pub struct SearchStepBuilder<P: Puzzle> {
    name: Cow<'static, str>,
    before: Option<PieceSet<P>>,
    /// `None` until [`goal`](Self::goal) is called; [`build`](Self::build) then solves every
    /// piece.
    after: Option<PieceSet<P>>,
    search_algs: AlgSet<P>,
    free_search_algs: AlgSet<P>,
}

impl<P: Puzzle> StepBuilder<P> for SearchStepBuilder<P> {
    fn assumed_solved(&mut self) -> &mut Option<PieceSet<P>> {
        &mut self.before
    }
    fn name(&self) -> Cow<'_, str> {
        self.name.clone()
    }
    fn allowed_sequences(&mut self) -> Option<AlgSet<P>> {
        Some(
            self.search_algs
                .iter()
                .chain(self.free_search_algs.iter())
                .cloned()
                .collect(),
        )
    }

    fn goal(&mut self) -> &mut Option<PieceSet<P>> {
        &mut self.after
    }

    fn build_in(&self, context: &BuildContext) -> Result<Arc<DynStep<P>>, BuildStepError> {
        Ok(Arc::new(
            Self::build_in(self, context).map_err(|e| BuildStepError::Custom(Box::new(e)))?,
        ))
    }
}

impl<P: Puzzle> SearchStepBuilder<P> {
    /// Sets a prerequisite to be checked before solving with the [`SearchStep`] being built.
    pub fn expect_solved(&mut self, pieces: PieceSet<P>) -> &mut Self {
        self.before = Some(pieces);
        self
    }

    /// Defines an [`AlgSet`] of [`Algorithm`]s to be considered free when searching.
    #[must_use]
    pub fn free_algs(&mut self, algs: AlgSet<P>) -> &mut Self {
        self.free_search_algs = algs;
        self
    }

    /// Defines the goal of the [`SearchStep`].
    pub fn goal(&mut self, goal: PieceSet<P>) -> &mut Self {
        self.after = Some(goal);
        self
    }

    /// Builds the [`SearchStep`] using a given [`BuildContext`].
    ///
    /// # Errors
    /// Errors if the goal doesn't guarantee the prerequisite.
    pub fn build_in(&self, cache: &BuildContext) -> Result<SearchStep<P>, SearchStepError<P>> {
        let after = self
            .after
            .clone()
            .unwrap_or_else(|| PieceSet::from_pieces(P::Piece::all()));
        if self.before.as_ref().is_none_or(|b| b.is_subset(&after)) {
            let memo = cache.get_or_create::<SearchCache<P>>().memo(
                after.clone(),
                &self.search_algs,
                &self.free_search_algs,
            );
            Ok(SearchStep {
                name: self.name.clone(),
                before: self.before.clone().unwrap_or_default(),
                after,
                search_algs: self.search_algs.clone(),
                free_search_algs: self.free_search_algs.clone(),
                memo,
            })
        } else {
            Err(SearchStepError::InvalidPrerequisite {
                before: self.before.clone().unwrap_or_default(),
                after,
            })
        }
    }

    /// Builds the [`SearchStep`] using a global [`BuildContext`].
    ///
    /// # Errors
    /// Errors if the goal doesn't guarantee the prerequisite.
    pub fn build(&self) -> Result<SearchStep<P>, SearchStepError<P>> {
        self.build_in(&GLOBAL)
    }
}

/// A state the forward search has reached, its mask, and the sequence that reached it.
type ForwardState<'a, P> = (Mask<P>, P, Option<&'a Algorithm<P>>);

/// A state the forward search has settled.
#[derive(Debug)]
struct Reached<'a, P: Puzzle> {
    cost: Cost,
    via: Option<&'a Algorithm<P>>,
    cube: P,
}

/// The cheapest meeting of the two searches so far.
#[derive(Debug)]
struct Best<P: Puzzle> {
    cost: Cost,
    path: Algorithm<P>,
    end: P,
}

/// Replaces `best` if `cost` beats it, building the path only then.
fn keep_cheaper<P: Puzzle>(
    best: &mut Option<Best<P>>,
    cost: Cost,
    path_and_end: impl FnOnce() -> (Algorithm<P>, P),
) {
    if best.as_ref().is_none_or(|b| cost < b.cost) {
        let (path, end) = path_and_end();
        *best = Some(Best { cost, path, end });
    }
}

impl<P: Puzzle> SearchStep<P> {
    /// Constructor for [`SearchStepBuilder`]. The constructed builder builds a [`SearchStep`] over
    /// the passed moves.
    #[must_use]
    pub fn builder(name: impl Into<Cow<'static, str>>, algs: AlgSet<P>) -> SearchStepBuilder<P> {
        SearchStepBuilder {
            name: name.into(),
            before: None,
            after: None,
            search_algs: algs,
            free_search_algs: AlgSet::new(),
        }
    }

    /// Whether this step and `other` grow the same memo.
    #[cfg(test)]
    pub(crate) fn shares_memo_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.memo, &other.memo)
    }

    /// Meet in the middle: a forward search from `p`, one layer at a time, against the memo's
    /// backward search from the goal. Each round grows whichever side has fewer states to expand.
    fn solve_bfs(&self, p: &mut P) -> Result<Algorithm<P>, StepError> {
        let (_, path) = self.search(p)?;
        Ok(path)
    }

    /// [`Self::solve_bfs`], also returning what the path costs.
    fn search(&self, p: &mut P) -> Result<(Cost, Algorithm<P>), StepError> {
        let mut memo = self
            .memo
            .lock()
            .map_err(|_memo_error| StepError::Custom(Box::new(MemoPoisoned)))?;
        let mut investigated: FxHashMap<Mask<P>, Reached<'_, P>> = FxHashMap::default();
        let mut to_search = BTreeMap::from([(Cost::ZERO, vec![(self.mask(p), p.clone(), None)])]);
        let mut best = None;
        // No path can cost less than the two sides' next costs together, so past that `best` is
        // final. A side with nothing left has seen everything it can reach.
        while let (Some((&cost, level)), Some(memo_cost)) =
            (to_search.first_key_value(), memo.next_cost())
        {
            if best
                .as_ref()
                .is_some_and(|b: &Best<P>| cost.plus(memo_cost) >= b.cost)
            {
                break;
            }

            if memo.frontier_len() <= level.len() {
                memo.deepen(
                    &self.search_algs,
                    &self.free_search_algs,
                    |mask, tail_cost, tail| {
                        self.seen(mask, tail_cost, tail, &investigated, &mut best);
                    },
                );
            } else if let Some((cost, level)) = to_search.pop_first() {
                let next_cost = memo.next_cost();
                drop(memo);
                self.next_level(cost, level, &mut investigated, &mut to_search, &mut best)?;
                memo = self
                    .memo
                    .lock()
                    .map_err(|_memo_error| StepError::Custom(Box::new(MemoPoisoned)))?;
                if next_cost != memo.next_cost() {
                    for mask in investigated.keys() {
                        if let Some((tail_cost, tail)) = memo.settled(mask) {
                            self.seen(mask, tail_cost, tail, &investigated, &mut best);
                        }
                    }
                }
            }
            log::trace!(
                "Step: {}\t forward cost: {cost:?}\t states: {}\t memo frontier: {}",
                self.name(),
                investigated.len(),
                memo.frontier_len()
            );
        }
        drop(memo);

        let best = best.ok_or(StepError::UnreachableGoal)?;
        *p = best.end;
        Ok((best.cost, best.path))
    }

    /// Settles `level`, then queues the states its sequences reach, each at its own cost.
    fn next_level<'a>(
        &'a self,
        cost: Cost,
        level: Vec<ForwardState<'a, P>>,
        investigated: &mut FxHashMap<Mask<P>, Reached<'a, P>>,
        to_search: &mut BTreeMap<Cost, Vec<ForwardState<'a, P>>>,
        best: &mut Option<Best<P>>,
    ) -> Result<(), StepError> {
        let mut settled = Vec::new();
        let memo = self
            .memo
            .lock()
            .map_err(|_memo_error| StepError::Custom(Box::new(MemoPoisoned)))?;
        for (mask, puzzle, via) in level {
            if let Entry::Vacant(e) = investigated.entry(mask.clone()) {
                e.insert(Reached {
                    cost,
                    via,
                    cube: puzzle.clone(),
                });

                if let Some((tail_cost, tail)) = memo.settled(&mask) {
                    keep_cheaper(best, cost.plus(tail_cost), || {
                        let mut path = self.path_to(&puzzle, investigated);
                        path.extend(tail.iter().copied());
                        (path, puzzle.apply(tail))
                    });
                }

                settled.push(puzzle);
            }
        }
        drop(memo);

        let sequences_by_cost = [
            (cost.after_free(), self.free_search_algs.algs()),
            (cost.after_costly(), self.search_algs.algs()),
        ];
        for (next_cost, sequences) in sequences_by_cost {
            let known = &*investigated;
            let candidates: Vec<_> = {
                settled
                    .par_iter()
                    .flat_map_iter(|p| {
                        sequences.iter().filter_map(move |s| {
                            let moved = p.apply(s);
                            let mask = self.mask(&moved);
                            (!known.contains_key(&mask)).then_some((p, mask, s, moved))
                        })
                    })
                    .collect()
            };
            let memo = self
                .memo
                .lock()
                .map_err(|_memo_error| StepError::Custom(Box::new(MemoPoisoned)))?;
            for (parent, mask, sequence, moved) in candidates {
                if let Some((tail_cost, tail)) = memo.settled(&mask) {
                    keep_cheaper(best, next_cost.plus(tail_cost), || {
                        let mut path = self.path_to(parent, investigated);
                        path.extend(sequence.iter().copied());
                        path.extend(tail.iter().copied());
                        (path, moved.apply(tail))
                    });
                }
                to_search
                    .entry(next_cost)
                    .or_default()
                    .push((mask, moved, Some(sequence)));
            }
            drop(memo);
        }
        Ok(())
    }

    fn seen(
        &self,
        mask: &Mask<P>,
        tail_cost: Cost,
        tail: &Algorithm<P>,
        investigated: &FxHashMap<Mask<P>, Reached<'_, P>>,
        best: &mut Option<Best<P>>,
    ) {
        if let Some(state) = investigated.get(mask) {
            keep_cheaper(best, state.cost.plus(tail_cost), || {
                let mut path = self.path_to(&state.cube, investigated);
                path.extend(tail.iter().copied());
                (path, state.cube.apply(tail))
            });
        }
    }

    /// The moves from the searched state to `cube`, read back through `investigated`.
    fn path_to(&self, cube: &P, investigated: &FxHashMap<Mask<P>, Reached<'_, P>>) -> Algorithm<P> {
        let mut path = VecDeque::new();
        let mut cube = cube.clone();
        while let Some(sequence) = investigated
            .get(&self.mask(&cube))
            .expect("every state in a level was investigated")
            .via
        {
            cube = cube.apply(&sequence.clone().inv());
            path.push_front(sequence);
        }
        path.into_iter().flatten().copied().collect()
    }

    fn mask(&self, puzzle: &P) -> Mask<P> {
        Mask::<P>::filter_by_piece(puzzle, &self.after)
    }
}

impl<P: Puzzle> Step for SearchStep<P> {
    type Puzzle = P;
    fn name(&self) -> &str {
        &self.name
    }

    fn can_solve(&self, puzzle: &P) -> bool {
        self.before.applies_to(puzzle)
    }

    fn is_done(&self, puzzle: &P) -> bool {
        self.before.applies_to(puzzle) && self.after.applies_to(puzzle)
    }

    fn solve(&self, p: &mut P) -> Result<StepSolution<P>, StepError> {
        if !self.can_solve(p) {
            return Err(StepError::InvalidStartingState {
                state: p.to_string(),
            });
        }
        Ok(StepSolution::new(self.name(), self.solve_bfs(p)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Corner, Cube3x3, Edge, Piece3x3};

    /// A memo grown until it has nothing left knows the true cost of every state, so the two-ended
    /// search must match it.
    #[test]
    #[cfg_attr(not(coverage), ntest::timeout(2000))]
    fn meeting_in_the_middle_finds_the_minimal_cost() {
        let last_slot = vec![
            Piece3x3::Edge(Edge::Uf),
            Piece3x3::Edge(Edge::Ur),
            Piece3x3::Corner(Corner::Ufr),
        ];
        let last_six_edges = vec![
            Piece3x3::Edge(Edge::Uf),
            Piece3x3::Edge(Edge::Ub),
            Piece3x3::Edge(Edge::Df),
            Piece3x3::Corner(Corner::Ufr),
        ];
        let cases = [
            ("M", "U", last_six_edges.clone()),
            ("U", "M", last_six_edges.clone()),
            ("M U", "", last_six_edges),
            ("R2", "U", last_slot.clone()),
            ("R", "U", last_slot.clone()),
            ("U", "R", last_slot.clone()),
            ("R U", "F", last_slot.clone()),
            ("F2", "U R", last_slot),
        ];
        let mut random = fastrand::Rng::with_seed(1);
        for (costly, free, pieces) in cases {
            let costly_algs = AlgSet::from_static_parts(costly);
            let free_algs = AlgSet::from_static_parts(free);
            let goal = PieceSet::from_pieces(pieces);
            let mut exhausted = BfsMemo::<Cube3x3>::new(goal.clone());
            while exhausted.next_cost().is_some() {
                exhausted.deepen(&costly_algs, &free_algs, |_, _, _| {});
            }
            let moves: Vec<&str> = costly
                .split(' ')
                .chain(free.split(' '))
                .filter(|m| !m.is_empty())
                .collect();
            for _ in 0..60 {
                let scramble = (0..random.usize(0..14))
                    .map(|_| moves[random.usize(..moves.len())])
                    .collect::<Vec<_>>()
                    .join(" ");
                let start = Cube3x3::from_notation(&scramble).unwrap();
                let step = SearchStep::builder("cost", costly_algs.clone())
                    .free_algs(free_algs.clone())
                    .goal(goal.clone())
                    .build_in(&BuildContext::new())
                    .unwrap();
                let (minimal, _) = exhausted.settled(&step.mask(&start)).unwrap();
                let mut cube = start;

                let (cost, path) = step.search(&mut cube).unwrap();

                assert_eq!(cost, minimal, "costly {costly}, free {free}: {scramble}");
                assert!(
                    step.is_done(&cube),
                    "costly {costly}, free {free}: {scramble}"
                );
                assert!(
                    step.is_done(&start.apply(&path)),
                    "costly {costly}, free {free}: {scramble}"
                );
            }
        }
    }

    #[test]
    fn a_poisoned_memo_is_reported_as_memo_poisoned() {
        let u_turns = AlgSet::from_static_parts("U");
        let step = SearchStep::builder("UF", u_turns)
            .goal(PieceSet::from_pieces([Edge::Uf]))
            .build_in(&BuildContext::new())
            .unwrap();

        let memo = Arc::clone(&step.memo);
        let panicked = std::thread::spawn(move || {
            let _guard = memo.lock().unwrap();
            panic!("poisoning the memo on purpose");
        })
        .join();
        assert!(panicked.is_err(), "the helper thread should have panicked");
        assert!(step.memo.is_poisoned());

        let result = step.solve(&mut Cube3x3::default());

        assert!(
            matches!(&result, Err(StepError::Custom(e)) if e.downcast_ref::<MemoPoisoned>().is_some()),
            "{result:?}"
        );
    }
}
