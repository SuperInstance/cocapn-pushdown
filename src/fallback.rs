use std::time::Duration;

use crate::compatibility::{check_compatibility, Degradation};
use crate::device_profile::DeviceProfile;
use crate::feature::{DeviceTier, Feature};

/// Configuration representing what to enable/drop for a given device.
#[derive(Debug, Clone)]
pub struct FallbackConfig {
    tier: DeviceTier,
    enabled_features: Vec<String>,
    degraded_features: Vec<(String, Vec<Degradation>)>,
    dropped_features: Vec<String>,
    estimated_capability_pct: f64,
}

impl FallbackConfig {
    pub fn new(
        tier: DeviceTier,
        enabled: Vec<String>,
        degraded: Vec<(String, Vec<Degradation>)>,
        dropped: Vec<String>,
        capability_pct: f64,
    ) -> Self {
        Self {
            tier,
            enabled_features: enabled,
            degraded_features: degraded,
            dropped_features: dropped,
            estimated_capability_pct: capability_pct.clamp(0.0, 100.0),
        }
    }

    pub fn tier(&self) -> DeviceTier {
        self.tier
    }
    pub fn enabled_features(&self) -> &[String] {
        &self.enabled_features
    }
    pub fn degraded_features(&self) -> &[(String, Vec<Degradation>)] {
        &self.degraded_features
    }
    pub fn dropped_features(&self) -> &[String] {
        &self.dropped_features
    }
    pub fn estimated_capability_pct(&self) -> f64 {
        self.estimated_capability_pct
    }

    /// Serialize this config to a minimal TOML-like string.
    pub fn to_toml(&self) -> String {
        let mut out = String::new();
        out.push_str("[cocapn]\n");
        out.push_str(&format!("tier = \"{}\"\n", self.tier));
        out.push_str(&format!(
            "capability_pct = {:.1}\n",
            self.estimated_capability_pct
        ));

        if !self.enabled_features.is_empty() {
            out.push_str("\n[features.enabled]\n");
            for f in &self.enabled_features {
                out.push_str(&format!("{f} = true\n"));
            }
        }

        if !self.dropped_features.is_empty() {
            out.push_str("\n[features.dropped]\n");
            for f in &self.dropped_features {
                out.push_str(&format!("{f} = false\n"));
            }
        }

        if !self.degraded_features.is_empty() {
            out.push_str("\n[features.degraded]\n");
            for (name, degs) in &self.degraded_features {
                let deg_str: Vec<String> = degs.iter().map(|d| format!("\"{d}\"")).collect();
                out.push_str(&format!("{} = [{}]\n", name, deg_str.join(", ")));
            }
        }

        out
    }

