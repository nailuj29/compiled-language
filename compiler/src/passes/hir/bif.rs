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
                link_name: "__bif_print".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::String],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "__bif_printFloat".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Float],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "__bif_printInt".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Int],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "__bif_printBool".to_string(),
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
                link_name: "__bif_println".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::String],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "__bif_printlnInt".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Int],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "__bif_printlnFloat".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Float],
                    return_type: None,
                },
            },
            BIFDescriptor {
                link_name: "__bif_printlnBool".to_string(),
                sig: FuncSig {
                    param_types: vec![Type::Bool],
                    return_type: None,
                },
            },
        ],
    );

    map
});
