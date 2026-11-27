use std::path::Path;

use nix_lint_core::{FileLevelReport, FileLevelRule, Severity};
use regex::Regex;

pub struct FlakesOptionsInDefaultOrHostsOption;

impl FlakesOptionsInDefaultOrHostsOption {
    pub fn new() -> Self {
        Self
    }
}

impl Default for FlakesOptionsInDefaultOrHostsOption {
    fn default() -> Self {
        Self::new()
    }
}

/// Extract top-level namespaces from a `config = { ... }` or `options = { ... }` block.
/// Looks for `key = ` patterns at the top level of the block (indented once).
fn extract_top_level_ns(content: &str, keyword: &str) -> Vec<String> {
    // `config`/`options` starting a path only: not a nested attribute of the
    // same name, such as home-manager's `wayland.windowManager.sway.config`.
    // (The regex crate has no lookbehind, so the preceding character, if any,
    // is part of the match.)
    let block_re =
        Regex::new(&format!(r"(?:^|[^.\w]){}\s*=\s*\{{", regex::escape(keyword))).unwrap();
    let ns_re = Regex::new(
        r"(?m)^\s*([a-zA-Z_][a-zA-Z0-9_\-]*(?:\.[a-zA-Z_][a-zA-Z0-9_\-]*)*)\s*(?:=|=\s*\{)",
    )
    .unwrap();

    let mut result = Vec::new();
    for m in block_re.find_iter(content) {
        let start = m.start();
        let block_content_str = &content[start..];
        // Extract only the block content (stop at unmatched closing brace)
        let mut depth = 1;
        let mut end = start + m.end();
        for (i, ch) in block_content_str.chars().enumerate() {
            end = start + i;
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
        let block_slice = &content[m.end()..end];
        for cap in ns_re.captures_iter(block_slice) {
            if let Some(key) = cap.get(1) {
                let full_key = key.as_str();
                let segments: Vec<&str> = full_key.split('.').collect();
                // For `programs` use the second segment (e.g. programs.ssh → ssh);
                // for everything else use the first segment (e.g. config.user → user).
                let ns = if segments.first() == Some(&"programs") {
                    segments.get(1).copied().unwrap_or(full_key)
                } else {
                    segments.first().copied().unwrap_or(full_key)
                };
                // Skip nixpkgs and other special keys that are expected to group multiple things
                if ns == "nixpkgs"
                    || ns == "home-manager"
                    || ns == "imports"
                    || ns == "allowUnfree"
                    || ns == "android_sdk"
                    || ns == "overlays"
                {
                    continue;
                }
                result.push(ns.to_string());
            }
        }
    }
    result
}

impl FileLevelRule for FlakesOptionsInDefaultOrHostsOption {
    fn code(&self) -> u32 {
        121
    }
    fn name(&self) -> &'static str {
        "flakes-options-in-default-or-hosts-option"
    }
    fn severity(&self) -> Severity {
        Severity::Error
    }
    fn note(&self) -> &'static str {
        "Every config.X.Y should be in its own Y-option.nix file. default.nix is allowed for shared configs."
    }

    fn validate_file(&self, path: &Path, content: &str) -> Option<FileLevelReport> {
        let path_str = path.to_string_lossy();

        // Only apply to files inside hosts/ directories
        if !path_str.contains("/hosts/") && !path_str.starts_with("hosts/") {
            return None;
        }

        // default.nix is handled by rule 127 (default-nix-imports), skip here
        if path.file_name().is_some_and(|n| n == "default.nix") {
            return None;
        }

        let file_name = path.file_name().and_then(|n| n.to_str())?;

        // Check for `config = { ... }` or `options = { ... }` blocks with multiple namespaces
        for keyword in ["config", "options"] {
            let top_ns = extract_top_level_ns(content, keyword);
            if top_ns.len() > 1 {
                return Some(FileLevelReport {
                    file: path_str.into_owned(),
                    message: format!(
                        "Defines multiple {} namespaces ({}) but file is '{}'",
                        keyword,
                        top_ns.join(", "),
                        file_name
                    ),
                    note: self.note(),
                    code: self.code(),
                    severity: self.severity(),
                });
            }
            if top_ns.len() == 1 {
                let ns = &top_ns[0];
                let expected = format!("{}-option.nix", ns);
                if file_name == expected {
                    continue;
                }
                return Some(FileLevelReport {
                    file: path_str.into_owned(),
                    message: format!(
                        "Defines {}.{} but file is '{}', expected '{}'",
                        keyword, ns, file_name, expected
                    ),
                    note: self.note(),
                    code: self.code(),
                    severity: self.severity(),
                });
            }
        }

        // Fallback: match config.X or options.X direct patterns, again only
        // where `config`/`options` starts the path (see extract_top_level_ns).
        let config_re = Regex::new(
            r"(?m)(?:^|[^.\w])(config|options)\.([a-zA-Z_][a-zA-Z0-9_\-]*(?:\.[a-zA-Z_][a-zA-Z0-9_\-]*)*)\s*=",
        )
        .unwrap();
        if !config_re.is_match(content) {
            return None;
        }

        for cap in config_re.captures_iter(content) {
            let full_match = cap.get(2)?.as_str();
            let segments: Vec<&str> = full_match.split('.').collect();
            let ns = if segments.first() == Some(&"programs") {
                segments.get(1).copied().unwrap_or(full_match)
            } else {
                segments.first().copied().unwrap_or(full_match)
            };
            // Skip special keys
            if ns == "nixpkgs"
                || ns == "home-manager"
                || ns == "imports"
                || ns == "allowUnfree"
                || ns == "android_sdk"
                || ns == "overlays"
            {
                continue;
            }
            let qualifier = cap.get(1)?.as_str();
            let expected = format!("{}-option.nix", ns);
            if file_name == expected {
                continue;
            }
            return Some(FileLevelReport {
                file: path_str.into_owned(),
                message: format!(
                    "Defines {}.{} but file is '{}', expected '{}'",
                    qualifier, ns, file_name, expected
                ),
                note: self.note(),
                code: self.code(),
                severity: self.severity(),
            });
        }

        None
    }

    fn validate_project(&self, _files: &[(String, String)]) -> Vec<FileLevelReport> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn make_path(name: &str) -> PathBuf {
        PathBuf::from(format!("/tmp/test/{}", name))
    }

    #[test]
    fn test_default_nix_valid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.myService.foo = lib.mkOption { type = lib.types.bool; };
        }"#;
        let report = rule.validate_file(&make_path("default.nix"), content);
        assert!(report.is_none(), "default.nix should be valid");
    }

    #[test]
    fn test_deeply_nested_default_nix_valid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.wayland.sway = lib.mkOption { type = lib.types.bool; };
        }"#;
        let report = rule.validate_file(&make_path("wayland/sway/controls/default.nix"), content);
        assert!(
            report.is_none(),
            "deeply nested default.nix should be valid"
        );
    }

    #[test]
    fn test_git_option_nix_valid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.git.autocrlf = lib.mkOption { type = lib.types.str; };
        }"#;
        let report = rule.validate_file(&make_path("autocrlf-option.nix"), content);
        assert!(report.is_none(), "autocrlf-option.nix should be valid");
    }

    #[test]
    fn test_ssh_option_nix_valid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.programs.ssh.knownHosts = {};
        }"#;
        let report = rule.validate_file(&make_path("ssh-option.nix"), content);
        assert!(report.is_none(), "ssh-option.nix should be valid");
    }

    #[test]
    fn test_hosts_ssh_nix_invalid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.programs.ssh.knownHosts = {};
        }"#;
        let report = rule.validate_file(&make_path("hosts/programs.nix"), content);
        assert!(report.is_some(), "hosts/programs.nix should be invalid");
        assert!(
            report.unwrap().message.contains("ssh-option.nix"),
            "Should suggest ssh-option.nix"
        );
    }

    #[test]
    fn test_hosts_option_nix_valid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.myService.foo = lib.mkOption { type = lib.types.bool; };
        }"#;
        let report = rule.validate_file(&make_path("hosts/myService-option.nix"), content);
        assert!(
            report.is_none(),
            "hosts/myService-option.nix should be valid"
        );
    }

    #[test]
    fn test_hosts_config_nix_invalid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.myService.foo = lib.mkOption { type = lib.types.bool; };
        }"#;
        let report = rule.validate_file(&make_path("hosts/config.nix"), content);
        assert!(report.is_some(), "hosts/config.nix should be invalid");
        assert!(
            report.unwrap().message.contains("myService-option.nix"),
            "Should suggest myService-option.nix"
        );
    }

    #[test]
    fn test_config_pattern_invalid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ config }: {
          config.myService.foo = true;
        }"#;
        let report = rule.validate_file(&make_path("hosts/config.nix"), content);
        assert!(
            report.is_some(),
            "hosts/config.nix should flag config.myService"
        );
        assert!(
            report.unwrap().message.contains("myService-option.nix"),
            "Should suggest myService-option.nix"
        );
    }

    #[test]
    fn test_git_nix_invalid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.git.autocrlf = lib.mkOption { type = lib.types.str; };
        }"#;
        let report = rule.validate_file(&make_path("hosts/git.nix"), content);
        assert!(report.is_some(), "hosts/git.nix should be invalid");
        assert!(
            report.unwrap().message.contains("git-option.nix"),
            "Should suggest git-option.nix"
        );
    }

    #[test]
    fn test_no_options_no_report() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ pkgs }: {
          packages.myPackage = pkgs.hello;
        }"#;
        let report = rule.validate_file(&make_path("default.nix"), content);
        assert!(report.is_none());
    }

    #[test]
    fn test_hosts_secrets_server_default_nix_valid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.secretspecToml = lib.mkOption { type = lib.types.path; };
        }"#;
        let report = rule.validate_file(&make_path("hosts/secrets/server/default.nix"), content);
        assert!(
            report.is_none(),
            "hosts/secrets/server/default.nix should be valid"
        );
    }

    #[test]
    fn test_sway_svalboard_single_file_invalid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.wayland.sway.svalboard.workspace-move-focus = lib.mkOption { type = lib.types.bool; };
        }"#;
        let report = rule.validate_file(
            &make_path("hosts/wayland/sway/controls/svalboard/workspace-move-focus.nix"),
            content,
        );
        assert!(
            report.is_some(),
            "workspace-move-focus.nix should be invalid"
        );
        assert!(
            report.unwrap().message.contains("wayland-option.nix"),
            "Should suggest wayland-option.nix (first segment)"
        );
    }

    #[test]
    fn test_kernel_nix_invalid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          options.boot.kernelParams = [ "ttm.pages_limit=32505856" ];
        }"#;
        let report = rule.validate_file(&make_path("hosts/boot.nix"), content);
        assert!(report.is_some(), "hosts/boot.nix should be invalid");
    }

    #[test]
    fn test_user_nix_multiple_namespaces() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ config, pkgs, ... }: {
          config = {
            user.hostname = "test";
            networking.hostName = "test";
            session.user = "test";
            nixos.cpuType = "amd";
            sway.keybindingLayout = "qwerty";
            home-manager.users.test.home.packages = [];
          };
        }"#;
        let report = rule.validate_file(&make_path("hosts/user.nix"), content);
        assert!(report.is_some(), "user.nix should flag multiple namespaces");
        let msg = report.unwrap().message;
        assert!(
            msg.contains("user.nix") && msg.contains("user, networking, session, nixos, sway"),
            "Should list first segments, got: {}",
            msg
        );
    }

    #[test]
    fn test_single_namespace_config_block_valid() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ lib }: {
          config = {
            wayland.sway.enable = true;
          };
        }"#;
        let report = rule.validate_file(&make_path("hosts/wayland-option.nix"), content);
        assert!(
            report.is_none(),
            "wayland-option.nix with single namespace should be valid"
        );
    }

    #[test]
    fn test_config_nix_multiple_namespaces() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ config, ... }: {
          config = {
            user.hostname = "test";
            networking.hostName = "test";
            nixpkgs.hostPlatform = "x86_64-linux";
          };
        }"#;
        let report = rule.validate_file(&make_path("hosts/config.nix"), content);
        assert!(
            report.is_some(),
            "config.nix should flag multiple namespaces"
        );
        let msg = report.unwrap().message;
        assert!(
            msg.contains("user, networking"),
            "Should list first segments excluding nixpkgs, got: {}",
            msg
        );
    }

    #[test]
    fn test_nested_home_manager_config_not_a_namespace() {
        // home-manager's sway module has its own `config` attribute; setting
        // it from a host's sway-option.nix is not a top-level config.X.
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ getSecret, lib, ... }:
{
  home-manager.users.${getSecret "hostname"}.wayland = {
    sway.controls.keybindingLayout = "svalboard";
    windowManager.sway.config.output = {
      "DP-2" = {
        mode = "2560x1440@60Hz";
        position = "0 0";
      };
    };
    windowManager.sway.config = {
      workspaceOutputAssign = [ ];
    };
  };
}"#;
        let report = rule.validate_file(&make_path("hosts/optimus/wayland/sway-option.nix"), content);
        assert!(
            report.is_none(),
            "a nested `sway.config` should not count as a config namespace, got: {:?}",
            report.map(|r| r.message)
        );
    }

    #[test]
    fn test_top_level_config_dot_still_flagged() {
        let rule = FlakesOptionsInDefaultOrHostsOption::new();
        let content = r#"{ ... }: {
  config.networking.hostName = "test";
}"#;
        let report = rule.validate_file(&make_path("hosts/test/wayland/sway-option.nix"), content);
        assert!(
            report.is_some(),
            "a top-level config.networking in sway-option.nix should still be flagged"
        );
    }
}
