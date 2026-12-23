#![allow(
    clippy::too_many_arguments,
    reason = "PyO3 generates five-argument Python calling-convention trampolines; hand-written methods have at most four"
)]

use packed_arena::{MAX_DEPTH, PackedTerms, Shape, TermKey};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;

const MAX_FUEL: u64 = 100_000_000;
type RowSnapshot = (u32, (u32, u32, u32), u8, u8, u8, u32, u32);

fn value_error(message: String) -> PyErr {
    PyValueError::new_err(message)
}

#[pyclass(module = "packed_arena._native")]
struct NativeArena {
    terms: Option<PackedTerms>,
}

impl NativeArena {
    fn terms(&self) -> PyResult<&PackedTerms> {
        self.terms
            .as_ref()
            .ok_or_else(|| PyRuntimeError::new_err("arena is closed"))
    }

    fn terms_mut(&mut self) -> PyResult<&mut PackedTerms> {
        self.terms
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("arena is closed"))
    }
}

fn rewrite_budget(fuel: u64, max_depth: u32) -> PyResult<()> {
    if fuel > MAX_FUEL || max_depth > MAX_DEPTH {
        return Err(PyValueError::new_err(
            "rewrite budget exceeds supported limit",
        ));
    }
    Ok(())
}

#[pymethods]
impl NativeArena {
    #[new]
    fn new(max_terms: usize, compact: bool) -> PyResult<Self> {
        let terms = if compact {
            PackedTerms::new_compact(max_terms)
        } else {
            PackedTerms::new(max_terms)
        }
        .map_err(value_error)?;
        Ok(Self { terms: Some(terms) })
    }

    fn __len__(&self) -> PyResult<usize> {
        Ok(self.terms()?.len())
    }

    fn close(&mut self) {
        self.terms = None;
    }

    fn closed(&self) -> bool {
        self.terms.is_none()
    }

    fn append(
        &mut self,
        tag: u32,
        fields: (u32, u32, u32),
        schema: (u8, u8, u8, u32),
    ) -> PyResult<u32> {
        let (shape, edges, binders, flags) = schema;
        let shape = match shape {
            0 if edges == 0 && binders == 0 => Shape::Variable,
            1 if edges == 0 && binders == 0 => Shape::Opaque,
            2 => Shape::Composite { edges, binders },
            _ => return Err(PyValueError::new_err("invalid shape or masks")),
        };
        self.terms_mut()?
            .append(
                TermKey {
                    tag,
                    fields: [fields.0, fields.1, fields.2],
                    shape,
                },
                flags,
            )
            .map_err(value_error)
    }

    fn row(&self, id: u32) -> PyResult<RowSnapshot> {
        let term = self.terms()?.row(id).map_err(value_error)?;
        let (shape, edges, binders) = match term.key.shape {
            Shape::Variable => (0, 0, 0),
            Shape::Opaque => (1, 0, 0),
            Shape::Composite { edges, binders } => (2, edges, binders),
        };
        let [first, second, third] = term.key.fields;
        Ok((
            term.key.tag,
            (first, second, third),
            shape,
            edges,
            binders,
            term.free_depth,
            term.flags,
        ))
    }

    fn lift(&mut self, request: (u32, u32, u32, u32), mut fuel: u64) -> PyResult<(u32, u64)> {
        let (id, cutoff, amount, max_depth) = request;
        rewrite_budget(fuel, max_depth)?;
        let result = self
            .terms_mut()?
            .lift_bounded(id, [cutoff, amount, max_depth], &mut fuel)
            .map_err(value_error)?;
        Ok((result, fuel))
    }

    fn substitute(&mut self, request: (u32, u32, u32), mut fuel: u64) -> PyResult<(u32, u64)> {
        let (id, replacement, max_depth) = request;
        rewrite_budget(fuel, max_depth)?;
        let result = self
            .terms_mut()?
            .substitute_bounded(id, [replacement, max_depth], &mut fuel)
            .map_err(value_error)?;
        Ok((result, fuel))
    }

    fn memory_usage(&self) -> PyResult<(usize, usize)> {
        let usage = self.terms()?.memory_usage();
        Ok((usage.row_bytes, usage.cache_bytes_estimate))
    }
}

#[pymodule(gil_used = true)]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<NativeArena>()?;
    module.add("MAX_DEPTH", MAX_DEPTH)?;
    module.add("MAX_FUEL", MAX_FUEL)?;
    Ok(())
}
