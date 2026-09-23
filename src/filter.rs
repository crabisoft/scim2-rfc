mod attribute_path;
mod check;
mod evaluate;
mod parser;
mod syntax;

pub use attribute_path::AttributePath;
pub(crate) use attribute_path::find_by_name;
pub(crate) use evaluate::has_value;
pub(crate) use parser::patch_path;
pub use syntax::{CompareOperator, CompareValue, Filter};
