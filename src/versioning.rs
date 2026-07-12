use crate::fallback::FallbackConfig;

/// A single saved configuration version.
#[derive(Debug, Clone)]
pub struct ConfigVersion {
    id: String,
    timestamp: chrono::DateTime<chrono::Utc>,
    config: FallbackConfig,
    stable: bool,
    notes: String,
}

impl ConfigVersion {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn timestamp(&self) -> chrono::DateTime<chrono::Utc> {
        self.timestamp
    }
    pub fn config(&self) -> &FallbackConfig {
        &self.config
    }
    pub fn is_stable(&self) -> bool {
        self.stable
    }
    pub fn notes(&self) -> &str {
        &self.notes
    }
}

/// Difference between two config versions.
#[derive(Debug, Clone)]
pub struct ConfigDiff {
    pub from_id: String,
    pub to_id: String,
    pub features_enabled: Vec<String>,
    pub features_disabled: Vec<String>,
    pub features_degraded_changed: Vec<String>,
    pub capability_pct_change: f64,
}

/// Manages a set of versioned fallback configurations.
#[derive(Debug, Clone)]
pub struct VersionManager {
    versions: Vec<ConfigVersion>,
    active: String,
}

impl Default for VersionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl VersionManager {
    /// Create a new empty manager.
    pub fn new() -> Self {
        Self {
            versions: Vec::new(),
            active: String::new(),
        }
    }

    /// Save a new config version, returning it.
    pub fn save(&mut self, config: FallbackConfig) -> ConfigVersion {
        let id = format!("v{}", self.versions.len() + 1);
        let version = ConfigVersion {
            id: id.clone(),
            timestamp: chrono::Utc::now(),
            config,
            stable: false,
            notes: String::new(),
        };
        self.versions.push(version.clone());
        self.active = id;
        version
    }

    /// Save with explicit id (used in tests).
    pub fn save_with_id(&mut self, config: FallbackConfig, id: &str) -> ConfigVersion {
        let version = ConfigVersion {
            id: id.to_string(),
            timestamp: chrono::Utc::now(),
            config,
            stable: false,
            notes: String::new(),
        };
        // Check if it already exists (replace)
        if let Some(pos) = self.versions.iter().position(|v| v.id == id) {
            self.versions[pos] = version.clone();
        } else {
            self.versions.push(version.clone());
        }
        self.active = id.to_string();
        version
    }

    /// Activate a specific version by id.
    pub fn activate(&mut self, id: &str) -> Result<(), String> {
        if self.versions.iter().any(|v| v.id == id) {
            self.active = id.to_string();
            Ok(())
        } else {
            Err(format!("version '{id}' not found"))
        }
    }

    /// Rollback to the previous version before the active one.
    /// Returns the id of the now-active version, or an error.
    pub fn rollback(&mut self) -> Result<String, String> {
        if self.versions.len() < 2 {
            return Err("no previous version to rollback to".into());
        }

        // Find the currently active version index
        let active_idx = self
            .versions
            .iter()
            .position(|v| v.id == self.active)
            .unwrap_or(self.versions.len() - 1);

        if active_idx == 0 {
            return Err("already at the first version, cannot rollback".into());
        }

        let rollback_to = &self.versions[active_idx - 1];
        self.active = rollback_to.id.clone();
        Ok(self.active.clone())
    }

    /// Mark a version as stable.
    pub fn mark_stable(&mut self, id: &str) -> Result<(), String> {
        if let Some(v) = self.versions.iter_mut().find(|v| v.id == id) {
            v.stable = true;
            Ok(())
        } else {
            Err(format!("version '{id}' not found"))
        }
    }

    /// Get the active config.
    pub fn active_config(&self) -> Option<&FallbackConfig> {
        self.versions
            .iter()
            .find(|v| v.id == self.active)
            .map(|v| &v.config)
    }

    /// Get the active version id.
    pub fn active_id(&self) -> &str {
        &self.active
    }

    /// Get a list of all versions.
    pub fn versions(&self) -> &[ConfigVersion] {
        &self.versions
    }

