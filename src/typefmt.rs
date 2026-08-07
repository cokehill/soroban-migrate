//! Renders `stellar_xdr` `ScSpecTypeDef` values as short, readable type
//! strings (e.g. `Vec<Address>`, `Option<i128>`, `Map<Symbol,i128>`,
//! `BytesN<32>`, `Udt(OrderStatus)`), so the rest of the tool never has to
//! deal with the XDR enum directly.

use stellar_xdr::{ScSpecTypeDef, ScSpecTypeMap};

pub fn type_to_string(t: &ScSpecTypeDef) -> String {
    match t {
        ScSpecTypeDef::Val => "Val".to_string(),
        ScSpecTypeDef::Bool => "bool".to_string(),
        ScSpecTypeDef::Void => "()".to_string(),
        ScSpecTypeDef::Error => "Error".to_string(),
        ScSpecTypeDef::U32 => "u32".to_string(),
        ScSpecTypeDef::I32 => "i32".to_string(),
        ScSpecTypeDef::U64 => "u64".to_string(),
        ScSpecTypeDef::I64 => "i64".to_string(),
        ScSpecTypeDef::Timepoint => "Timepoint".to_string(),
        ScSpecTypeDef::Duration => "Duration".to_string(),
        ScSpecTypeDef::U128 => "u128".to_string(),
        ScSpecTypeDef::I128 => "i128".to_string(),
        ScSpecTypeDef::U256 => "U256".to_string(),
        ScSpecTypeDef::I256 => "I256".to_string(),
        ScSpecTypeDef::Bytes => "Bytes".to_string(),
        ScSpecTypeDef::String => "String".to_string(),
        ScSpecTypeDef::Symbol => "Symbol".to_string(),
        ScSpecTypeDef::Address => "Address".to_string(),
        ScSpecTypeDef::MuxedAddress => "MuxedAddress".to_string(),
        ScSpecTypeDef::Option(inner) => format!("Option<{}>", type_to_string(&inner.value_type)),
        ScSpecTypeDef::Result(inner) => format!(
            "Result<{}, {}>",
            type_to_string(&inner.ok_type),
            type_to_string(&inner.error_type)
        ),
        ScSpecTypeDef::Vec(inner) => format!("Vec<{}>", type_to_string(&inner.element_type)),
        ScSpecTypeDef::Map(inner) => map_to_string(inner),
        ScSpecTypeDef::Tuple(inner) => {
            let parts: Vec<String> = inner.value_types.iter().map(type_to_string).collect();
            format!("({})", parts.join(", "))
        }
        ScSpecTypeDef::BytesN(inner) => format!("BytesN<{}>", inner.n),
        ScSpecTypeDef::Udt(inner) => format!("Udt({})", inner.name),
    }
}

fn map_to_string(m: &ScSpecTypeMap) -> String {
    format!(
        "Map<{}, {}>",
        type_to_string(&m.key_type),
        type_to_string(&m.value_type)
    )
}
