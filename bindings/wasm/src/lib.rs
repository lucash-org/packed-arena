//! JavaScript bindings over the shared Rust core.

#![expect(
    clippy::too_many_arguments,
    reason = "Binding methods expose scalar JS parameters instead of ambiguous tuple layouts."
)]

use js_sys::Array;
use packed_arena::{PackedArena as CoreArena, PackedTerms as CoreTerms, Shape, TermKey};
use wasm_bindgen::prelude::*;

const MAX_FUEL: u32 = 100_000_000;
const MAX_FIELDS: usize = packed_arena::packed_arena::MAX_WIDTH;

fn err(message: impl AsRef<str>) -> JsValue {
    js_sys::Error::new(message.as_ref()).into()
}

// Accept only exact primitive JS numbers, never coercible strings or booleans.
fn uint(value: &JsValue, label: &str) -> Result<u32, JsValue> {
    let Some(n) = value.as_f64() else {
        return Err(err(format!("{label} must be an unsigned 32-bit integer")));
    };
    if !n.is_finite() || n < 0.0 || n > f64::from(u32::MAX) || n.fract() != 0.0 {
        return Err(err(format!("{label} must be an unsigned 32-bit integer")));
    }
    Ok(n as u32)
}

fn words(value: &JsValue, maximum: usize) -> Result<Vec<u32>, JsValue> {
    if !Array::is_array(value) {
        return Err(err("fields must be a JavaScript array"));
    }
    let array: &Array = value.unchecked_ref();
    let length = array.length();
    if length as usize > maximum {
        return Err(err("too many fields"));
    }
    (0..length)
        .map(|index| uint(&array.get(index), "field"))
        .collect()
}

fn snapshot(values: &[u32]) -> JsValue {
    let array = Array::new();
    for &value in values {
        array.push(&JsValue::from(value));
    }
    js_sys::Object::freeze(&array).into()
}

fn bounded_fuel(value: &JsValue) -> Result<u64, JsValue> {
    let value = uint(value, "fuel")?;
    if value > MAX_FUEL {
        return Err(err("fuel exceeds the binding limit"));
    }
    Ok(u64::from(value))
}

fn mask(value: &JsValue) -> Result<u8, JsValue> {
    u8::try_from(uint(value, "mask")?).map_err(|_| err("mask exceeds 8 bits"))
}

#[wasm_bindgen]
pub struct PackedArena(CoreArena);

#[wasm_bindgen]
impl PackedArena {
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "number")] width: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] maximum: JsValue,
    ) -> Result<PackedArena, JsValue> {
        CoreArena::new(
            uint(&width, "width")? as usize,
            uint(&maximum, "maximum")? as usize,
        )
        .map(Self)
        .map_err(err)
    }

    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
    }

    pub fn append(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] edges: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] fields: JsValue,
    ) -> Result<u32, JsValue> {
        self.0
            .append(uint(&edges, "edges")?, &words(&fields, MAX_FIELDS)?)
            .map_err(err)
    }

    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn row(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] id: JsValue,
    ) -> Result<JsValue, JsValue> {
        self.0.row(uint(&id, "id")?).map(snapshot).map_err(err)
    }

    pub fn get(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] id: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] column: JsValue,
    ) -> Result<u32, JsValue> {
        self.0
            .get(uint(&id, "id")?, uint(&column, "column")? as usize)
            .map_err(err)
    }

    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn fold(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] edges: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] binders: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] depth: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] flags: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] children: JsValue,
    ) -> Result<JsValue, JsValue> {
        let (id, depth, flags) = self
            .0
            .fold(
                [uint(&edges, "edges")?, uint(&binders, "binders")?],
                [uint(&depth, "depth")?, uint(&flags, "flags")?],
                &words(&children, MAX_FIELDS)?,
            )
            .map_err(err)?;
        Ok(snapshot(&[id, depth, flags]))
    }
}

#[wasm_bindgen]
pub struct PackedTerms(CoreTerms);

