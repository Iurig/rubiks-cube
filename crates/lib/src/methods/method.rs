use log::debug;

use std::{fmt::Debug, sync::Arc, time::Instant};

use crate::{
    SolveError, Technique,
    methods::{
        solution::{MethodSolution, StepSolution},
        step::DynStep,
    },
    puzzles::Puzzle,
};

/// Runs `steps` in order on `puzzle`, one per `next()`. Before each step it checks
/// [`can_solve`](crate::Step::can_solve), after it [`is_done`](crate::Step::is_done), and it yields
/// nothing after the first error.
pub(super) fn run_steps<P: Puzzle>(
    steps: impl IntoIterator<Item = Arc<DynStep<P>>>,
    puzzle: &mut P,
) -> impl Iterator<Item = Result<StepSolution<P>, SolveError>> {
    let mut failed = false;

    steps.into_iter().map_while(move |step| {
        if failed {
            return None;
        }
        if !step.can_solve(puzzle) {
            failed = true;
            return Some(Err(SolveError::requirements(
                step.name().to_string(),
                puzzle.to_string(),
            )));
        }

        let start = Instant::now();
        let result = match step.solve(puzzle) {
            Err(error) => Err(SolveError::couldnt_solve(step.name().to_string(), error)),
            Ok(_) if !step.is_done(puzzle) => Err(SolveError::not_done(step.name().to_string())),
            Ok(solution) => Ok(solution),
        };
        match &result {
            Ok(solution) => debug!(
                "{}: {} moves in {:.0?}: {}",
                step.name(),
                solution.len(),
                start.elapsed(),
                solution
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            Err(e) => debug!("{}: {}", step.name(), e),
        }

        failed = result.is_err();
        Some(result)
    })
}

/// The main Method trait, implemented by specifying a conversion to [`Technique`] (a sequence of
/// steps) through [`to_technique`](Method::to_technique).
///
/// It can then be solved directly without conversion by using [`self.solve()`](Method::solve).
/// Methods in real life aren't a simple sequence of steps, but something that, depending on
/// parameters, collapses to a different [`Technique`]. Implementation of [`Method`] usually starts
/// by defining a type to hold such parameters, then how to get a sequence of steps from such
/// parameters.
pub trait Method: Debug + Default {
    /// The [`Puzzle`] this method operates on.
    type Puzzle: Puzzle;

    /// Converts a parametrized [`Method`] to a specific [`Technique`]
    fn to_technique(&self) -> Technique<Self::Puzzle>;

    /// Constructs a default [`Method`].
    #[must_use]
    fn new() -> Self {
        Self::default()
    }

    /// Runs every step in order and joins their solutions: [`solve_steps`](Self::solve_steps),
    /// collected.
    ///
    /// # Errors
    /// The first [`SolveError`]. No later step runs, and `puzzle` is left as the failing step
    /// left it.
    fn solve(&self, puzzle: &mut Self::Puzzle) -> Result<MethodSolution<Self::Puzzle>, SolveError>
    where
        Self: Sized,
    {
        self.solve_steps(puzzle).collect()
    }

    /// Solves `puzzle` one step at a time. Each call to `next()` runs the next step and yields
    /// its solution, so a caller can time a step or report progress before the next one runs.
    ///
    /// After each step the iterator checks the step's [`is_done`](crate::Step::is_done). The first
    /// failure is yielded as an `Err`, and the iterator yields nothing after it. `puzzle` is
    /// left as the last step that ran left it.
    ///
    /// ```rust
    /// use rubiks_cube::{Cube3x3, Method, Roux};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let roux = Roux::default();
    /// let mut cube = Cube3x3::from_notation("R U R' F' L2 D B'")?;
    /// for segment in roux.solve_steps(&mut cube) {
    ///     print!("{}", segment?);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    fn solve_steps(
        &self,
        puzzle: &mut Self::Puzzle,
    ) -> impl Iterator<Item = Result<StepSolution<Self::Puzzle>, SolveError>>
    where
        Self: Sized,
    {
        run_steps(self.to_technique().steps, puzzle)
    }
}
