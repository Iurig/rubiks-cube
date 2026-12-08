//! Utilities for [`Method`](crate::Method), [`Technique`](crate::Technique), and
//! [`Step`](crate::Step).
pub(crate) mod cube3x3;
//pub mod neutrality;
pub(crate) mod context;
pub(crate) mod method;
pub(crate) mod recon;
pub(crate) mod solution;
pub(crate) mod step;
/// Utilities for [`Technique`](crate::Technique).
pub mod technique;
#[cfg(test)]
mod test_steps;

#[cfg(test)]
mod tests {
    #![expect(
        clippy::panic_in_result_fn,
        reason = "`?` reports setup failures; `assert!` reports the property under test failing"
    )]

    use std::{assert_matches, error::Error, sync::Arc};

    use crate::{
        AlgSet, Cube3x3, DynStep, Edge, PieceSet, Puzzle, SearchStep, SolveErrorKind, Step,
        StepError, Technique, TechniqueError,
    };

    use super::test_steps::FixedStep;

    fn fixed_failure() -> StepError {
        StepError::Custom("fixed failure".into())
    }

    #[test]
    fn empty_technique() {
        let method: Technique<Cube3x3> = Technique::new([]);
        assert!(method.is_empty());
    }

    #[test]
    fn a_method_step_that_returns_but_is_not_done_fails_the_solve_naming_it() {
        let never_done: Arc<DynStep<Cube3x3>> =
            Arc::new(FixedStep::new("Never done", "", true, false));
        let method = Technique::new([never_done]);
        assert!(!method.is_empty());
        assert_eq!(method.len(), 1);

        let result = method.solve(&mut Cube3x3::default());

        let Err(err) = result else {
            panic!("expected the solve to fail, got {result:?}");
        };
        assert_eq!(err.kind(), SolveErrorKind::NotDone);
        assert_eq!(err.step(), "Never done");
        assert!(err.source().is_none());
    }

    #[test]
    fn after_a_step_that_cannot_start_the_iterator_yields_nothing_more() {
        let later = FixedStep::new("Later", "", true, true);
        let method = Technique::new([
            Arc::new(FixedStep::new("Cannot start", "", false, true)) as Arc<DynStep<Cube3x3>>,
            Arc::new(later.clone()),
        ]);
        assert!(!method.is_empty());
        assert_eq!(method.len(), 2);
        let mut cube = Cube3x3::default();
        let mut steps = method.solve_steps(&mut cube);

        let Err(err) = steps.next().unwrap() else {
            panic!("there should be one step")
        };

        assert_eq!(err.kind(), SolveErrorKind::Requirements);
        assert_eq!(err.step(), "Cannot start");
        assert!(err.source().is_none());

        assert!(steps.next().is_none());
        assert_eq!(later.runs(), 0, "no step runs after an error");
    }

    #[test]
    fn search_step_rejects_a_cube_that_misses_its_before_without_searching() -> anyhow::Result<()> {
        let uf_solved = PieceSet::<Cube3x3>::from_pieces([Edge::Uf]);
        // No moves: if the step searched, it could not move and would return `UnreachableGoal`.
        let step = SearchStep::builder("UF then DF", AlgSet::new())
            .goal(PieceSet::<Cube3x3>::from_pieces([Edge::Uf, Edge::Df]))
            .expect_solved(uf_solved)
            .build()?;
        let scrambled = Cube3x3::from_notation("U")?;
        let mut cube = scrambled;

        let result = step.solve(&mut cube);

        assert!(
            matches!(result, Err(StepError::InvalidStartingState { .. })),
            "{result:?}"
        );
        assert_eq!(cube, scrambled, "a rejected step must not move the cube");
        Ok(())
    }

    #[test]
    fn a_step_that_returns_but_is_not_done_fails_the_solve_naming_it() {
        let never_done: Arc<DynStep<Cube3x3>> =
            Arc::new(FixedStep::new("Never done", "", true, false));
        let method = Technique::new([never_done]);

        let result = method.solve(&mut Cube3x3::default());

        let Err(err) = result else {
            panic!("expected the solve to fail, got {result:?}");
        };
        assert_eq!(err.kind(), SolveErrorKind::NotDone);
        assert_eq!(err.step(), "Never done");
        assert!(err.source().is_none());
    }

    #[test]
    fn a_custom_step_error_comes_back_wrapped_and_naming_the_step() {
        let always_fails: Arc<DynStep<Cube3x3>> = FixedStep::failing("Always fails", fixed_failure);
        let method = Technique::new([always_fails]);

        let result = method.solve(&mut Cube3x3::default());

        let Err(err) = result else {
            panic!("expected the solve to fail, got {result:?}");
        };
        assert_eq!(err.kind(), SolveErrorKind::CouldntSolve);
        assert_eq!(err.step(), "Always fails");
        let Some(StepError::Custom(custom)) = err.inner() else {
            panic!("expected a wrapped custom error, got {err:?}");
        };
        assert_eq!(custom.to_string(), "fixed failure");
    }

    #[test]
    fn each_next_runs_one_step_and_leaves_the_cube_after_it() -> anyhow::Result<()> {
        let uf_solved = PieceSet::<Cube3x3>::from_pieces([Edge::Uf]);
        let u_turns = AlgSet::from_static_parts("U");
        let solve_uf = SearchStep::builder("UF", u_turns)
            .goal(uf_solved.clone())
            .build()?;
        let later = FixedStep::new("Later", "", true, true);
        let method = Technique::new([
            Arc::new(solve_uf) as Arc<DynStep<Cube3x3>>,
            Arc::new(later.clone()),
        ]);
        let mut cube = Cube3x3::from_notation("U")?;

        let first = method.solve_steps(&mut cube).next();

        assert!(matches!(first, Some(Ok(_))), "{first:?}");
        assert!(
            uf_solved.applies_to(&cube),
            "the first step's goal is met:\n{cube}"
        );
        assert_eq!(
            later.runs(),
            0,
            "taking one item must not run the next step"
        );
        Ok(())
    }

    #[test]
    fn after_an_error_the_iterator_yields_nothing_more() {
        let failing = FixedStep::failing("Fails", fixed_failure);
        let later = FixedStep::new("Later", "", true, true);
        let method = Technique::new([failing as Arc<DynStep<Cube3x3>>, Arc::new(later.clone())]);
        let mut cube = Cube3x3::default();
        let mut steps = method.solve_steps(&mut cube);

        assert!(matches!(steps.next(), Some(Err(_))));
        assert!(steps.next().is_none());
        assert!(steps.next().is_none());
        assert_eq!(later.runs(), 0, "no step runs after an error");
    }

    #[test]
    fn final_step_with_goal_returns_error() {
        let technique =
            Technique::<Cube3x3>::start_with(SearchStep::builder("throwaway", AlgSet::new()))
                .finish(
                    SearchStep::builder("end", AlgSet::new())
                        .goal(PieceSet::from_algset(&AlgSet::new()))
                        .clone(),
                );
        assert_matches!(technique, Err(TechniqueError::InvalidLastStep));
    }

    #[test]
    fn starting_step_with_prereq_returns_error() {
        let technique = Technique::<Cube3x3>::start_with(
            SearchStep::builder("throwaway", AlgSet::new())
                .expect_solved(PieceSet::new())
                .clone(),
        )
        .finish(SearchStep::builder("end", AlgSet::new()));
        assert_matches!(technique, Err(TechniqueError::InvalidFirstStep));
    }

    #[test]
    fn invalid_intermediate_step_is_counted_correctly() {
        let technique =
            Technique::<Cube3x3>::start_with(SearchStep::builder("throwaway", AlgSet::new()))
                .then(
                    SearchStep::builder("2nd step", AlgSet::new())
                        .goal(PieceSet::new())
                        .clone(),
                )
                .finish(
                    SearchStep::builder("end", AlgSet::new())
                        .expect_solved(PieceSet::from_algset(&AlgSet::new()))
                        .clone(),
                );
        assert_matches!(
            technique,
            Err(TechniqueError::CantConstruct {
                index: 2,
                step: _,
                source: _
            })
        );
    }

    #[test]
    #[ntest::timeout(200)]
    fn failed_to_start_returns_state() -> anyhow::Result<()> {
        let one_step_method = Technique::new(vec![Arc::new(
            SearchStep::builder("end", AlgSet::new())
                .expect_solved(PieceSet::from_algset(&AlgSet::new()))
                .clone()
                .build()?,
        ) as Arc<DynStep<Cube3x3>>]);
        let mut cube = Cube3x3::scrambled_with_seed(1);
        let _cube_as_shown = format!("{cube}");
        println!("{cube}");
        assert_eq!(
            one_step_method
                .solve(&mut cube)
                .expect_err("purposefully erroed")
                .state(),
            Some(
                "    DRD\n    RUB\n    DBU\nFDB RLL FUF LBR\nRLF DFB DRL DBU\nRFB RRL DLL BLU\n    UFB\n    UDF\n    FUU"
            )
        );
        Ok(())
    }
}