#[wasm_bindgen]
impl PackedTerms {
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "number")] maximum: JsValue,
    ) -> Result<PackedTerms, JsValue> {
        CoreTerms::new(uint(&maximum, "maximum")? as usize)
            .map(Self)
            .map_err(err)
    }

    pub fn compact(
        #[wasm_bindgen(unchecked_param_type = "number")] maximum: JsValue,
    ) -> Result<PackedTerms, JsValue> {
        CoreTerms::new_compact(uint(&maximum, "maximum")? as usize)
            .map(Self)
            .map_err(err)
    }

    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
    }

    pub fn variable(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] tag: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] index: JsValue,
    ) -> Result<u32, JsValue> {
        self.0
            .append(
                TermKey {
                    tag: uint(&tag, "tag")?,
                    fields: [uint(&index, "index")?, 0, 0],
                    shape: Shape::Variable,
                },
                0,
            )
            .map_err(err)
    }

    pub fn opaque(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] tag: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] fields: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] flags: JsValue,
    ) -> Result<u32, JsValue> {
        self.0
            .append(
                TermKey {
                    tag: uint(&tag, "tag")?,
                    fields: words(&fields, 3)?
                        .try_into()
                        .map_err(|_| err("expected exactly three fields"))?,
                    shape: Shape::Opaque,
                },
                uint(&flags, "flags")?,
            )
            .map_err(err)
    }

    pub fn composite(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] tag: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] fields: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] edges: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] binders: JsValue,
    ) -> Result<u32, JsValue> {
        self.0
            .append(
                TermKey {
                    tag: uint(&tag, "tag")?,
                    fields: words(&fields, 3)?
                        .try_into()
                        .map_err(|_| err("expected exactly three fields"))?,
                    shape: Shape::Composite {
                        edges: mask(&edges)?,
                        binders: mask(&binders)?,
                    },
                },
                0,
            )
            .map_err(err)
    }

    /// Return a detached, frozen snapshot: [tag, field0, field1, field2,
    /// shape, edges, binders, freeDepth, flags]. Shapes: 0 variable,
    /// 1 opaque, 2 composite.
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn row(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] id: JsValue,
    ) -> Result<JsValue, JsValue> {
        let term = self.0.row(uint(&id, "id")?).map_err(err)?;
        let (shape, edges, binders) = match term.key.shape {
            Shape::Variable => (0, 0, 0),
            Shape::Opaque => (1, 0, 0),
            Shape::Composite { edges, binders } => (2, u32::from(edges), u32::from(binders)),
        };
        let [a, b, c] = term.key.fields;
        Ok(snapshot(&[
            term.key.tag,
            a,
            b,
            c,
            shape,
            edges,
            binders,
            term.free_depth,
            term.flags,
        ]))
    }

    /// Return [resultId, remainingFuel].
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn lift(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] id: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] cutoff: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] amount: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] depth: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] fuel: JsValue,
    ) -> Result<JsValue, JsValue> {
        let mut fuel = bounded_fuel(&fuel)?;
        let id = self
            .0
            .lift_bounded(
                uint(&id, "id")?,
                [
                    uint(&cutoff, "cutoff")?,
                    uint(&amount, "amount")?,
                    uint(&depth, "depth")?,
                ],
                &mut fuel,
            )
            .map_err(err)?;
        Ok(snapshot(&[id, fuel as u32]))
    }

    /// Return [resultId, remainingFuel].
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn substitute(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] id: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] replacement: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] depth: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] fuel: JsValue,
    ) -> Result<JsValue, JsValue> {
        let mut fuel = bounded_fuel(&fuel)?;
        let id = self
            .0
            .substitute_bounded(
                uint(&id, "id")?,
                [uint(&replacement, "replacement")?, uint(&depth, "depth")?],
                &mut fuel,
            )
            .map_err(err)?;
        Ok(snapshot(&[id, fuel as u32]))
    }

    /// Iterative deep lift with the core's explicit depth ceiling.
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn lift_deep(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] id: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] cutoff: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] amount: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] depth: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] fuel: JsValue,
    ) -> Result<JsValue, JsValue> {
        let mut fuel = bounded_fuel(&fuel)?;
        let id = self
            .0
            .lift_deep_bounded(
                uint(&id, "id")?,
                [
                    uint(&cutoff, "cutoff")?,
                    uint(&amount, "amount")?,
                    uint(&depth, "depth")?,
                ],
                &mut fuel,
            )
            .map_err(err)?;
        Ok(snapshot(&[id, fuel as u32]))
    }

    /// Iterative deep substitution with the core's explicit depth ceiling.
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn substitute_deep(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] id: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] replacement: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] depth: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] fuel: JsValue,
    ) -> Result<JsValue, JsValue> {
        let mut fuel = bounded_fuel(&fuel)?;
        let id = self
            .0
            .substitute_deep_bounded(
                uint(&id, "id")?,
                [uint(&replacement, "replacement")?, uint(&depth, "depth")?],
                &mut fuel,
            )
            .map_err(err)?;
        Ok(snapshot(&[id, fuel as u32]))
    }

    /// Clear memo tables without removing immutable rows.
    pub fn refresh(&mut self) {
        self.0.refresh();
    }
}
