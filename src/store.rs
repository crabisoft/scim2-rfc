//! The provisioning of resources: the rules that a service provider applies
//! before it stores a resource.

mod port;
mod prepare;
mod provision;
pub use port::{ScimGroupStore, ScimUserStore};
pub use prepare::{PreparedUser, prepare_group, prepare_user};
pub use provision::{
    create_group, create_user, delete_group, delete_user, get_group, get_user, replace_group,
    replace_user,
};
