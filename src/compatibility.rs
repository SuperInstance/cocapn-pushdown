use std::time::Duration;

use crate::device_profile::DeviceProfile;
use crate::feature::{ComputeClass, DeviceTier, Feature};

/// Describes how a feature performs on a specific device.
#[derive(Debug, Clone)]
pub struct CompatibilityReport {
    feature: String,
    device: String,
    can_run: bool,
    degradations: Vec<Degradation>,
    estimated_performance: PerformanceClass,
}

impl CompatibilityReport {
    pub fn feature(&self) -> &str {
        &self.feature
    }
    pub fn device(&self) -> &str {
        &self.device
    }
    pub fn can_run(&self) -> bool {
        self.can_run
    }
    pub fn degradations(&self) -> &[Degradation] {
        &self.degradations
    }
    pub fn estimated_performance(&self) -> PerformanceClass {
        self.estimated_performance
    }
}

/// A specific degradation a feature experiences on a given device.
#[derive(Debug, Clone, PartialEq)]
pub enum Degradation {
    LowerResolution,
    LowerFramerate,
    ReducedAccuracy(f64),
    MissingFeatures(Vec<String>),
    IncreasedLatency(Duration),
}

impl std::fmt::Display for Degradation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Degradation::LowerResolution => write!(f, "lower resolution"),
            Degradation::LowerFramerate => write!(f, "lower framerate"),
            Degradation::ReducedAccuracy(pct) => {
                write!(f, "reduced accuracy ({:.0}%)", pct * 100.0)
            }
            Degradation::MissingFeatures(feats) => {
                write!(f, "missing features: {}", feats.join(", "))
            }
            Degradation::IncreasedLatency(d) => write!(f, "increased latency ({:?})", d),
        }
    }
}

/// Overall performance classification for a feature on a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PerformanceClass {
    Native,
    Adequate,
    Degraded,
    Unusable,
}

impl std::fmt::Display for PerformanceClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PerformanceClass::Native => write!(f, "native"),
            PerformanceClass::Adequate => write!(f, "adequate"),
            PerformanceClass::Degraded => write!(f, "degraded"),
            PerformanceClass::Unusable => write!(f, "unusable"),
        }
    }
}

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
}

/// Determine whether a single feature can run on a device.
pub fn check_compatibility(feature: &Feature, device: &DeviceProfile) -> CompatibilityReport {
    let mut degradations: Vec<Degradation> = Vec::new();
    let device_tier = device.tier();
    let feature_min = feature.min_tier();

    // If the device tier is below the feature's minimum tier, it's unusable.
    if device_tier < feature_min {
        return CompatibilityReport {
            feature: feature.name().to_string(),
            device: device.name().to_string(),
            can_run: false,
            degradations: vec![],
            estimated_performance: PerformanceClass::Unusable,
        };
    }

    // Memory check
    if device.ram_bytes() < feature.memory_required() {
        degradations.push(Degradation::LowerResolution);
    }

    // Tier-based degradation
    if device_tier < feature.source_tier() {
        let gap = tier_gap(device_tier, feature.source_tier());
        if gap >= 2 {
            degradations.push(Degradation::LowerFramerate);
            degradations.push(Degradation::ReducedAccuracy(0.6));
            degradations.push(Degradation::IncreasedLatency(Duration::from_millis(200)));
        } else if gap >= 1 {
            degradations.push(Degradation::LowerFramerate);
            degradations.push(Degradation::ReducedAccuracy(0.8));
        }

        // Check compute class vs device tier
        let needed = feature.compute_class().min_tier();
        if device_tier < needed {
            degradations.push(Degradation::ReducedAccuracy(0.5));
        }

        // GPU-dependent features without GPU
        if feature.compute_class() == ComputeClass::Heavy
            && !device.has_gpu()
            && device_tier < DeviceTier::Cloud
        {
            degradations.push(Degradation::LowerResolution);
            degradations.push(Degradation::IncreasedLatency(Duration::from_secs(1)));
        }
    }

    // Check for missing dependency features (we can't verify all deps here,
    // but flag if the feature itself depends on higher-tier capabilities)
    if device_tier == DeviceTier::Mcu && !feature.dependencies().is_empty() {
        degradations.push(Degradation::MissingFeatures(
            feature.dependencies().to_vec(),
        ));
    }

    let has_degradations = !degradations.is_empty();
    let performance = if device_tier >= feature.source_tier() {
        PerformanceClass::Native
    } else if has_degradations && device_tier >= feature_min {
        PerformanceClass::Degraded
    } else if device_tier >= feature_min {
        PerformanceClass::Adequate
    } else {
        PerformanceClass::Unusable
    };

    CompatibilityReport {
        feature: feature.name().to_string(),
        device: device.name().to_string(),
        can_run: device_tier >= feature_min,
        degradations,
        estimated_performance: performance,
    }
}

