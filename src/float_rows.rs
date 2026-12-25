//! Bounded immutable Float64 rows and indexed column reductions.
use crate::PackedArena;

/// Largest width of a floating-point row, measured in Float64 values.
pub const MAX_FLOAT_WIDTH: usize = 8;
/// Largest number of physical rows selected by one gather or sum.
pub const MAX_SELECTED_ROWS: usize = 4096;
/// Largest number of adjacent rows per selected row ID.
pub const MAX_ROW_SPAN: usize = 32;

/// A bounded arena for finite Float64 payloads. Values are stored as pairs of
/// unsigned 32-bit words in the same packed storage used by structural rows.
#[derive(Debug)]
pub struct FloatRows {
    rows: PackedArena,
    width: usize,
}

impl FloatRows {
    /// Creates an immutable-row arena without allocating the maximum up front.
    /// Width is 1–8 floats; the underlying arena determines the byte budget.
    pub fn new(width: usize, maximum: usize) -> Result<Self, String> {
        if !(1..=MAX_FLOAT_WIDTH).contains(&width) {
            return Err(String::from("invalid Float64 row width"));
        }
        Ok(Self {
            rows: PackedArena::new(width * 2, maximum)?,
            width,
        })
    }

    /// The number of floats in a physical row.
    pub const fn width(&self) -> usize {
        self.width
    }

    /// The number of appended rows.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether the arena contains no rows.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Exact allocated backing capacity, excluding allocator overhead.
    pub fn row_capacity_bytes(&self) -> usize {
        self.rows.row_capacity_bytes()
    }

    /// Append a finite row of exact width; failure appends nothing.
    pub fn append(&mut self, row: &[f64]) -> Result<u32, String> {
        if row.len() != self.width || row.iter().any(|value| !value.is_finite()) {
            return Err(String::from("invalid Float64 row width or nonfinite value"));
        }
        let mut buffer = [0_u32; MAX_FLOAT_WIDTH * 2];
        let words = buffer
            .get_mut(..self.width * 2)
            .ok_or("invalid Float64 row width")?;
        for (pair, value) in words.chunks_exact_mut(2).zip(row) {
            for (word, bytes) in pair.iter_mut().zip(value.to_le_bytes().chunks_exact(4)) {
                let bytes = <[u8; 4]>::try_from(bytes).map_err(|_| "invalid Float64 word")?;
                *word = u32::from_le_bytes(bytes);
            }
        }
        self.rows.append(0, words)
    }

    /// Returns an owned snapshot of the exact row, including signed zero.
    pub fn row(&self, id: u32) -> Result<Vec<f64>, String> {
        self.gather_rows(&[id], 1)
    }

    /// Gathers all selected rows in input order into a flat owned snapshot.
    /// Repeated IDs repeat their values; span selects adjacent physical rows.
    pub fn gather_rows(&self, ids: &[u32], span: usize) -> Result<Vec<f64>, String> {
        let count = selected_rows(ids.len(), span)?;
        let mut result = Vec::new();
        result
            .try_reserve_exact(count * self.width)
            .map_err(|_| "Float64 gather allocation failed")?;
        self.visit(ids, span, |_, _, words| {
            for pair in words.chunks_exact(2) {
                result.push(decode(pair)?);
            }
            Ok(())
        })?;
        Ok(result)
    }

    /// Sums selected rows independently by column with Neumaier compensated
    /// summation, in selection order. Empty input gives zero in every column.
    /// Duplicate IDs contribute repeatedly. Nonfinite results are rejected.
    pub fn sum_rows(&self, ids: &[u32], span: usize) -> Result<Vec<f64>, String> {
        self.reduce_rows(ids, None, span)
    }

