use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use crate::rnix::{
    Root, SyntaxKind, SyntaxNode,
    ast::{Attr, AttrpathValue, Expr, Select},
};
use crate::rowan::ast::AstNode;
use nix_lint_core::{FileLevelReport, FileLevelRule, Severity};

/// Flags a part wiring in a module another part defines: `self.modules.<type>.<name>`
/// referenced from a top-level directory other than the one whose file
/// defines `flake.modules.<type>.<name>`.
///
/// Each part exposes its modules through its own aggregators (e.g.
/// `nixos.shell` importing `shell/`'s `nixos.ssh`), and hosts import those; a
/// base module reaching into `shell/` for `nixos.ssh` bypasses that. Exempt:
/// references under `hosts/` and in `flake.nix` (the composition layer), and
/// modules defined by a file at the repository root (shared foundation such
/// as `impermanence.nix`).
pub struct NoCrossPartModuleWiring;

impl NoCrossPartModuleWiring {
    pub fn new() -> Self {
        Self
    }
}

impl Default for NoCrossPartModuleWiring {
    fn default() -> Self {
        Self::new()
    }
}

/// Name of a static attribute (`foo` or `"foo"`); None for `${dynamic}` ones.
fn attr_name(attr: &Attr) -> Option<String> {
    match attr {
        Attr::Ident(i) => Some(i.to_string()),
        Attr::Str(s) => {
            let text = s.syntax().to_string();
            let inner = text.strip_prefix('"')?.strip_suffix('"')?;
            (!inner.contains("${")).then(|| inner.to_string())
        }
        Attr::Dynamic(_) => None,
    }
}

/// The full attribute path of a binding, through the attrsets enclosing it:
/// `flake.modules = { nixos.ssh = ...; }` gives flake.modules.nixos.ssh.
fn full_path(binding: &AttrpathValue) -> Option<Vec<String>> {
    let mut segments: Vec<Vec<String>> = Vec::new();
    let mut current = Some(binding.syntax().clone());
    while let Some(node) = current {
        if let Some(apv) = AttrpathValue::cast(node.clone()) {
            let names: Option<Vec<String>> =
                apv.attrpath()?.attrs().map(|a| attr_name(&a)).collect();
            segments.push(names?);
        }
        current = node.parent();
    }
    segments.reverse();
    Some(segments.concat())
}

/// `[type, name]` when the path defines `flake.modules.<type>.<name>` (or
/// `config.flake.modules...`).
fn module_def(path: &[String]) -> Option<(String, String)> {
    let path = path.strip_prefix(&["config".to_string()]).unwrap_or(path);
    match path {
        [f, m, t, n, ..] if f == "flake" && m == "modules" => Some((t.clone(), n.clone())),
        _ => None,
    }
}

/// `self.modules.<type>.<name>` references in a file.
fn module_refs(root: &SyntaxNode) -> Vec<(String, String)> {
    root.descendants()
        .filter(|n| n.kind() == SyntaxKind::NODE_SELECT)
        .filter_map(|n| {
            let select = Select::cast(n)?;
            let Some(Expr::Ident(base)) = select.expr() else {
                return None;
            };
            if base.to_string() != "self" {
                return None;
            }
            let names: Vec<String> = select
                .attrpath()?
                .attrs()
                .map(|a| attr_name(&a))
                .collect::<Option<_>>()?;
            match names.as_slice() {
                [m, t, n, ..] if m == "modules" => Some((t.clone(), n.clone())),
                _ => None,
            }
        })
        .collect()
}

/// The directory every file sits under: the project root.
fn common_root(paths: &[PathBuf]) -> PathBuf {
    let mut root: Vec<Component> = match paths.first() {
        Some(p) => p
            .parent()
            .map(|d| d.components().collect())
            .unwrap_or_default(),
        None => return PathBuf::new(),
    };
    for path in &paths[1..] {
        let dir: Vec<Component> = path
            .parent()
            .map(|d| d.components().collect())
            .unwrap_or_default();
        let shared = root.iter().zip(&dir).take_while(|(a, b)| a == b).count();
        root.truncate(shared);
    }
    root.iter().collect()
}

/// First directory under the root, or None for a file at the root itself.
fn top_dir(path: &Path, root: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let mut comps = rel.components();
    let first = comps.next()?;
    comps.next()?; // a file directly at the root has no top directory
    Some(first.as_os_str().to_string_lossy().into_owned())
}