/// Given a list of desired features, return compatibility reports for each.
pub fn find_best_features(device: &DeviceProfile, desired: &[Feature]) -> Vec<CompatibilityReport> {
    desired
        .iter()
        .map(|f| check_compatibility(f, device))
        .collect()
}

/// Generate a fallback configuration for a device given a set of features.
pub fn generate_fallback_config(features: &[Feature], device: &DeviceProfile) -> FallbackConfig {
    let reports: Vec<CompatibilityReport> = find_best_features(device, features);

    let mut enabled = Vec::new();
    let mut degraded = Vec::new();
    let mut dropped = Vec::new();

    for report in &reports {
        if report.can_run() {
            if report.degradations().is_empty() {
                enabled.push(report.feature().to_string());
            } else {
                degraded.push((report.feature().to_string(), report.degradations().to_vec()));
            }
        } else {
            dropped.push(report.feature().to_string());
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

/// Returns how many tiers apart two device tiers are (absolute difference).
fn tier_gap(a: DeviceTier, b: DeviceTier) -> u32 {
    let rank = |t: DeviceTier| -> u32 {
        match t {
            DeviceTier::Mcu => 0,
            DeviceTier::Sbc => 1,
            DeviceTier::EdgeAi => 2,
            DeviceTier::Workstation => 3,
            DeviceTier::Cloud => 4,
        }
    };
    rank(a).abs_diff(rank(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_features() -> Vec<Feature> {
        vec![
            Feature::new(
                "pid_control",
                "PID loop for motor control",
                DeviceTier::Mcu,
                DeviceTier::Mcu,
                512,
                ComputeClass::Trivial,
            ),
            Feature::new(
                "chart_render",
                "Render navigation chart",
                DeviceTier::Workstation,
                DeviceTier::Sbc,
                4 * 1024 * 1024,
                ComputeClass::Heavy,
            ),
            Feature::new(
                "sensor_fusion",
                "Fuse IMU/GPS/GNSS data",
                DeviceTier::EdgeAi,
                DeviceTier::EdgeAi,
                32 * 1024 * 1024,
                ComputeClass::Medium,
            ),
        ]
    }

    #[test]
    fn esp32_trivial_works() {
        let esp32 = DeviceProfile::esp32();
        let pid = Feature::new(
            "pid",
            "PID loop",
            DeviceTier::Mcu,
            DeviceTier::Mcu,
            512,
            ComputeClass::Trivial,
        );
        let report = check_compatibility(&pid, &esp32);
        assert!(report.can_run());
        assert_eq!(report.estimated_performance(), PerformanceClass::Native);
    }

    #[test]
    fn esp32_cannot_run_heavy() {
        let esp32 = DeviceProfile::esp32();
        let heavy = Feature::new(
            "training",
            "Model training",
            DeviceTier::Workstation,
            DeviceTier::Workstation,
            512 * 1024 * 1024,
            ComputeClass::Heavy,
        );
        let report = check_compatibility(&heavy, &esp32);
        assert!(!report.can_run());
        assert_eq!(report.estimated_performance(), PerformanceClass::Unusable);
    }

    #[test]
    fn pi_can_run_light_and_degraded_medium() {
        let pi4 = DeviceProfile::raspberry_pi_4();
        let chart = Feature::new(
            "chart_render",
            "Render chart",
            DeviceTier::Workstation,
            DeviceTier::Sbc,
            4 * 1024 * 1024,
            ComputeClass::Heavy,
        );
        let report = check_compatibility(&chart, &pi4);
        assert!(report.can_run());
        assert_eq!(report.estimated_performance(), PerformanceClass::Degraded);
        assert!(!report.degradations().is_empty());
    }

    #[test]
    fn compatibility_reports_for_list() {
        let esp32 = DeviceProfile::esp32();
        let features = sample_features();
        let reports = find_best_features(&esp32, &features);
        assert_eq!(reports.len(), 3);
        assert!(reports[0].can_run()); // pid_control
        assert!(!reports[2].can_run()); // sensor_fusion (EdgeAi min tier)
    }

    #[test]
    fn fallback_config_generation() {
        let esp32 = DeviceProfile::esp32();
        let features = sample_features();
        let config = generate_fallback_config(&features, &esp32);
        assert_eq!(config.tier(), DeviceTier::Mcu);
        assert_eq!(config.enabled_features().len(), 1);
        assert_eq!(config.enabled_features()[0], "pid_control");
        // chart_render (Sbc min tier) and sensor_fusion (EdgeAi) both dropped
        assert_eq!(config.dropped_features().len(), 2);
        assert!(config
            .dropped_features()
            .contains(&"sensor_fusion".to_string()));
        assert!(config
            .dropped_features()
            .contains(&"chart_render".to_string()));
    }

    #[test]
    fn workstation_runs_everything_native() {
        let ws = DeviceProfile::workstation_4050();
        let features = sample_features();
        let reports = find_best_features(&ws, &features);
        for r in &reports {
            assert!(r.can_run(), "{} should run", r.feature());
            assert_eq!(
                r.estimated_performance(),
                PerformanceClass::Native,
                "{} should be native",
                r.feature()
            );
        }
    }

    #[test]
    fn pi_degraded_workstation_feature() {
        let pi5 = DeviceProfile::raspberry_pi_5();
        let chart = Feature::new(
            "bathy_render",
            "Bathymetric rendering",
            DeviceTier::Workstation,
            DeviceTier::Sbc,
            64 * 1024 * 1024,
            ComputeClass::Heavy,
        );
        let report = check_compatibility(&chart, &pi5);
        assert!(report.can_run());
        assert!(report.estimated_performance() <= PerformanceClass::Degraded);
        // Should have degradations due to tier gap and no GPU
        assert!(!report.degradations().is_empty());
    }

    #[test]
    fn jetson_runs_medium_native() {
        let jetson = DeviceProfile::jetson_nano();
        let fusion = Feature::new(
            "sensor_fusion",
            "Sensor fusion",
            DeviceTier::EdgeAi,
            DeviceTier::EdgeAi,
            8 * 1024 * 1024,
            ComputeClass::Medium,
        );
        let report = check_compatibility(&fusion, &jetson);
        assert!(report.can_run());
        assert_eq!(report.estimated_performance(), PerformanceClass::Native);
    }

    #[test]
    fn missing_deps_on_mcu() {
        let esp32 = DeviceProfile::esp32();
        let feature = Feature::new(
            "controller",
            "Needs deps",
            DeviceTier::Mcu,
            DeviceTier::Mcu,
            1024,
            ComputeClass::Trivial,
        )
        .with_dependencies(vec!["gps".into(), "imu".into()]);
        let report = check_compatibility(&feature, &esp32);
        assert!(report.can_run());
        assert!(report
            .degradations()
            .iter()
            .any(|d| matches!(d, Degradation::MissingFeatures(_))));
    }

    #[test]
    fn inadequate_memory_triggers_degradation() {
        let mcu = DeviceProfile::esp32();
        let big_feature = Feature::new(
            "big_feature",
            "Needs lots of RAM",
            DeviceTier::Mcu,
            DeviceTier::Mcu,
            1024 * 1024, // 1 MB, larger than ESP32's 520 KB
            ComputeClass::Trivial,
        );
        let report = check_compatibility(&big_feature, &mcu);
        assert!(report.can_run()); // min tier is Mcu, so it *can* run
        assert!(report
            .degradations()
            .iter()
            .any(|d| matches!(d, Degradation::LowerResolution)));
    }
}
