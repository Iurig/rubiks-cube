use pyo3::prelude::*;
use rubiks_cube::{Algorithm, Cube3x3};

#[pyclass(name = "Algorithm", module = "twisty_puzzle_py")]
pub struct PyAlgorithm(AlgVariants);

macro_rules! impl_algs {

    ($($variant:ident : $puzzle:ident),+) => {
        enum AlgVariants {
            $($variant(Algorithm<$puzzle>)),+
        }

        $(impl From<Algorithm<$puzzle>> for PyAlgorithm{
            fn from(alg: Algorithm<$puzzle>) -> Self {
                PyAlgorithm(AlgVariants::$variant(alg))
            }
        }),+

        #[pymethods]
        impl PyAlgorithm {

            fn __repr__(&self) -> String {
                match self.0 {$(AlgVariants::$variant(ref alg) =>format!("{:?}", alg)),+}
            }

            fn __str__(&self) -> String {
                match self.0 {$(AlgVariants::$variant(ref alg) => alg.to_string()),+}
            }
        }
    };
}

impl_algs!(VarCube3x3 : Cube3x3);
