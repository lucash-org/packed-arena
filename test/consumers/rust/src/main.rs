use packed_arena::{FloatRows, PackedArena, PackedTerms, Shape, TermKey};

fn rows() -> Result<(), String> {
    let mut arena = PackedArena::new(2, 100_000)?;
    let child = arena.append(0, &[42, 0])?;
    let parent = arena.append(1, &[child, 7])?;
    assert_eq!(arena.row(parent)?, &[child, 7]);
    Ok(())
}

fn rewrites(mut terms: PackedTerms) -> Result<(), String> {
    let variable = terms.append(TermKey { tag: 0, fields: [0, 0, 0], shape: Shape::Variable }, 0)?;
    let atom = terms.append(TermKey { tag: 1, fields: [42, 0, 0], shape: Shape::Opaque }, 0)?;
    let shape = Shape::Composite { edges: 0b11, binders: 0 };
    let application = terms.append(TermKey { tag: 3, fields: [variable, atom, 0], shape }, 0)?;

    let mut fuel = 100;
    let lifted = terms.lift_bounded(application, [0, 2, 100], &mut fuel)?;
    assert!(fuel < 100);
    let lifted_variable = terms.row(lifted)?.key.fields[0];
    assert_eq!(terms.row(lifted_variable)?.key.fields[0], 2);
    assert_eq!(terms.row(lifted)?.key.fields[1], atom);

    let replaced = terms.substitute_bounded(application, [atom, 100], &mut fuel)?;
    assert_eq!(terms.row(replaced)?.key.fields, [atom, atom, 0]);
    assert_eq!(terms.row(application)?.key.fields, [variable, atom, 0]);
    assert!(terms.lift_bounded(application, [0, 3, 100], &mut 0).is_err());
    Ok(())
}

fn float_rows() -> Result<(), String> {
    let mut rows = FloatRows::new(2, 100)?;
    let first = rows.append(&[1.2, 3.4])?;
    let second = rows.append(&[2.1, 4.2])?;
    assert_eq!(rows.row(first)?, [1.2, 3.4]);
    assert_eq!(rows.sum_rows(&[first, second, first], 1)?, [4.5, 11.0]);
    assert_eq!(rows.weighted_sum_rows(&[first, second], &[2.0, 1.0], 1)?, [4.5, 11.0]);
    assert_eq!(rows.dot_products(&[first, second], &[1.0, 0.0], 1)?, [1.2, 2.1]);
    assert!(rows.append(&[f64::NAN, 0.0]).is_err());
    Ok(())
}

fn main() -> Result<(), String> {
    rows()?;
    float_rows()?;
    rewrites(PackedTerms::new(100)?)?;
    rewrites(PackedTerms::new_compact(100)?)?;
    println!("packed-arena Rust consumer passed");
    Ok(())
}
