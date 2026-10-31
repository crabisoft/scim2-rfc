//! The provisioning of resources: the rules that a service provider applies
//! before it stores a resource.

mod list;
mod port;
mod prepare;
mod provision;
pub use list::{ListQuery, Listed};
pub use port::{ScimGroupStore, ScimUserStore};
pub use prepare::{PasswordChange, PreparedUser, prepare_group, prepare_user};
pub use provision::{
    create_group, create_user, delete_group, delete_user, get_group, get_user, list_groups,
    list_users, patch_group, patch_user, replace_group, replace_user,
};
