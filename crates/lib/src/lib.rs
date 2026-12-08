#![warn(
    missing_debug_implementations,
    missing_docs,
    unnameable_types,
    unreachable_pub
)]
#![warn(
    clippy::cargo,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::print_stderr,
    clippy::print_stdout,
    clippy::unreachable
)]
#![allow(clippy::multiple_crate_versions, reason = "caused by dependencies")]
#![cfg_attr(coverage_nightly, feature(coverage_attribute))]

//! A library for modeling twisty puzzles and human solving methods.
//!
//! Currently models a [`3x3x3 Rubiks Cube`](Cube3x3), as well as the human methods [`Roux`] and
//! [`ZZ`], and the [`Kociemba`] method for scramble generation.
//!
//! Puzzles, algorithms, and moves can be composed using multiplication interchangeably.
//!
//! ```
//! use rubiks_cube::{
//!     Algorithm, Cube3x3, Move3x3, Puzzle,
//!     ops::{Inv, Pow},
//! };
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let scramble = Cube3x3::from_notation(
//!     "R' U' F D2 L2 F R2 U2 R2 B D2 L B2 D' B2 L' R' B D2 B U2 L U2 R' U' F",
//! )?;
//! let solution: Algorithm<Cube3x3> = "D2 F' D2 U2 F' L2 D R2 D B2 F L2 R' F' D U'".parse()?;
//!
//! assert!((scramble * solution).is_solved());
//!
//! let R: Move3x3 = "R".parse()?;
//! let R_prime: Move3x3 = "R'".parse()?;
//! assert_eq!(R.inv(), R_prime);
//!
//! assert!(Cube3x3::from_notation("R U R' U'")?.pow(6).is_solved());
//! # Ok(())
//! # }
//! ```
//!
//! Move [`&str`](std::str)s parse with traditional cube notation, supporting wide moves written as
//! either `Rw` or `r`, as well as slices, rotations, and `2'` moves. It also supports ignoring
//! comments starting with `//` through to the end of the line.
//!
//! # Solving
//!
//! A [`Method`], such as [`Roux`] or [`Kociemba`], represent a collection of specific ways of
//! solving the puzzle. By setting a [`Method`]s options, you can create a [`Technique`], which is a
//! specific sequence of steps, or solve directly using [`solve()`](Method::solve). You can also use
//! [`Method::solve_steps`] returns a iterator that runs a method one step per iteration, for timing
//! or progress reports.
//!
//! ```rust
//! use rubiks_cube::{Cube3x3, Method, Puzzle, Roux};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut cube = Cube3x3::from_notation("D2 F2 R2 U L2 D R2 U' B2 L2 B L2 F' L D2 U R' B D2")?;
//! let solution = Roux::default().solve(&mut cube)?;
//! assert!(cube.is_solved());
//! print!("{solution}");
//! # Ok(())
//! # }
//! ```
//!
//! ```text
//! U' F' B2 D R2 B D2    // FB
//! U2 R2    // DR
//! R2 U' R U R' U R'    // SB Square
//! U M' U2 Rw2 R U' Rw    // SB Pair
//! U2 R U R' U' R' F R F' R U R' U R U2 R' U'    // CMLL
//! U2 M' U M' U2 M U2 M' U' M' U2 M'    // LSE
//! ```
//!
//! # Errors
//!
//! A solve that fails returns a [`SolveError`], which can either come from a [`StepError`]
//! (accessible by [`inner`](SolveError::inner)), or from an issue connecting steps: the step's
//! requirements weren't met, or the step returned without meeting its goal.
//!
//! A string that is not valid notation returns [`ParseSequenceError`], which includes the line and
//! column of the erroing characters, as well as a [`ParseMoveError`], which contains the reason the
//! move could not be parsed.
mod error;
pub mod indexed;
pub mod methods;
pub mod ops;
mod ordinal;
pub mod permutation;
mod piece;
mod puzzles;
pub mod zn;

extern crate self as rubiks_cube;

pub use error::{
    BuildStepError, ParseMoveError, ParseSequenceError, PermutationError, SearchStepError,
    SolveError, SolveErrorKind, StepError, TechniqueError,
};
pub use indexed::Indexed;
pub use permutation::Permutation;
// Methods with options are reexported as modules too (`roux::Cmll`), so the options need no method
// prefix. `kociemba` has no options.
pub use methods::{
    context::BuildContext,
    cube3x3::{kociemba::Kociemba, roux, roux::Roux, zz, zz::ZZ},
    method::Method,
    recon::Reconstruction,
    solution::MethodSolution,
    solution::StepSolution,
    step::{
        DynStep, Step, StepBuilder,
        search_step::{SearchCache, SearchStep, SearchStepBuilder},
        shortest::Shortest,
    },
    technique::Technique,
    technique::TechniqueBuilder,
};
pub use piece::{Piece, PieceConfiguration};
pub use puzzle_ops::PuzzleOps;
pub use puzzles::cube3x3::{
    Cube3x3,
    facelets::Facelets,
    moves::{Axis3x3, MovablePart, Move3x3, MoveModifier},
    pieces::{Center, Corner, Edge, Face, Orientation3x3, Piece3x3},
};
pub use puzzles::{
    Puzzle,
    algorithm::Algorithm,
    algset::AlgSet,
    label::{ByIdentity, ByMembership, Labeled, Marker, Mask, PieceSet},
};

#[cfg(feature = "ratatui")]
pub use puzzles::cube3x3::widget::WidgetCube3x3;
#[cfg(feature = "anstyle")]
pub use {
    anstyle::Color,
    puzzles::cube3x3::color_facelets::{ColorScheme3x3, Colored3x3},
};

pub mod cube3x3_method_helpers {
    //! Tools for defining your own 3x3 method.
    pub use crate::methods::cube3x3::helpers::chain_steps;
}

/// Runs the Rust examples in `README.md` as doc tests, so they cannot drift from the code.
/// This item exists only while doc tests run and never appears in the docs.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
