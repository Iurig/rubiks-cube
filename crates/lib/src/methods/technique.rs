use std::sync::Arc;

use dyn_clone::arc_make_mut;

use crate::{
    BuildContext, DynStep, MethodSolution, PieceSet, Puzzle, SolveError, StepBuilder, StepSolution,
    TechniqueError,
    methods::{context::GLOBAL, method::run_steps},
};

/// The ordered list of [`Step`](crate::Step)s that a [`Method`](crate::Method) runs, built by
/// [`to_technique`](crate::Method::to_technique) from the method's options.
///
/// [`Roux`](crate::Roux) gives the Roux steps for [`Cube3x3`](crate::Cube3x3). Any other list
/// of steps works too, and the steps can be of different types.
///
/// ```rust
/// use rubiks_cube::{Cube3x3, Method, Puzzle, Roux};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mut cube = Cube3x3::from_moves("R U R' F' L2 D B'")?;
/// let solution = Roux::default().solve(&mut cube)?;
/// assert!(cube.is_solved());
/// println!("{solution}");
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug)]
pub struct Technique<P: Puzzle> {
    pub(super) steps: Vec<Arc<DynStep<P>>>,
    // neutrality: Neutrality<P>,
}

/// Builder for [`Technique`].
///
/// Can be used to build a [`Technique`] from incomplete [`StepBuilder`]s.
///
/// # Examples
///
/// ```
/// use rubiks_cube::{AlgSet, Cube3x3, PieceSet, SearchStep, Technique};
///
/// let eolr = SearchStep::builder("EOLR", AlgSet::from_static_parts("M U"))
///     .goal(PieceSet::from_algset(&AlgSet::from_static("M\n U2")))
///     .clone();
///
/// let advanced_roux = Technique::<Cube3x3>::start_with(SearchStep::builder(
///     "FB",
///     AlgSet::from_static_parts("R U F B D M r"),
/// ))
/// .then(SearchStep::builder(
///     "SB",
///     AlgSet::from_static_parts("R U r M"),
/// ))
/// .then(
///     SearchStep::builder(
///         "CMLL",
///         AlgSet::from_static_parts(concat!(include_str!(
///             "methods/cube3x3/algsets/cmll/one_look.txt"
///         ))),
///     )
///     .free_algs(AlgSet::from_static_parts("U"))
///     .goal(PieceSet::from_algset(&AlgSet::from_static("U M' U' \n M")))
///     .clone(),
/// )
/// .then(eolr)
/// .finish(SearchStep::builder("LSE", AlgSet::from_static("M U")));
/// ```
#[derive(Clone, Debug)]
pub struct TechniqueBuilder<P: Puzzle> {
    step_builders: Vec<Arc<dyn StepBuilder<P>>>,
}

impl<P: Puzzle> TechniqueBuilder<P> {
    /// Adds a [`Step`](crate::Step) to the final technique, constructed from a [`StepBuilder`].
    ///
    /// It constructs the step's goal to be the next step's
    /// [`assumed_solved`](StepBuilder::assumed_solved) and its own
    /// [`assumed_solved`](StepBuilder::assumed_solved) based on
    /// its [`allowed_sequences`](StepBuilder::allowed_sequences). If either can't be constructed
    /// because the [`StepBuilder`] doesn't provide one, it must be provided.
    pub fn then(&mut self, step: impl StepBuilder<P> + 'static) -> &mut Self {
        self.step_builders.push(Arc::new(step));
        self
    }

    /// Adds the final [`Step`](crate::Step) of a technique.
    ///
    /// It constructs its [`assumed_solved`](StepBuilder::assumed_solved) based on its
    /// [`allowed_sequences`](StepBuilder::allowed_sequences).
    ///
    /// # Errors
    ///
    /// Errors if the provided `step`, or any before it, can't [`build`](StepBuilder::build) based
    /// on the provided or constructed information. It also errors if the first step has a
    /// requisite, or the last a goal.
    #[expect(
        clippy::indexing_slicing,
        reason = "directly related to split points - if it fails, it should do so loudly."
    )]
    pub fn finish_in(
        &self,
        step: impl StepBuilder<P> + 'static,
        context: &BuildContext,
    ) -> Result<Technique<P>, TechniqueError> {
        let mut builders = self.step_builders.clone();
        builders.push(Arc::new(step));
        let last = builders.len() - 1;

        let mut steps = Vec::with_capacity(builders.len());
        for index in (0..builders.len()).rev() {
            let (builder_first, builder_second) = &mut builders.split_at_mut(index + 1);

            let builder = arc_make_mut(&mut builder_first[index]);

            if index != 0 && builder.assumed_solved().is_none() {
                *builder.assumed_solved() = builder
                    .allowed_sequences()
                    .map(|algs| PieceSet::from_algset(&algs));
            }

            if index == 0 && builder.assumed_solved().is_some() {
                return Err(TechniqueError::InvalidFirstStep);
            }

            if index == last {
                if builder.goal().is_some() {
                    return Err(TechniqueError::InvalidLastStep);
                }
            } else if builder.goal().is_none() {
                builder
                    .goal()
                    .clone_from(arc_make_mut(&mut builder_second[0]).assumed_solved());
            }

            steps.push(builder.build_in(context).map_err(|source| {
                TechniqueError::CantConstruct {
                    index: index + 1,
                    step: builder.name().to_string(),
                    source,
                }
            })?);
        }
        Ok(steps.into_iter().rev().collect())
    }

    /// Builds the technique using [`TechniqueBuilder::finish_in`] in the global context.
    ///
    /// # Errors
    /// Same as [`finish_in`](Self::finish_in)
    pub fn finish(
        &self,
        step: impl StepBuilder<P> + 'static,
    ) -> Result<Technique<P>, TechniqueError> {
        self.finish_in(step, &GLOBAL)
    }
}

