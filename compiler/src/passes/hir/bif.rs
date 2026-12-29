use std::{collections::HashMap, sync::LazyLock};

use crate::passes::hir::{
    mangle,
    types::{FuncSig, Type},
};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BIFDescriptor {
    pub link_name: String,
    pub sig: FuncSig,
}

impl BIFDescriptor {
    fn new(name: &str, sig: FuncSig) -> Self {
        Self {
            link_name: mangle("bif", name, &sig),
            sig,
        }
    }
}

pub static BIFS: LazyLock<HashMap<String, Vec<BIFDescriptor>>> = LazyLock::new(|| {
    let mut map = HashMap::new();

    map.insert(
        "print".to_string(),
        vec![
            BIFDescriptor::new(
                "print",
                FuncSig {
                    param_types: vec![Type::String],
                    return_type: None,
                },
            ),
            BIFDescriptor::new(
                "print",
                FuncSig {
                    param_types: vec![Type::Float],
                    return_type: None,
                },
            ),
            BIFDescriptor::new(
                "print",
                FuncSig {
                    param_types: vec![Type::Int],
                    return_type: None,
                },
            ),
            BIFDescriptor::new(
                "print",
                FuncSig {
                    param_types: vec![Type::Bool],
                    return_type: None,
                },
            ),
        ],
    );

    map.insert(
        "println".to_string(),
        vec![
            BIFDescriptor::new(
                "println",
                FuncSig {
                    param_types: vec![Type::String],
                    return_type: None,
                },
            ),
            BIFDescriptor::new(
                "println",
                FuncSig {
                    param_types: vec![Type::Int],
                    return_type: None,
                },
            ),
            BIFDescriptor::new(
                "println",
                FuncSig {
                    param_types: vec![Type::Float],
                    return_type: None,
                },
            ),
            BIFDescriptor::new(
                "println",
                FuncSig {
                    param_types: vec![Type::Bool],
                    return_type: None,
                },
            ),
        ],
    );

    map.insert(
        "toString".to_string(),
        vec![
            BIFDescriptor::new(
                "toString",
                FuncSig {
                    param_types: vec![Type::Int],
                    return_type: Some(Type::String),
                },
            ),
            BIFDescriptor::new(
                "toString",
                FuncSig {
                    param_types: vec![Type::Float],
                    return_type: Some(Type::String),
                },
            ),
            BIFDescriptor::new(
                "toString",
                FuncSig {
                    param_types: vec![Type::Bool],
                    return_type: Some(Type::String),
                },
            ),
        ],
    );

    map
});