    /// Parse a TOML-like string back into a FallbackConfig.
    pub fn from_toml(toml: &str) -> Result<Self, String> {
        let mut tier = DeviceTier::Mcu;
        let mut capability_pct = 0.0;
        let mut enabled = Vec::new();
        let mut dropped = Vec::new();
        let mut degraded = Vec::new();
        let mut section = String::new();

        for line in toml.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].to_string();
                continue;
            }

            let parts: Vec<&str> = line.splitn(2, '=').collect();
            if parts.len() != 2 {
                continue;
            }

            let key = parts[0].trim();
            let value = parts[1].trim();

            match section.as_str() {
                "cocapn" => {
                    if key == "tier" {
                        tier = match value.trim_matches('"') {
                            "mcu" => DeviceTier::Mcu,
                            "sbc" => DeviceTier::Sbc,
                            "edge_ai" => DeviceTier::EdgeAi,
                            "workstation" => DeviceTier::Workstation,
                            "cloud" => DeviceTier::Cloud,
                            other => return Err(format!("unknown tier: {other}")),
                        };
                    } else if key == "capability_pct" {
                        capability_pct = value
                            .parse::<f64>()
                            .map_err(|e| format!("invalid capability_pct: {e}"))?;
                    }
                }
                "features.enabled" if value == "true" => {
                    enabled.push(key.to_string());
                }
                "features.dropped" if value == "false" => {
                    dropped.push(key.to_string());
                }
                "features.degraded" => {
                    let inner = value
                        .strip_prefix('[')
                        .and_then(|s| s.strip_suffix(']'))
                        .ok_or_else(|| format!("invalid degraded list for {key}: {value}"))?;
                    let degs: Vec<Degradation> = if inner.trim().is_empty() {
                        Vec::new()
                    } else {
                        inner
                            .split("\", \"")
                            .map(|s| s.trim().trim_matches('"'))
                            .filter(|s| !s.is_empty())
                            .map(Self::parse_degradation)
                            .collect::<Result<Vec<_>, _>>()?
                    };
                    degraded.push((key.to_string(), degs));
                }
                _ => {}
            }
        }

        Ok(Self {
            tier,
            enabled_features: enabled,
            degraded_features: degraded,
            dropped_features: dropped,
            estimated_capability_pct: capability_pct,
        })
    }

    fn parse_degradation(s: &str) -> Result<Degradation, String> {
        let s = s.trim();
        match s {
            "lower resolution" => return Ok(Degradation::LowerResolution),
            "lower framerate" => return Ok(Degradation::LowerFramerate),
            _ => {}
        }

        if let Some(inner) = s
            .strip_prefix("reduced accuracy (")
            .and_then(|rest| rest.strip_suffix("%)"))
        {
            let pct = inner
                .parse::<f64>()
                .map_err(|e| format!("invalid accuracy percentage: {e}"))?;
            return Ok(Degradation::ReducedAccuracy(pct / 100.0));
        }

        if let Some(inner) = s.strip_prefix("missing features: ") {
            let feats = if inner.is_empty() {
                Vec::new()
            } else {
                inner.split(", ").map(String::from).collect()
            };
            return Ok(Degradation::MissingFeatures(feats));
        }

        if let Some(inner) = s
            .strip_prefix("increased latency (")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            return Self::parse_duration(inner).map(Degradation::IncreasedLatency);
        }

        Err(format!("unknown degradation: {s}"))
    }

    fn parse_duration(s: &str) -> Result<Duration, String> {
        let s = s.trim();
        let parse_num = |num: &str| {
            num.parse::<u64>()
                .map_err(|e| format!("invalid duration value: {e}"))
        };

        if let Some(num) = s.strip_suffix("ms") {
            return Ok(Duration::from_millis(parse_num(num)?));
        }
        if let Some(num) = s.strip_suffix("µs") {
            return Ok(Duration::from_micros(parse_num(num)?));
        }
        if let Some(num) = s.strip_suffix("us") {
            return Ok(Duration::from_micros(parse_num(num)?));
        }
        if let Some(num) = s.strip_suffix("ns") {
            return Ok(Duration::from_nanos(parse_num(num)?));
        }
        if let Some(num) = s.strip_suffix('s') {
            return Ok(Duration::from_secs(parse_num(num)?));
        }

        Err(format!("unknown duration format: {s}"))
    }

    /// Compute the gap relative to a "full" system (cloud tier, all features).
    pub fn compare_to_full(&self, full: &FallbackConfig) -> CapabilityGap {
        let total_full = full.enabled_features.len()
            + full.degraded_features.len()
            + full.dropped_features.len();
        let total_this = self.enabled_features.len() + self.degraded_features.len();
        let total = total_full.max(total_this);

        let mut missing = Vec::new();
        for f in &full.enabled_features {
            if !self.enabled_features.contains(f)
                && !self.degraded_features.iter().any(|(n, _)| n == f)
            {
                missing.push(f.clone());
            }
        }
        for (f, _) in &full.degraded_features {
            if !self.enabled_features.contains(f)
                && !self.degraded_features.iter().any(|(n, _)| n == f)
            {
                missing.push(f.clone());
            }
        }

        let retained_pct = if total == 0 {
            100.0
        } else {
            (total_this as f64 / total as f64) * 100.0
        };

        CapabilityGap {
            missing_features: missing,
            capability_loss_pct: 100.0 - retained_pct,
        }
    }
}

