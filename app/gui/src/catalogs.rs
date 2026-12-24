//! The catalogs of `toolbox-services`, checked here against the icons the
//! window bundles.

#[cfg(test)]
mod tests;

pub use toolbox_services::catalogs::{
    AppCatalogs, Build, CatalogId, Catalogs, DATA_SOURCE, Toggles, catalog_dir_from_env, icon_names,
};