    /// Weighted column sums with one finite weight per selected ID.
    /// A repeated ID receives its own weight, in selection order.
    pub fn weighted_sum_rows(
        &self,
        ids: &[u32],
        weights: &[f64],
        span: usize,
    ) -> Result<Vec<f64>, String> {
        selected_rows(ids.len(), span)?;
        if weights.len() != ids.len() || weights.iter().any(|value| !value.is_finite()) {
            return Err(String::from("invalid Float64 weights"));
        }
        self.reduce_rows(ids, Some(weights), span)
    }

    fn reduce_rows(
        &self,
        ids: &[u32],
        weights: Option<&[f64]>,
        span: usize,
    ) -> Result<Vec<f64>, String> {
        selected_rows(ids.len(), span)?;
        let mut sums = vec![CompensatedSum::default(); span * self.width];
        self.visit(ids, span, |selection, part, words| {
            let start = part * self.width;
            let columns = sums
                .get_mut(start..start + self.width)
                .ok_or("invalid sum column")?;
            let weight = weights.map_or(Ok(1.0), |values| {
                values.get(selection).copied().ok_or("missing weight")
            })?;
            for (sum, pair) in columns.iter_mut().zip(words.chunks_exact(2)) {
                sum.add(decode(pair)? * weight);
            }
            Ok(())
        })?;
        sums.into_iter().map(CompensatedSum::finish).collect()
    }

    /// Compensated dot product of a finite query with each selected record.
    /// Query width must be physical width times span. Returns one score per ID.
    pub fn dot_products(
        &self,
        ids: &[u32],
        query: &[f64],
        span: usize,
    ) -> Result<Vec<f64>, String> {
        selected_rows(ids.len(), span)?;
        if query.len() != span * self.width || query.iter().any(|value| !value.is_finite()) {
            return Err(String::from("invalid Float64 query"));
        }
        let mut sums = vec![CompensatedSum::default(); ids.len()];
        self.visit(ids, span, |selection, part, words| {
            let start = part * self.width;
            let vector = query
                .get(start..start + self.width)
                .ok_or("invalid query segment")?;
            let sum = sums.get_mut(selection).ok_or("invalid selected row")?;
            for (pair, weight) in words.chunks_exact(2).zip(vector) {
                sum.add(decode(pair)? * weight);
            }
            Ok(())
        })?;
        sums.into_iter().map(CompensatedSum::finish).collect()
    }

    fn visit(
        &self,
        ids: &[u32],
        span: usize,
        mut consume: impl FnMut(usize, usize, &[u32]) -> Result<(), String>,
    ) -> Result<(), String> {
        for (selection, &id) in ids.iter().enumerate() {
            for part in 0..span {
                let offset = u32::try_from(part).map_err(|_| "invalid row span")?;
                let selected = id.checked_add(offset).ok_or("selected row ID overflow")?;
                consume(selection, part, self.rows.row(selected)?)?;
            }
        }
        Ok(())
    }
}

/// Validate selection length before allocating or touching any row.
pub fn selected_rows(count: usize, span: usize) -> Result<usize, String> {
    if !(1..=MAX_ROW_SPAN).contains(&span) {
        return Err(String::from("invalid Float64 row span"));
    }
    count
        .checked_mul(span)
        .filter(|total| *total <= MAX_SELECTED_ROWS)
        .ok_or_else(|| String::from("Float64 selection limit exceeded"))
}

fn decode(pair: &[u32]) -> Result<f64, String> {
    match *pair {
        [low, high] => Ok(f64::from_bits(u64::from(low) | (u64::from(high) << 32))),
        _ => Err(String::from("invalid packed Float64 pair")),
    }
}

#[derive(Clone, Copy, Default)]
struct CompensatedSum {
    sum: f64,
    correction: f64,
}
impl CompensatedSum {
    fn add(&mut self, value: f64) {
        let next = self.sum + value;
        self.correction += if self.sum.abs() >= value.abs() {
            (self.sum - next) + value
        } else {
            (value - next) + self.sum
        };
        self.sum = next;
    }

