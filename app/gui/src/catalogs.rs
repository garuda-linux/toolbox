//! The catalogs of `toolbox-services`, checked here against the icons the
//! window bundles.

#[cfg(test)]
mod tests;

pub use toolbox_services::catalogs::{
    AppCatalogs, CatalogId, Catalogs, DEVELOPMENT, Toggles, catalog_dir_from_env, icon_names,
};
