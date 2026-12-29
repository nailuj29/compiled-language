mod bif;
pub mod lowering;
pub mod types;

use types::FuncSig;

/// Mangles a function name with its module name and signature.
pub fn mangle(mod_name: &str, name: &str, sig: &FuncSig) -> String {
    format!(
        "$${}{mod_name}{}{name}{}",
        mod_name.len(),
        name.len(),
        sig.mangled(),
    )
}
