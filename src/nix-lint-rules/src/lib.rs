//! Built-in lint rules.
//!
//! This crate provides all lint rules. Each rule is a struct that implements
//! the `Rule` trait and is annotated with `#[lint(...)]` for metadata.
//!
//! Re-exports `rnix` and `rowan` from `nix-lint-core` so rule files can use
//! them via `crate::rnix::` and `crate::rowan::` without declaring direct deps.

pub use nix_lint_core::rnix;
pub use nix_lint_core::rowan;

pub mod bool_equals_true;
mod builtin_namespaces;
pub mod flakes_options_in_default;
pub mod module_imports;
pub mod no_any_type;
pub mod no_builtin_readfile_secrets;
pub mod no_cross_module_option_reads;
pub mod no_cross_namespace_writes;
pub mod no_cross_part_module_wiring;
pub mod no_cross_part_self;
pub mod no_defaults;
pub mod no_firewall_disable;
pub mod no_implicit_defaults;
pub mod no_lookup_path;
pub mod no_missing_description;
pub mod no_mkdefault;
pub mod no_mkforce;
pub mod no_mkif_true;
pub mod no_nix_env;
pub mod no_optional;
pub mod no_rec;
pub mod no_unchecked_shell_writers;
pub mod no_secrets;
pub mod no_with_pkgs_lib;
pub mod one_program_per_part;
pub mod require_flake_parts;

pub mod secrets_in_hosts_only;

pub mod default_nix_imports;
pub mod no_option_in_hosts;
pub mod option_nix_restricted_to_hosts;
pub mod unused_options;

pub use bool_equals_true::BoolEqualsTrue;
pub use default_nix_imports::DefaultNixImports;
pub use flakes_options_in_default::FlakesOptionsInDefaultOrHostsOption;
pub use module_imports::ModuleImports;
pub use no_any_type::NoAnyType;
pub use no_builtin_readfile_secrets::NoBuiltinReadfileSecrets;
pub use no_cross_module_option_reads::NoCrossModuleOptionReads;
pub use no_cross_namespace_writes::NoCrossNamespaceWrites;
pub use no_cross_part_module_wiring::NoCrossPartModuleWiring;
pub use no_cross_part_self::NoCrossPartSelf;
pub use no_defaults::NoDefaults;
pub use no_firewall_disable::NoFirewallDisable;
pub use no_implicit_defaults::NoImplicitDefaults;
pub use no_lookup_path::NoLookupPath;
pub use no_missing_description::NoMissingDescription;
pub use no_mkdefault::NoMkDefault;
pub use no_mkforce::NoMkForce;
pub use no_mkif_true::NoMkIfTrue;
pub use no_nix_env::NoNixEnv;
pub use no_option_in_hosts::NoOptionInHosts;
pub use no_optional::NoOptional;
pub use no_rec::NoRec;
pub use no_unchecked_shell_writers::NoUncheckedShellWriters;
pub use no_secrets::NoSecrets;
pub use no_with_pkgs_lib::NoWithPkgsLib;
pub use one_program_per_part::OneProgramPerPart;
pub use option_nix_restricted_to_hosts::OptionNixRestrictedToHosts;
pub use require_flake_parts::RequireFlakeParts;
pub use secrets_in_hosts_only::SecretsInHostsOnly;
pub use unused_options::UnusedOptions;