    /// Compute a diff between two version IDs.
    pub fn diff(&self, v1: &str, v2: &str) -> Result<ConfigDiff, String> {
        let c1 = self
            .versions
            .iter()
            .find(|v| v.id == v1)
            .ok_or_else(|| format!("version '{v1}' not found"))?;
        let c2 = self
            .versions
            .iter()
            .find(|v| v.id == v2)
            .ok_or_else(|| format!("version '{v2}' not found"))?;

        let f1 = &c1.config;
        let f2 = &c2.config;

        let features_enabled: Vec<String> = f2
            .enabled_features()
            .iter()
            .filter(|f| !f1.enabled_features().contains(f))
            .cloned()
            .collect();

        let features_disabled: Vec<String> = f1
            .enabled_features()
            .iter()
            .filter(|f| !f2.enabled_features().contains(f))
            .cloned()
            .collect();

        let features_degraded_changed: Vec<String> = {
            let f1_degraded: Vec<&str> = f1
                .degraded_features()
                .iter()
                .map(|(n, _)| n.as_str())
                .collect();
            let f2_degraded: Vec<&str> = f2
                .degraded_features()
                .iter()
                .map(|(n, _)| n.as_str())
                .collect();
            let mut changed = Vec::new();
            for n in &f1_degraded {
                if !f2_degraded.contains(n) {
                    changed.push(n.to_string());
                }
            }
            for n in &f2_degraded {
                if !f1_degraded.contains(n) {
                    changed.push(n.to_string());
                }
            }
            changed
        };

        let capability_pct_change = f2.estimated_capability_pct() - f1.estimated_capability_pct();

        Ok(ConfigDiff {
            from_id: v1.to_string(),
            to_id: v2.to_string(),
            features_enabled,
            features_disabled,
            features_degraded_changed,
            capability_pct_change,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device_profile::DeviceProfile;
    use crate::fallback::generate;
    use crate::feature::{ComputeClass, DeviceTier, Feature};

    fn make_config(tier: DeviceTier, enabled: Vec<&str>) -> FallbackConfig {
        FallbackConfig::new(
            tier,
            enabled.iter().map(|s| s.to_string()).collect(),
            vec![],
            vec![],
            100.0,
        )
    }

    #[test]
    fn save_and_retrieve() {
        let mut vm = VersionManager::new();
        let config = make_config(DeviceTier::Mcu, vec!["pid", "gps"]);
        let version = vm.save(config);
        assert_eq!(version.id(), "v1");
        assert_eq!(vm.active_id(), "v1");
        assert_eq!(vm.versions().len(), 1);
    }

    #[test]
    fn activate_switches_active() {
        let mut vm = VersionManager::new();
        let c1 = make_config(DeviceTier::Mcu, vec!["pid"]);
        let c2 = make_config(DeviceTier::Sbc, vec!["pid", "gps"]);
        vm.save(c1);
        let v2 = vm.save(c2);
        assert_eq!(vm.active_id(), v2.id());
        vm.activate("v1").unwrap();
        assert_eq!(vm.active_id(), "v1");
    }

    #[test]
    fn activate_unknown_returns_error() {
        let mut vm = VersionManager::new();
        let result = vm.activate("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn rollback_to_previous() {
        let mut vm = VersionManager::new();
        vm.save(make_config(DeviceTier::Mcu, vec!["pid"]));
        vm.save(make_config(DeviceTier::Sbc, vec!["pid", "gps"]));
        assert_eq!(vm.active_id(), "v2");
        vm.rollback().unwrap();
        assert_eq!(vm.active_id(), "v1");
    }

    #[test]
    fn rollback_too_few_versions() {
        let mut vm = VersionManager::new();
        vm.save(make_config(DeviceTier::Mcu, vec!["pid"]));
        let result = vm.rollback();
        assert!(result.is_err());
    }

    #[test]
    fn mark_stable() {
        let mut vm = VersionManager::new();
        vm.save(make_config(DeviceTier::Mcu, vec!["pid"]));
        vm.mark_stable("v1").unwrap();
        assert!(vm.versions()[0].is_stable());
    }

    #[test]
    fn mark_stable_unknown() {
        let mut vm = VersionManager::new();
        let result = vm.mark_stable("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn diff_between_versions() {
        let mut vm = VersionManager::new();
        vm.save(make_config(DeviceTier::Mcu, vec!["pid"]));
        vm.save(make_config(DeviceTier::Sbc, vec!["pid", "gps", "chart"]));

        let diff = vm.diff("v1", "v2").unwrap();
        assert_eq!(diff.from_id, "v1");
        assert_eq!(diff.to_id, "v2");
        assert_eq!(diff.features_enabled, vec!["gps", "chart"]);
        assert!(diff.features_disabled.is_empty());
    }

    #[test]
    fn diff_reverse_shows_disabled() {
        let mut vm = VersionManager::new();
        vm.save(make_config(DeviceTier::Sbc, vec!["pid", "gps", "chart"]));
        vm.save(make_config(DeviceTier::Mcu, vec!["pid"]));

        let diff = vm.diff("v1", "v2").unwrap();
        assert_eq!(diff.features_disabled, vec!["gps", "chart"]);
    }

    #[test]
    fn diff_unknown_version() {
        let vm = VersionManager::new();
        let result = vm.diff("v1", "v2");
        assert!(result.is_err());
    }

    #[test]
    fn active_config_returns_none_when_empty() {
        let vm = VersionManager::new();
        assert!(vm.active_config().is_none());
    }

    #[test]
    fn end_to_end_versioning() {
        let mut vm = VersionManager::new();
        let features = vec![
            Feature::new(
                "pid",
                "",
                DeviceTier::Mcu,
                DeviceTier::Mcu,
                512,
                ComputeClass::Trivial,
            ),
            Feature::new(
                "gps",
                "",
                DeviceTier::Mcu,
                DeviceTier::Mcu,
                4096,
                ComputeClass::Trivial,
            ),
            Feature::new(
                "chart",
                "",
                DeviceTier::Workstation,
                DeviceTier::Sbc,
                8_000_000,
                ComputeClass::Heavy,
            ),
        ];

        // Save esp32 config
        let esp32 = DeviceProfile::esp32();
        let config1 = generate(&esp32, &features);
        vm.save(config1);
        assert_eq!(vm.active_id(), "v1");

        // Save pi4 config
        let pi4 = DeviceProfile::raspberry_pi_4();
        let config2 = generate(&pi4, &features);
        vm.save(config2);
        assert_eq!(vm.active_id(), "v2");

        // Mark v2 as stable
        vm.mark_stable("v2").unwrap();

        // Diff them
        let diff = vm.diff("v1", "v2").unwrap();
        // Pi4 can run chart (degraded) and gps+pid -> more enabled than ESP32
        assert!(diff.capability_pct_change >= 0.0);
    }
}
