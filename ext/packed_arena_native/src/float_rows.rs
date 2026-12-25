//! Ruby lifetime and exact-value checks for the generic Float64 row arena.
use std::cell::{Cell, RefCell};

use magnus::{
    DataTypeFunctions, Error, Float, Integer, RArray, RModule, Ruby, TypedData, Value, function,
    method, prelude::*,
};
use packed_arena::{
    FloatRows, MAX_FLOAT_WIDTH, MAX_ROW_SPAN, MAX_SELECTED_ROWS, float_rows::selected_rows,
};

use super::{argument_error, borrowed_error, signed};

#[derive(TypedData)]
#[magnus(class = "PackedArena::NativeFloatRows", size)]
struct NativeFloatRows {
    rows: RefCell<Option<FloatRows>>,
    reported: Cell<usize>,
}

impl DataTypeFunctions for NativeFloatRows {
    fn free(self: Box<Self>) {
        if let Ok(ruby) = Ruby::get() {
            self.report(&ruby, 0);
        }
    }

    fn size(&self) -> usize {
        size_of::<Self>() + self.reported.get()
    }
}

impl NativeFloatRows {
    fn report(&self, ruby: &Ruby, bytes: usize) {
        let previous = self.reported.replace(bytes);
        if bytes != previous {
            ruby.gc_adjust_memory_usage(signed(bytes) - signed(previous));
        }
    }

    fn with_rows<T>(
        &self,
        ruby: &Ruby,
        operation: impl FnOnce(&mut FloatRows) -> Result<T, String>,
    ) -> Result<T, Error> {
        let outcome = match self.rows.try_borrow_mut() {
            Ok(mut slot) => slot.as_mut().map(|rows| {
                let result = operation(rows);
                (result, rows.row_capacity_bytes())
            }),
            Err(_) => return Err(borrowed_error(ruby)),
        };
        let Some((result, bytes)) = outcome else {
            return Err(Error::new(ruby.exception_io_error(), "arena is closed"));
        };
        self.report(ruby, bytes);
        result.map_err(|message| argument_error(ruby, message))
    }
}

fn new(ruby: &Ruby, columns: usize, max_rows: usize) -> Result<NativeFloatRows, Error> {
    let rows =
        FloatRows::new(columns, max_rows).map_err(|message| argument_error(ruby, message))?;
    Ok(NativeFloatRows {
        rows: RefCell::new(Some(rows)),
        reported: Cell::new(0),
    })
}

fn count(ruby: &Ruby, arena: &NativeFloatRows) -> Result<usize, Error> {
    arena.with_rows(ruby, |rows| Ok(rows.len()))
}

fn closed(ruby: &Ruby, arena: &NativeFloatRows) -> Result<bool, Error> {
    arena
        .rows
        .try_borrow()
        .map(|slot| slot.is_none())
        .map_err(|_| borrowed_error(ruby))
}

fn close(ruby: &Ruby, arena: &NativeFloatRows) -> Result<(), Error> {
    let released = arena
        .rows
        .try_borrow_mut()
        .map_err(|_| borrowed_error(ruby))?
        .take();
    drop(released);
    arena.report(ruby, 0);
    Ok(())
}

/// The native boundary checks the array length before making a Rust copy.
fn floats(ruby: &Ruby, input: RArray, limit: usize) -> Result<Vec<f64>, Error> {
    if input.len() > limit {
        return Err(argument_error(ruby, "too many Float64 values"));
    }
    (0..input.len())
        .map(|index| {
            let index =
                isize::try_from(index).map_err(|_| argument_error(ruby, "invalid column"))?;
            let value: Value = input.entry(index)?;
            Float::from_value(value)
                .map(Float::to_f64)
                .ok_or_else(|| Error::new(ruby.exception_type_error(), "expected a Float"))
        })
        .collect()
}

fn append(ruby: &Ruby, arena: &NativeFloatRows, input: RArray) -> Result<u32, Error> {
    let values = floats(ruby, input, MAX_FLOAT_WIDTH)?;
    arena.with_rows(ruby, |rows| rows.append(&values))
}

fn row(ruby: &Ruby, arena: &NativeFloatRows, id: u32) -> Result<Vec<f64>, Error> {
    arena.with_rows(ruby, |rows| rows.row(id))
}

fn selection(ruby: &Ruby, input: RArray, span: usize) -> Result<Vec<u32>, Error> {
    selected_rows(input.len(), span).map_err(|message| argument_error(ruby, message))?;
    (0..input.len())
        .map(|index| {
            let index =
                isize::try_from(index).map_err(|_| argument_error(ruby, "invalid row index"))?;
            let value: Value = input.entry(index)?;
            let integer = Integer::from_value(value).ok_or_else(|| {
                Error::new(ruby.exception_type_error(), "expected an Integer row ID")
            })?;
            integer.to_u32()
        })
        .collect()
}

fn gather_rows(
    ruby: &Ruby,
    arena: &NativeFloatRows,
    input: RArray,
    span: usize,
) -> Result<Vec<f64>, Error> {
    let ids = selection(ruby, input, span)?;
    arena.with_rows(ruby, |rows| rows.gather_rows(&ids, span))
}

fn sum_rows(
    ruby: &Ruby,
    arena: &NativeFloatRows,
    input: RArray,
    span: usize,
) -> Result<Vec<f64>, Error> {
    let ids = selection(ruby, input, span)?;
    arena.with_rows(ruby, |rows| rows.sum_rows(&ids, span))
}

#[expect(
    clippy::too_many_arguments,
    reason = "Ruby binding takes explicit selection, values, and span plus the Ruby receiver and VM"
)]
fn weighted_sum_rows(
    ruby: &Ruby,
    arena: &NativeFloatRows,
    input: RArray,
    weights: RArray,
    span: usize,
) -> Result<Vec<f64>, Error> {
    let ids = selection(ruby, input, span)?;
    if weights.len() != ids.len() {
        return Err(argument_error(ruby, "wrong number of weights"));
    }
    let values = floats(ruby, weights, MAX_SELECTED_ROWS)?;
    arena.with_rows(ruby, |rows| rows.weighted_sum_rows(&ids, &values, span))
}

#[expect(
    clippy::too_many_arguments,
    reason = "Ruby binding takes explicit selection, values, and span plus the Ruby receiver and VM"
)]
fn dot_products(
    ruby: &Ruby,
    arena: &NativeFloatRows,
    input: RArray,
    query: RArray,
    span: usize,
) -> Result<Vec<f64>, Error> {
    let ids = selection(ruby, input, span)?;
    let values = floats(ruby, query, MAX_FLOAT_WIDTH * MAX_ROW_SPAN)?;
    arena.with_rows(ruby, |rows| rows.dot_products(&ids, &values, span))
}

pub(super) fn register(ruby: &Ruby, module: RModule) -> Result<(), Error> {
    let class = module.define_class("NativeFloatRows", ruby.class_object())?;
    class.define_singleton_method("new", function!(new, 2))?;
    class.define_method("count", method!(count, 0))?;
    class.define_method("closed?", method!(closed, 0))?;
    class.define_method("close", method!(close, 0))?;
    class.define_method("append", method!(append, 1))?;
    class.define_method("row", method!(row, 1))?;
    class.define_method("gather_rows", method!(gather_rows, 2))?;
    class.define_method("sum_rows", method!(sum_rows, 2))?;
    class.define_method("weighted_sum_rows", method!(weighted_sum_rows, 3))?;
    class.define_method("dot_products", method!(dot_products, 3))?;
    Ok(())
}