    fn finish(self) -> Result<f64, String> {
        let result = self.sum + self.correction;
        if result.is_finite() {
            Ok(result)
        } else {
            Err(String::from("Float64 reduction is not finite"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_rows_and_signed_zero() {
        let mut rows = FloatRows::new(2, 2).unwrap();
        assert!(rows.is_empty());
        let id = rows.append(&[-0.0, f64::MIN_POSITIVE]).unwrap();
        assert_eq!(id, 0);
        let row = rows.row(id).unwrap();
        assert_eq!(
            row.iter().map(|value| value.to_bits()).collect::<Vec<_>>(),
            vec![(-0.0f64).to_bits(), f64::MIN_POSITIVE.to_bits()]
        );
        assert_eq!(rows.width(), 2);
        assert_eq!(rows.len(), 1);
        assert!(rows.row_capacity_bytes() >= 16);
    }

    #[test]
    fn duplicate_ids_spans_and_empty_selection() {
        let mut rows = FloatRows::new(2, 4).unwrap();
        let first = rows.append(&[1.2, 3.4]).unwrap();
        let second = rows.append(&[2.1, 4.2]).unwrap();
        assert_eq!(
            rows.gather_rows(&[second, first, second], 1),
            Ok(vec![2.1, 4.2, 1.2, 3.4, 2.1, 4.2])
        );
        assert_eq!(
            rows.sum_rows(&[first, second, first], 1),
            Ok(vec![4.5, 11.0])
        );
        assert_eq!(rows.sum_rows(&[first], 2), Ok(vec![1.2, 3.4, 2.1, 4.2]));
        assert_eq!(rows.sum_rows(&[], 2), Ok(vec![0.0; 4]));
        assert_eq!(rows.gather_rows(&[], 1), Ok(vec![]));
    }

    #[test]
    fn compensation_and_overflow() {
        let mut rows = FloatRows::new(1, 4).unwrap();
        let large = rows.append(&[1e16]).unwrap();
        let small = rows.append(&[1.0]).unwrap();
        let negative = rows.append(&[-1e16]).unwrap();
        let huge = rows.append(&[f64::MAX]).unwrap();
        assert_eq!(rows.sum_rows(&[large, small, negative], 1), Ok(vec![1.0]));
        assert!(rows.sum_rows(&[huge, huge], 1).is_err());
    }

    #[test]
    fn weighted_sums_and_dot_products() {
        let mut rows = FloatRows::new(2, 4).unwrap();
        let first = rows.append(&[1.0, 2.0]).unwrap();
        let second = rows.append(&[3.0, 4.0]).unwrap();
        assert_eq!(
            rows.weighted_sum_rows(&[first, second, first], &[2.0, -1.0, 3.0], 1),
            Ok(vec![2.0, 6.0])
        );
        assert_eq!(
            rows.dot_products(&[first, second, first], &[2.0, -1.0], 1),
            Ok(vec![0.0, 2.0, 0.0])
        );
        assert_eq!(
            rows.dot_products(&[first], &[2.0, -1.0, 1.0, 0.0], 2),
            Ok(vec![3.0])
        );
        assert_eq!(rows.weighted_sum_rows(&[], &[], 2), Ok(vec![0.0; 4]));
        assert_eq!(rows.dot_products(&[], &[1.0, 2.0], 1), Ok(vec![]));
    }

    #[test]
    fn malformed_numeric_reductions_are_rejected() {
        let mut rows = FloatRows::new(2, 3).unwrap();
        let id = rows.append(&[f64::MAX, 0.0]).unwrap();
        assert!(rows.weighted_sum_rows(&[id], &[], 1).is_err());
        assert!(rows.weighted_sum_rows(&[id], &[f64::INFINITY], 1).is_err());
        assert!(rows.weighted_sum_rows(&[id], &[2.0], 1).is_err());
        assert!(rows.dot_products(&[id], &[1.0], 1).is_err());
        assert!(rows.dot_products(&[id], &[0.0, f64::NAN], 1).is_err());
        let message = String::from("Float64 reduction is not finite");
        assert_eq!(rows.dot_products(&[id], &[2.0, 0.0], 1), Err(message));
        assert!(rows.dot_products(&[1], &[1.0, 1.0], 1).is_err());
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn malformed_rows_fail_without_mutating() {
        assert!(FloatRows::new(0, 2).is_err());
        assert!(FloatRows::new(9, 2).is_err());
        assert!(FloatRows::new(8, 100_000_000).is_err());
        let mut rows = FloatRows::new(2, 2).unwrap();
        assert!(rows.append(&[1.0]).is_err());
        assert!(rows.append(&[f64::NAN, 0.0]).is_err());
        assert!(rows.append(&[0.0, f64::INFINITY]).is_err());
        assert!(rows.is_empty());
    }

    #[test]
    fn selection_bounds_fail_without_mutating() {
        let mut rows = FloatRows::new(2, 2).unwrap();
        let id = rows.append(&[1.0, 2.0]).unwrap();
        assert!(rows.row(1).is_err());
        assert!(rows.gather_rows(&[id], 0).is_err());
        assert!(rows.gather_rows(&[id], 2).is_err());
        assert!(rows.sum_rows(&[u32::MAX], 2).is_err());
        assert!(rows.sum_rows(&vec![id; MAX_SELECTED_ROWS + 1], 1).is_err());
        assert!(selected_rows(usize::MAX, MAX_ROW_SPAN).is_err());
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn weighted_spans_and_compensated_products() {
        let mut rows = FloatRows::new(2, 3).unwrap();
        for row in [[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]] {
            rows.append(&row).unwrap();
        }
        assert_eq!(
            rows.weighted_sum_rows(&[0, 1], &[2.0, -1.0], 2),
            Ok(vec![-1.0, 0.0, 1.0, 2.0])
        );
        let mut column = FloatRows::new(1, 3).unwrap();
        for value in [1e16, 1.0, -1e16] {
            column.append(&[value]).unwrap();
        }
        assert_eq!(
            column.weighted_sum_rows(&[0, 1, 2], &[1.0, 1.0, 1.0], 1),
            Ok(vec![1.0])
        );
        assert_eq!(column.dot_products(&[0], &[1.0; 3], 3), Ok(vec![1.0]));
    }

    #[test]
    fn exact_span_and_selection_limits() {
        let mut rows = FloatRows::new(1, MAX_ROW_SPAN).unwrap();
        for _ in 0..MAX_ROW_SPAN {
            rows.append(&[1.0]).unwrap();
        }
        let selections = MAX_SELECTED_ROWS / MAX_ROW_SPAN;
        assert_eq!(
            rows.sum_rows(&vec![0; selections], MAX_ROW_SPAN),
            Ok(vec![128.0; MAX_ROW_SPAN])
        );
        assert!(
            rows.sum_rows(&vec![0; selections + 1], MAX_ROW_SPAN)
                .is_err()
        );
        assert!(rows.sum_rows(&[0], MAX_ROW_SPAN + 1).is_err());
        assert_eq!(rows.sum_rows(&[0; MAX_SELECTED_ROWS], 1), Ok(vec![4096.0]));
    }

    #[test]
    fn full_arena_and_invalid_queries_are_rejected() {
        assert!(FloatRows::new(1, 0).is_err());
        let mut rows = FloatRows::new(1, 1).unwrap();
        assert!(rows.append(&[f64::NEG_INFINITY]).is_err());
        rows.append(&[1.0]).unwrap();
        assert!(rows.append(&[2.0]).is_err());
        assert_eq!(rows.len(), 1);
        assert_eq!(rows.row(0), Ok(vec![1.0]));
        assert!(rows.dot_products(&[], &[], 1).is_err());
        assert!(rows.dot_products(&[], &[f64::NAN], 1).is_err());
    }
}
