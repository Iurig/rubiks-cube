use crate::{Algorithm, Method, MethodSolution, Puzzle, Step, Technique};

use std::{fmt::Display, hash::Hash};

/// A (possibly incomplete) reconstruction of a solve.
///
/// Designed so, once a method has been specified, moves can be pushed into it using
/// [`push`](Reconstruction::push), and step separation is done automatically.
#[derive(Debug)]
pub struct Reconstruction<M: Method> {
    scramble: Algorithm<M::Puzzle>,
    solution: MethodSolution<M::Puzzle>,
    method: M,
    puzzle: M::Puzzle,
    technique: Technique<M::Puzzle>,
}

impl<M: Method + PartialEq> PartialEq for Reconstruction<M> {
    fn eq(&self, other: &Self) -> bool {
        self.scramble.eq(&other.scramble)
            && self.solution.eq(&other.solution)
            && self.method.eq(&other.method)
    }
}

impl<M: Method + Eq> Eq for Reconstruction<M> {}

impl<M: Method + Hash> Hash for Reconstruction<M> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.scramble.hash(state);
        self.solution.hash(state);
        self.method.hash(state);
    }
}

impl<M: Method + Clone> Clone for Reconstruction<M> {
    fn clone(&self) -> Self {
        Self {
            scramble: self.scramble().clone(),
            solution: self.solution().clone(),
            method: self.method.clone(),
            puzzle: self.puzzle.clone(),
            technique: self.technique.clone(),
        }
    }
}

impl<M: Method> From<Reconstruction<M>> for MethodSolution<M::Puzzle> {
    fn from(value: Reconstruction<M>) -> Self {
        value.solution
    }
}

impl<M: Method> Display for Reconstruction<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}\n{}", self.scramble(), self.solution())
    }
}

/// Pushes all moves in the given iterator on the [`Reconstruction`], checking the appropriate
/// step for each one.
impl<M: Method> Extend<<M::Puzzle as Puzzle>::Move> for Reconstruction<M> {
    fn extend<I: IntoIterator<Item = <M::Puzzle as Puzzle>::Move>>(&mut self, iter: I) {
        for m in iter {
            self.push(m);
        }
    }
}

impl<M: Method> Reconstruction<M> {
    /// Creates a new [`Reconstruction`].
    #[must_use]
    pub fn new(scramble: Algorithm<M::Puzzle>, method: M) -> Self {
        let technique = method.to_technique();
        Self {
            puzzle: M::Puzzle::default().apply(&scramble),
            scramble,
            solution: MethodSolution::with_empty_steps(technique.steps().map(Step::name)),
            method,
            technique,
        }
    }

    /// Getter for the scramble of the [`Reconstruction`].
    pub const fn scramble(&self) -> &Algorithm<M::Puzzle> {
        &self.scramble
    }

    /// Getter for the (possibly partial) solution of the [`Reconstruction`].
    pub const fn solution(&self) -> &MethodSolution<M::Puzzle> {
        &self.solution
    }

    /// Getter for the method used in the [`Reconstruction`].
    pub const fn method(&self) -> &M {
        &self.method
    }

    /// Verifies if the scramble and solution are inverses of one another, modulo the liberties
    /// allowed by [`is_solved()`](Puzzle::is_solved).
    pub fn is_complete(&self) -> bool {
        self.puzzle.is_solved()
    }

    /// Pushes a [`Puzzle`]s move at the end of the reconstruction, checking which step that applies
    /// to automatically using [`Reconstruction::method`].
    pub fn push(&mut self, m: <M::Puzzle as Puzzle>::Move) {
        let mut candidate_step_index = self
            .solution
            .iter()
            .enumerate()
            .rev()
            .find(|(_, s)| !s.is_empty())
            .map_or(0, |(i, _)| i);

        while self.technique[candidate_step_index].is_done(&self.puzzle) {
            candidate_step_index += 1;
        }

        self.solution.index_mut(candidate_step_index).push(m);
        self.puzzle = self.puzzle.clone() * m;
    }
}