impl FileLevelRule for NoCrossPartModuleWiring {
    fn code(&self) -> u32 {
        129
    }
    fn name(&self) -> &'static str {
        "no-cross-part-module-wiring"
    }
    fn severity(&self) -> Severity {
        Severity::Error
    }
    fn note(&self) -> &'static str {
        "A part wires in a module another part defines. Expose it through the defining part's own aggregator and import that from hosts/."
    }

    fn validate_file(&self, _path: &Path, _content: &str) -> Option<FileLevelReport> {
        None
    }

    fn validate_project(&self, files: &[(String, String)]) -> Vec<FileLevelReport> {
        let parsed: Vec<(PathBuf, SyntaxNode)> = files
            .iter()
            .map(|(p, c)| (PathBuf::from(p), Root::parse(c).syntax()))
            .collect();
        let paths: Vec<PathBuf> = parsed.iter().map(|(p, _)| p.clone()).collect();
        let root = common_root(&paths);

        // Which file defines each module.
        let mut defined_in: HashMap<(String, String), PathBuf> = HashMap::new();
        for (path, syntax) in &parsed {
            for node in syntax.descendants() {
                if let Some(apv) = AttrpathValue::cast(node)
                    && let Some(full) = full_path(&apv)
                    && let Some(key) = module_def(&full)
                {
                    defined_in.entry(key).or_insert_with(|| path.clone());
                }
            }
        }

        let mut reports = Vec::new();
        for (path, syntax) in &parsed {
            let rel = path.strip_prefix(&root).unwrap_or(path);
            let in_hosts = rel
                .components()
                .next()
                .is_some_and(|c| c.as_os_str() == "hosts");
            let is_flake = path.file_name().is_some_and(|n| n == "flake.nix");
            if in_hosts || is_flake {
                continue;
            }
            let Some(from) = top_dir(path, &root) else {
                continue;
            };
            let mut seen = std::collections::HashSet::new();
            for (t, n) in module_refs(syntax) {
                let Some(def) = defined_in.get(&(t.clone(), n.clone())) else {
                    continue;
                };
                // Root files (e.g. impermanence.nix) are shared foundation.
                let Some(owner) = top_dir(def, &root) else {
                    continue;
                };
                if owner != from && seen.insert((t.clone(), n.clone())) {
                    reports.push(FileLevelReport {
                        file: path.to_string_lossy().into_owned(),
                        message: format!(
                            "self.modules.{t}.{n} is defined in {owner}/ but wired in from {from}/: give {owner}/ an aggregator for it and import that from hosts/."
                        ),
                        note: self.note(),
                        code: self.code(),
                        severity: self.severity(),
                    });
                }
            }
        }
        reports
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(p, c)| (p.to_string(), c.to_string()))
            .collect()
    }

    const SHELL_SSH: (&str, &str) = (
        "./shell/ssh.nix",
        r#"_: { flake.modules = { nixos.ssh = { }; homeManager.ssh = { }; }; }"#,
    );

    #[test]
    fn base_reaching_into_another_part_reports() {
        let reports = NoCrossPartModuleWiring::new().validate_project(&files(&[
            SHELL_SSH,
            (
                "./nixos/default.nix",
                r#"{ self, ... }: { flake.modules.nixos.base.imports = [ self.modules.nixos.ssh ]; }"#,
            ),
        ]));
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].code, 129);
        assert!(reports[0].message.contains("nixos.ssh"));
    }

    #[test]
    fn own_aggregator_allowed() {
        let reports = NoCrossPartModuleWiring::new().validate_project(&files(&[
            SHELL_SSH,
            (
                "./shell/default.nix",
                r#"{ self, ... }: { flake.modules.nixos.shell.imports = [ self.modules.nixos.ssh ]; }"#,
            ),
        ]));
        assert!(reports.is_empty());
    }

    #[test]
    fn hosts_and_flake_allowed() {
        let reports = NoCrossPartModuleWiring::new().validate_project(&files(&[
            SHELL_SSH,
            (
                "./hosts/optimus/imports.nix",
                r#"{ self }: { modules = [ self.modules.nixos.ssh ]; }"#,
            ),
            ("./flake.nix", r#"{ self }: self.modules.nixos.ssh"#),
        ]));
        assert!(reports.is_empty());
    }

    #[test]
    fn root_foundation_file_allowed() {
        let reports = NoCrossPartModuleWiring::new().validate_project(&files(&[
            ("./impermanence.nix", r#"_: { flake.modules.nixos.impermanence = { }; }"#),
            (
                "./nixos/default.nix",
                r#"{ self, ... }: { flake.modules.nixos.base.imports = [ self.modules.nixos.impermanence ]; }"#,
            ),
        ]));
        assert!(reports.is_empty());
    }

    #[test]
    fn config_flake_modules_and_quoted_names_found() {
        let reports = NoCrossPartModuleWiring::new().validate_project(&files(&[
            ("./vm/viewer.nix", r#"_: { config.flake.modules.homeManager."virt-viewer" = { }; }"#),
            (
                "./services/default.nix",
                r#"{ self, ... }: { flake.modules.homeManager.services.imports = [ self.modules.homeManager.virt-viewer ]; }"#,
            ),
        ]));
        assert_eq!(reports.len(), 1);
        assert!(reports[0].message.contains("vm/"));
    }

    #[test]
    fn absolute_paths_work() {
        let reports = NoCrossPartModuleWiring::new().validate_project(&files(&[
            ("/home/u/nix/shell/ssh.nix", SHELL_SSH.1),
            (
                "/home/u/nix/darwin/default.nix",
                r#"{ self, ... }: { config.flake.modules.darwin.base.imports = [ self.modules.nixos.ssh ]; }"#,
            ),
        ]));
        assert_eq!(reports.len(), 1);
    }
}