impl<P: Puzzle> std::ops::Index<usize> for Technique<P> {
    type Output = DynStep<P>;
    #[expect(
        clippy::indexing_slicing,
        reason = "implementing indexing is supposed to be able to panic"
    )]
    fn index(&self, index: usize) -> &Self::Output {
        &*self.steps[index]
    }
}

impl<P: Puzzle> FromIterator<Arc<DynStep<P>>> for Technique<P> {
    fn from_iter<T: IntoIterator<Item = Arc<DynStep<P>>>>(iter: T) -> Self {
        Self {
            steps: iter.into_iter().collect(),
            // neutrality: Neutrality::default(),
        }
    }
}

impl<P: Puzzle> IntoIterator for Technique<P> {
    type IntoIter = <Vec<Arc<DynStep<P>>> as IntoIterator>::IntoIter;
    type Item = Arc<DynStep<P>>;
    fn into_iter(self) -> Self::IntoIter {
        self.steps.into_iter()
    }
}

/// Iterator over [`Step`](crate::Step) references.
#[derive(Debug, Clone)]
pub struct Steps<'a, P>(
    #[expect(
        clippy::type_complexity,
        reason = "inherently complex, but grey-boxed type"
    )]
    std::iter::Map<
        std::slice::Iter<'a, Arc<DynStep<P>>>,
        fn(&'a Arc<DynStep<P>>) -> &'a DynStep<P>,
    >,
);

impl<'a, P: Puzzle> Iterator for Steps<'a, P> {
    type Item = &'a DynStep<P>;
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<P: Puzzle> ExactSizeIterator for Steps<'_, P> {}

impl<P: Puzzle> DoubleEndedIterator for Steps<'_, P> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back()
    }
}

impl<P: Puzzle> std::iter::FusedIterator for Steps<'_, P> {}

impl<'a, P: Puzzle> IntoIterator for &'a Technique<P> {
    type IntoIter = Steps<'a, P>;
    type Item = &'a DynStep<P>;
    fn into_iter(self) -> Self::IntoIter {
        Steps(self.steps.iter().map(|s| &**s))
    }
}

impl<P: Puzzle> Technique<P> {
    /// Constructor for a technique: takes in any
    pub fn new(steps: impl IntoIterator<Item = Arc<DynStep<P>>>) -> Self {
        Self {
            steps: steps.into_iter().collect(),
            // neutrality: Neutrality::default(),
        }
    }

    /// Creates a [`TechniqueBuilder`] with a starting given `step` given by [`StepBuilder`].
    ///
    /// It constructs [`assumed_solved`](StepBuilder::assumed_solved) to be empty. If
    /// [`assumed_solved`](StepBuilder::assumed_solved) is given in the builder, it will fail to
    /// construct the [`Technique`].
    pub fn start_with(step: impl StepBuilder<P> + 'static) -> TechniqueBuilder<P> {
        TechniqueBuilder {
            step_builders: vec![Arc::new(step)],
        }
    }

    /// Solves the provided [`Puzzle`], returning the solution.
    ///
    /// # Errors
    /// Errors if any step fails to start, to complete, or if it completes but isn't solved at the
    /// end.
    pub fn solve(&self, puzzle: &mut P) -> Result<MethodSolution<P>, SolveError> {
        self.solve_steps(puzzle).collect()
    }

    /// Returns the steps of the Technique as an [`Iterator`].
    pub fn steps(&self) -> impl Iterator<Item = &DynStep<P>> {
        self.steps.iter().map(|s| &**s)
    }

    /// Returns an [`Iterator`] over the solutions of every step which
    /// iterating over solves the [`puzzle`](crate::Puzzle).
    pub fn solve_steps(
        &self,
        puzzle: &mut P,
    ) -> impl Iterator<Item = Result<StepSolution<P>, SolveError>> {
        run_steps(self.steps.iter().cloned(), puzzle)
    }

    /// Iterate over the steps of the technique by reference.
    pub fn iter(&self) -> impl Iterator<Item = &DynStep<P>> {
        self.into_iter()
    }

    /// How many steps the [`Technique`] has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// If the [`Technique`] is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    // Constructs the [`Technique`] with a given neutrality.
    // #[must_use]
    // fn with_neutrality(
    //     steps: impl IntoIterator<Item = Arc<DynStep<P>>>,
    //     // neutrality: Neutrality<P>,
    // ) -> Self {
    //     Self {
    //         steps: steps.into_iter().collect(),
    //         // neutrality,
    //     }
    // }
    /*
    /// Sets the neutrality of the [`Technique`].{}
    #[must_use]
    pub fn neutrality(mut self, neutrality: Neutrality<P>) -> Self {
        self.neutrality = neutrality;
        self
    } */
}
