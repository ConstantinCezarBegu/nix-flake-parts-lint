use crate::rnix::{
    SyntaxElement, SyntaxKind,
    ast::{Attr, Expr, Ident, Select},
};
use crate::rowan::ast::AstNode;
use nix_lint_core::{Metadata, Report};

#[nix_lint_macros::lint(
    name = "no-cross-part-self",
    note = "A flake part reads another part's data through self. Pass it in as an option or a function argument from hosts/ instead.",
    code = 128,
    severity = Error,
    match_with = NODE_IDENT
)]
/// ## What it does
/// Flags `self` used to reach another flake part's data: `self.<attr>` other
/// than `self.modules.*` (a part wiring its own modules), and `self`
/// interpolated into a string or path (`"${self}/packages/foo.nix"`).
///
/// Files under `hosts/` (host wiring, the composition layer), `rules/` (checks
/// reading the flake's outputs) and the root `flake.nix` are exempt.
///
/// ## Why is this bad?
/// A part reading another part's catalog couples its evaluation to that part
/// being loaded and can't be lifted out on its own. Hosts select from a part's
/// catalog and pass the result in; parts take it as an option or argument.
pub struct NoCrossPartSelf;

impl Default for NoCrossPartSelf {
    fn default() -> Self {
        Self::new()
    }
}

/// The composition layer and check tooling may read any part's data.
fn exempt(file_path: &std::path::Path) -> bool {
    let in_dir = |dir: &str| file_path.components().any(|c| c.as_os_str() == dir);
    // As secrets-in-hosts-only (rule 123): flake.nix wires the parts together.
    let is_flake = file_path.file_name().is_some_and(|n| n == "flake.nix");
    in_dir("hosts") || in_dir("rules") || is_flake
}

impl NoCrossPartSelf {
    fn check(
        &self,
        node: &SyntaxElement,
        file_path: &std::path::Path,
        _src: &str,
    ) -> Option<Report> {
        let SyntaxElement::Node(node) = node else {
            return None;
        };
        let ident = Ident::cast(node.clone())?;
        if ident.to_string() != "self" || exempt(file_path) {
            return None;
        }
        let parent = node.parent()?;
        match parent.kind() {
            // `self.<attr>...`: allowed only as `self.modules.*`, and only
            // when `self` is the selected value, not part of the attrpath.
            SyntaxKind::NODE_SELECT => {
                let select = Select::cast(parent.clone())?;
                let Some(Expr::Ident(base)) = select.expr() else {
                    return None;
                };
                if base.syntax() != node {
                    return None;
                }
                let first = select.attrpath()?.attrs().next()?;
                let name = match first {
                    Attr::Ident(i) => i.to_string(),
                    other => other.syntax().to_string(),
                };
                if name == "modules" {
                    return None;
                }
                Some(self.report().diagnostic(
                    parent.text_range(),
                    format!(
                        "self.{name} read outside hosts/: pass it in as an option or argument from hosts/ instead."
                    ),
                ))
            }
            // `"${self}/..."`: reading a file of another part by path.
            SyntaxKind::NODE_INTERPOL => Some(self.report().diagnostic(
                parent.text_range(),
                "${self} interpolated outside hosts/: a part reaching into another part's files. Pass the value in from hosts/ instead.",
            )),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nix_lint_core::LintRegistry;

    fn make_registry() -> LintRegistry {
        let mut registry = LintRegistry::new();
        registry.register(Box::new(NoCrossPartSelf::new()));
        registry
    }

    fn lint(path: &str, src: &str) -> Vec<Report> {
        nix_lint_core::lint_file(&make_registry(), std::path::Path::new(path), src).unwrap()
    }

    #[test]
    fn test_self_catalog_read_triggers() {
        let reports = lint(
            "development/ai/opencode.nix",
            r#"{ self, ... }: { x = self.megatronPorts."llama-server"; }"#,
        );
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].code, 128);
    }

    #[test]
    fn test_inherit_from_self_triggers() {
        let reports = lint(
            "vm/android.nix",
            r#"{ self, ... }: { inherit (self.androidSdk) platformVersions; }"#,
        );
        assert_eq!(reports.len(), 1);
    }

    #[test]
    fn test_self_path_interpolation_triggers() {
        let reports = lint(
            "development/nixvim/lang/lsp.nix",
            r#"{ pkgs, self, ... }: pkgs.callPackage "${self}/packages/kotlin-lsp.nix" { }"#,
        );
        assert_eq!(reports.len(), 1);
    }

    #[test]
    fn test_self_modules_allowed() {
        let reports = lint(
            "shell/default.nix",
            r#"{ self, ... }: { flake.modules.nixos.shell.imports = [ self.modules.nixos.ssh ]; }"#,
        );
        assert!(reports.is_empty());
    }

    #[test]
    fn test_hosts_allowed() {
        let reports = lint(
            "hosts/optimus/development/opencode-option.nix",
            r#"{ self, ... }: { x = self.opencode.bundles self.megatronPorts."llama-server"; }"#,
        );
        assert!(reports.is_empty());
    }

    #[test]
    fn test_rules_and_root_flake_allowed() {
        assert!(
            lint(
                "rules/default.nix",
                r#"{ self, ... }: self.darwinConfigurations"#
            )
            .is_empty()
        );
        assert!(lint("flake.nix", r#"{ self, ... }: self.packages"#).is_empty());
    }

    #[test]
    fn test_self_as_parameter_or_attr_name_not_flagged() {
        // The pattern entry, `inherit self;`, and `x.self` aren't reads of
        // another part's data.
        let reports = lint(
            "nixos/default.nix",
            r#"{ self, ... }: { inherit self; y = foo.self; }"#,
        );
        assert!(reports.is_empty());
    }
}
