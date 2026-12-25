use crate::rnix::{SyntaxElement, ast::Ident};
use crate::rowan::ast::AstNode;
use nix_lint_core::{Metadata, Report};

#[nix_lint_macros::lint(
    name = "no-implicit-defaults",
    note = "lib.mkEnableOption/mkPackageOption found: they carry a default. Use lib.mkOption with a type, set per host.",
    code = 130,
    match_with = NODE_IDENT
)]
/// ## What it does
/// Checks for `lib.mkEnableOption` and `lib.mkPackageOption`.
///
/// ## Why is this bad?
/// Both declare an option with a default (false, or the named package), the
/// same thing rule 113 (no-defaults) catches when it's spelled out: every
/// custom option must be set explicitly per host.
pub struct NoImplicitDefaults;

impl Default for NoImplicitDefaults {
    fn default() -> Self {
        Self::new()
    }
}

impl NoImplicitDefaults {
    fn check(
        &self,
        node: &SyntaxElement,
        _file_path: &std::path::Path,
        _src: &str,
    ) -> Option<Report> {
        if let SyntaxElement::Node(node) = node
            && let Some(ident) = Ident::cast(node.clone())
        {
            let name = ident.to_string();
            if (name == "mkEnableOption" || name == "mkPackageOption")
                && let Some(parent) = node.parent()
                && let Some(grandparent) = parent.parent()
                && let Some(select) = crate::rnix::ast::Select::cast(grandparent.clone())
                && let Some(expr) = select.expr()
                && expr.syntax().to_string() == "lib"
            {
                return Some(self.report().diagnostic(
                    node.text_range(),
                    format!("lib.{name} found: it carries a default. Use lib.mkOption with a type instead."),
                ));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nix_lint_core::LintRegistry;

    fn make_registry() -> LintRegistry {
        let mut registry = LintRegistry::new();
        registry.register(Box::new(NoImplicitDefaults::new()));
        registry
    }

    fn lint(src: &str) -> Vec<Report> {
        nix_lint_core::lint_file(&make_registry(), std::path::Path::new("dummy.nix"), src).unwrap()
    }

    #[test]
    fn test_mk_enable_option_triggers() {
        let reports = lint(r#"{ options.x = lib.mkEnableOption "x"; }"#);
        assert!(!reports.is_empty());
        assert_eq!(reports[0].code, 130);
    }

    #[test]
    fn test_mk_package_option_triggers() {
        let reports = lint(r#"{ options.x = lib.mkPackageOption pkgs "hello" { }; }"#);
        assert!(!reports.is_empty());
    }

    #[test]
    fn test_mk_option_no_trigger() {
        let reports =
            lint(r#"{ options.x = lib.mkOption { type = lib.types.bool; description = "x"; }; }"#);
        assert!(reports.is_empty());
    }
}
