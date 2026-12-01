use pyo3::prelude::*;
pub mod algorithm;
pub mod cube3x3;

#[doc = include_str!("../README.md")]
#[pymodule]
mod twisty_puzzles_py {
    #[pymodule_export]
    use super::algorithm::PyAlgorithm;
    #[pymodule_export]
    use super::cube3x3::PyCube3x3;
}
