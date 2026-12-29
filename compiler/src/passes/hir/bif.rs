use std::{collections::HashMap, sync::LazyLock};

use crate::passes::hir::types::{FuncSig, Type};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BIFDescriptor {
    pub link_name: String,
    pub sig: FuncSig,
}

pub static BIFS: LazyLock<HashMap<String, Vec<BIFDescriptor>>> = LazyLock::new(|| {
    let mut map = HashMap::new();

    map.insert(
        "print".to_string(),
        vec![
            BIFDescriptor {
                link_name: "$$3bif5print1sv".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::String],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "$$3bif5print1fv".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Float],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "$$3bif5print1iv".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Int],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "$$3bif5print1bv".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Bool],
                    return_type: None,
                },
            },
        ],
    );

    map.insert(
        "println".to_string(),
        vec![
            BIFDescriptor {
                link_name: "$$3bif7println1sv".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::String],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "$$3bif7println1iv".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Int],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "$$3bif7println1fv".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Float],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "$$3bif7println1bv".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Bool],
                    return_type: None,
                },
            },
        ],
    );

    map.insert(
        "toString".to_string(),
        vec![
            BIFDescriptor {
                link_name: "$$3bif8toString1is".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Int],
                    return_type: Some(Type::String),
                },
            },
            BIFDescriptor {
                link_name: "$$3bif8toString1fs".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Float],
                    return_type: Some(Type::String),
                },
            },
            BIFDescriptor {
                link_name: "$$3bif8toString1bs".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Bool],
                    return_type: Some(Type::String),
                },
            },
        ],
    );

    map
});
