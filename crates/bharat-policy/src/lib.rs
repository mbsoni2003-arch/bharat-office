//! **bharat-policy** — enterprise policy precedence (`Cloud > Group > Local`),
//! command disable lists (analogous to ADMX / Cloud Policy), and pluggable AI provider descriptors.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProviderKind {
    #[default]
    None,
    LocalOllama,
    CloudApiKey,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyConfig {
    pub disabled_commands: BTreeSet<String>,
    pub block_internet_macros: bool,
    pub block_web_addins: bool,
    pub default_sensitivity_label: Option<String>,
    pub ai_provider: AiProviderKind,
}

impl PolicyConfig {
    /// Merge `higher` precedence policy over `base` (implements `Cloud > Group > Local`).
    pub fn merge_over(&self, higher: &PolicyConfig) -> PolicyConfig {
        let mut disabled_commands = self.disabled_commands.clone();
        disabled_commands.extend(higher.disabled_commands.iter().cloned());
        PolicyConfig {
            disabled_commands,
            block_internet_macros: self.block_internet_macros || higher.block_internet_macros,
            block_web_addins: self.block_web_addins || higher.block_web_addins,
            default_sensitivity_label: higher
                .default_sensitivity_label
                .clone()
                .or_else(|| self.default_sensitivity_label.clone()),
            ai_provider: if higher.ai_provider != AiProviderKind::None {
                higher.ai_provider
            } else {
                self.ai_provider
            },
        }
    }

    pub fn is_command_enabled(&self, id: &str) -> bool {
        !self.disabled_commands.contains(id)
    }
}

/// Resolve effective policy using Microsoft 365 precedence: `Cloud > Group > Local`.
pub fn resolve_effective_policy(
    local: &PolicyConfig,
    group: &PolicyConfig,
    cloud: &PolicyConfig,
) -> PolicyConfig {
    local.merge_over(group).merge_over(cloud)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_policy_overrides_group_and_local() {
        let local = PolicyConfig {
            default_sensitivity_label: Some("General".into()),
            ..Default::default()
        };
        let mut group = PolicyConfig {
            block_internet_macros: true,
            ..Default::default()
        };
        group.disabled_commands.insert("tools.macros".into());
        let cloud = PolicyConfig {
            default_sensitivity_label: Some("Confidential".into()),
            ai_provider: AiProviderKind::LocalOllama,
            ..Default::default()
        };

        let eff = resolve_effective_policy(&local, &group, &cloud);
        assert!(eff.block_internet_macros);
        assert!(!eff.is_command_enabled("tools.macros"));
        assert!(eff.is_command_enabled("format.bold"));
        assert_eq!(eff.default_sensitivity_label.as_deref(), Some("Confidential"));
        assert_eq!(eff.ai_provider, AiProviderKind::LocalOllama);
    }
}
