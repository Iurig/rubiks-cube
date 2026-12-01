use pyo3::{exceptions::PyValueError, prelude::*};
use rubiks_cube::{Algorithm, Cube3x3, Puzzle};

use crate::algorithm::PyAlgorithm;

/// A standard 3x3 Rubiks Cube
///
/// >>> from twisty_puzzles_py import Cube3x3
/// >>> cube = Cube3x3()
/// >>> cube.apply("R U R' U'")
/// >>> print(cube)
///     UUL
///     UUF
///     UUF
/// BLL FFD RRU BRR
/// LLL FFU BRR BBB
/// LLL FFF URR BBB
///     DDR
///     DDD
///     DDD
/// >>> cube.apply("U R U' R'")
/// >>> cube.is_solved()
/// True
#[pyclass(name = "Cube3x3", module = "twisty_puzzles_py")]
pub struct PyCube3x3(Cube3x3);

#[pymethods]
impl PyCube3x3 {
    #[new]
    fn new() -> Self {
        Self(Cube3x3::default())
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    #[staticmethod]
    fn scramble() -> PyAlgorithm {
        Cube3x3::scramble()
            .expect("the scrambling method failed")
            .into()
    }

    #[staticmethod]
    fn algorithm(alg: &str) -> Result<PyAlgorithm, PyErr> {
        alg.parse::<Algorithm<Cube3x3>>()
            .map(Algorithm::<Cube3x3>::into)
            .map_err(|e| PyValueError::new_err(format!("{e:#}")))
    }

    fn apply(&mut self, moves: &str) -> PyResult<()> {
        use std::error::Error;

        fn report(err: &dyn Error) -> String {
            std::iter::successors(Some(err), |&e| e.source())
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(": ")
        }

        self.0 = self
            .0
            .apply_moves(moves)
            .map_err(|e| PyValueError::new_err(report(&e)))?;

        Ok(())
    }

    fn is_solved(&self) -> bool {
        self.0.is_solved()
    }
}