/// Describes what's lost compared to a full configuration.
#[derive(Debug, Clone)]
pub struct CapabilityGap {
    pub missing_features: Vec<String>,
    pub capability_loss_pct: f64,
}

/// Generate a FallbackConfig from a device profile and set of features.
pub fn generate(device: &DeviceProfile, features: &[Feature]) -> FallbackConfig {
    let mut enabled = Vec::new();
    let mut degraded = Vec::new();
    let mut dropped = Vec::new();

    for feature in features {
        let report = check_compatibility(feature, device);
        if report.can_run() {
            if report.degradations().is_empty() {
                enabled.push(feature.name().to_string());
            } else {
                degraded.push((feature.name().to_string(), report.degradations().to_vec()));
            }
        } else {
            dropped.push(feature.name().to_string());
        }
    }

    let total = features.len();
    let usable = enabled.len() + degraded.len();
    let pct = if total == 0 {
        100.0
    } else {
        (usable as f64 / total as f64) * 100.0
    };

    FallbackConfig {
        tier: device.tier(),
        enabled_features: enabled,
        degraded_features: degraded,
        dropped_features: dropped,
        estimated_capability_pct: pct,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device_profile::DeviceProfile;
    use crate::feature::ComputeClass;

    fn test_features() -> Vec<Feature> {
        vec![
            Feature::new(
                "pid",
                "PID control",
                DeviceTier::Mcu,
                DeviceTier::Mcu,
                512,
                ComputeClass::Trivial,
            ),
            Feature::new(
                "gps",
                "GPS fix",
                DeviceTier::Mcu,
                DeviceTier::Mcu,
                4096,
                ComputeClass::Trivial,
            ),
            Feature::new(
                "chart",
                "Chart rendering",
                DeviceTier::Workstation,
                DeviceTier::Sbc,
                8 * 1024 * 1024,
                ComputeClass::Heavy,
            ),
            Feature::new(
                "sensor_fusion",
                "Sensor fusion",
                DeviceTier::EdgeAi,
                DeviceTier::EdgeAi,
                64 * 1024 * 1024,
                ComputeClass::Medium,
            ),
        ]
    }

    #[test]
    fn fallback_config_for_esp32() {
        let esp32 = DeviceProfile::esp32();
        let config = generate(&esp32, &test_features());
        assert_eq!(config.tier(), DeviceTier::Mcu);
        // ESP32 can run pid and gps natively
        assert_eq!(config.enabled_features().len(), 2);
        // chart has Sbc min tier, sensor_fusion has EdgeAi min tier -> dropped
        assert_eq!(config.dropped_features().len(), 2);
        assert!(config.estimated_capability_pct() < 100.0);
    }

    #[test]
    fn fallback_config_for_pi4() {
        let pi4 = DeviceProfile::raspberry_pi_4();
        let config = generate(&pi4, &test_features());
        assert_eq!(config.tier(), DeviceTier::Sbc);
        // pi4 runs pid, gps natively. chart can run degraded (min_tier=Sbc).
        // sensor_fusion requires EdgeAi min tier -> dropped.
        assert!(config.enabled_features().len() >= 2);
    }

    #[test]
    fn fallback_config_for_workstation() {
        let ws = DeviceProfile::workstation_4050();
        let config = generate(&ws, &test_features());
        assert_eq!(config.enabled_features().len(), 4);
        assert!(config.degraded_features().is_empty());
        assert!(config.dropped_features().is_empty());
        assert!((config.estimated_capability_pct() - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn toml_round_trip() {
        let config = FallbackConfig::new(
            DeviceTier::Sbc,
            vec!["pid".into(), "gps".into()],
            vec![("chart".into(), vec![Degradation::LowerResolution])],
            vec!["sensor_fusion".into()],
            75.0,
        );
        let toml = config.to_toml();
        let parsed = FallbackConfig::from_toml(&toml).unwrap();
        assert_eq!(parsed.tier(), config.tier());
        assert_eq!(parsed.enabled_features(), config.enabled_features());
        assert_eq!(parsed.dropped_features(), config.dropped_features());
        assert_eq!(parsed.degraded_features(), config.degraded_features());
        assert!(
            (parsed.estimated_capability_pct() - config.estimated_capability_pct()).abs()
                < f64::EPSILON
        );
    }

    #[test]
    fn toml_round_trip_all_degradation_variants() {
        use std::time::Duration;

        let config = FallbackConfig::new(
            DeviceTier::EdgeAi,
            vec!["pid".into()],
            vec![(
                "chart".into(),
                vec![
                    Degradation::LowerResolution,
                    Degradation::LowerFramerate,
                    Degradation::ReducedAccuracy(0.6),
                    Degradation::MissingFeatures(vec!["gps".into(), "imu".into()]),
                    Degradation::IncreasedLatency(Duration::from_millis(200)),
                ],
            )],
            vec!["sensor_fusion".into()],
            66.6,
        );
        let parsed = FallbackConfig::from_toml(&config.to_toml()).unwrap();
        assert_eq!(parsed.tier(), config.tier());
        assert_eq!(parsed.enabled_features(), config.enabled_features());
        assert_eq!(parsed.dropped_features(), config.dropped_features());
        assert_eq!(parsed.degraded_features(), config.degraded_features());
        assert!(
            (parsed.estimated_capability_pct() - config.estimated_capability_pct()).abs()
                < f64::EPSILON
        );
    }

    #[test]
    fn from_toml_invalid_tier() {
        let result = FallbackConfig::from_toml("[cocapn]\ntier = \"invalid\"\n");
        assert!(result.is_err());
    }

    #[test]
    fn from_toml_invalid_capability_pct() {
        let result = FallbackConfig::from_toml(
            "[cocapn]\ntier = \"mcu\"\ncapability_pct = \"not-a-number\"\n",
        );
        assert!(result.is_err());
    }

    #[test]
    fn from_toml_malformed_degraded_list() {
        let result = FallbackConfig::from_toml(
            "[cocapn]\ntier = \"mcu\"\n\n[features.degraded]\nbad = not-a-list\n",
        );
        assert!(result.is_err());
    }

    #[test]
    fn compare_to_full_works() {
        let full = FallbackConfig::new(
            DeviceTier::Cloud,
            vec!["pid".into(), "gps".into(), "chart".into()],
            vec![],
            vec![],
            100.0,
        );
        let subset = FallbackConfig::new(
            DeviceTier::Mcu,
            vec!["pid".into()],
            vec![],
            vec!["chart".into(), "gps".into()],
            33.0,
        );
        let gap = subset.compare_to_full(&full);
        assert_eq!(gap.missing_features.len(), 2);
        assert!(gap.capability_loss_pct > 0.0);
    }

    #[test]
    fn fallback_each_tier() {
        let features = test_features();
        for device in &[
            DeviceProfile::esp32(),
            DeviceProfile::raspberry_pi_4(),
            DeviceProfile::raspberry_pi_5(),
            DeviceProfile::jetson_nano(),
            DeviceProfile::jetson_orin(),
            DeviceProfile::workstation_4050(),
        ] {
            let config = generate(device, &features);
            assert!(
                !config.enabled_features().is_empty() || !config.degraded_features().is_empty()
            );
            assert!(config.estimated_capability_pct() >= 0.0);
            assert!(config.estimated_capability_pct() <= 100.0);
        }
    }

    #[test]
    fn empty_features_produces_100_pct() {
        let esp32 = DeviceProfile::esp32();
        let config = generate(&esp32, &[]);
        assert!((config.estimated_capability_pct() - 100.0).abs() < f64::EPSILON);
    }
}
