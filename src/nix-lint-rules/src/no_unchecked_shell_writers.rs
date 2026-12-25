use crate::rnix::{SyntaxElement, ast::Ident};
use crate::rowan::ast::AstNode;
use nix_lint_core::{Metadata, Report};

#[nix_lint_macros::lint(
    name = "no-unchecked-shell-writers",
    note = "writeShellScript/writeShellScriptBin found: no shellcheck, no strict mode. Use pkgs.writeShellApplication (lib.getExe for a path).",
    code = 131,
    match_with = NODE_IDENT
)]
/// ## What it does
/// Checks for `writeShellScript` and `writeShellScriptBin` (as `pkgs.…` or a
/// bare argument).
///
/// ## Why is this bad?
/// They write the text as is. `writeShellApplication` runs shellcheck on it at
/// build time and sets `errexit`, `nounset` and `pipefail`, so a broken script
/// fails the build instead of a machine. `lib.getExe` gives its path where a
/// single script file was wanted.
pub struct NoUncheckedShellWriters;

impl Default for NoUncheckedShellWriters {
    fn default() -> Self {
        Self::new()
    }
}

impl NoUncheckedShellWriters {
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
            if name == "writeShellScript" || name == "writeShellScriptBin" {
                return Some(self.report().diagnostic(
                    node.text_range(),
                    format!(
                        "{name} found: use pkgs.writeShellApplication (shellcheck at build time)."
                    ),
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

    fn lint(src: &str) -> Vec<Report> {
        let mut registry = LintRegistry::new();
        registry.register(Box::new(NoUncheckedShellWriters::new()));
        nix_lint_core::lint_file(&registry, std::path::Path::new("dummy.nix"), src).unwrap()
    }

    #[test]
    fn test_write_shell_script_triggers() {
        let reports = lint(r#"pkgs.writeShellScript "x" "echo hi""#);
        assert!(!reports.is_empty());
        assert_eq!(reports[0].code, 131);
    }

    #[test]
    fn test_write_shell_script_bin_argument_triggers() {
        let reports = lint(r#"{ writeShellScriptBin }: writeShellScriptBin "x" "echo hi""#);
        assert!(!reports.is_empty());
    }

    #[test]
    fn test_write_shell_application_no_trigger() {
        let reports = lint(r#"pkgs.writeShellApplication { name = "x"; text = "echo hi"; }"#);
        assert!(reports.is_empty());
    }
}
