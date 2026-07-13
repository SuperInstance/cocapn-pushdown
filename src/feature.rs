use std::fmt;

/// Device capability tiers — roughly ordered by compute power.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceTier {
    Mcu,         // ESP32-class microcontroller
    Sbc,         // Raspberry Pi-class single-board computer
    EdgeAi,      // Jetson Nano / Orin-class edge AI
    Workstation, // Desktop / laptop with dedicated GPU
    Cloud,       // Server / cluster
}

impl fmt::Display for DeviceTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeviceTier::Mcu => write!(f, "mcu"),
            DeviceTier::Sbc => write!(f, "sbc"),
            DeviceTier::EdgeAi => write!(f, "edge_ai"),
            DeviceTier::Workstation => write!(f, "workstation"),
            DeviceTier::Cloud => write!(f, "cloud"),
        }
    }
}

/// Compute classification for feature workloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComputeClass {
    /// ESP32 can handle it: PID loop, threshold check, button debounce.
    Trivial,
    /// Pi can handle it: basic chart rendering, NMEA parsing.
    Light,
    /// Jetson territory: sensor fusion, model inference.
    Medium,
    /// Workstation: training, bathymetric rendering.
    Heavy,
    /// Cloud only: large model training, satellite imagery.
    Massive,
}

impl ComputeClass {
    /// Returns the minimum DeviceTier normally required for this compute class.
    pub fn min_tier(&self) -> DeviceTier {
        match self {
            ComputeClass::Trivial => DeviceTier::Mcu,
            ComputeClass::Light => DeviceTier::Sbc,
            ComputeClass::Medium => DeviceTier::EdgeAi,
            ComputeClass::Heavy => DeviceTier::Workstation,
            ComputeClass::Massive => DeviceTier::Cloud,
        }
    }
}

impl fmt::Display for ComputeClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ComputeClass::Trivial => write!(f, "trivial"),
            ComputeClass::Light => write!(f, "light"),
            ComputeClass::Medium => write!(f, "medium"),
            ComputeClass::Heavy => write!(f, "heavy"),
            ComputeClass::Massive => write!(f, "massive"),
        }
    }
}

/// Specification for a single feature that can be pushed down to lower tiers.
#[derive(Debug, Clone)]
pub struct Feature {
    name: String,
    description: String,
    source_tier: DeviceTier,
    min_tier: DeviceTier,
    memory_required: usize,
    compute_class: ComputeClass,
    dependencies: Vec<String>,
    degraded_versions: Vec<Feature>,
}

impl Feature {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        source_tier: DeviceTier,
        min_tier: DeviceTier,
        memory_required: usize,
        compute_class: ComputeClass,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            source_tier,
            min_tier,
            memory_required,
            compute_class,
            dependencies: Vec::new(),
            degraded_versions: Vec::new(),
        }
    }

    // --- Builder-style setters ---

    pub fn with_dependencies(mut self, deps: Vec<String>) -> Self {
        self.dependencies = deps;
        self
    }

    pub fn with_degraded(mut self, versions: Vec<Feature>) -> Self {
        self.degraded_versions = versions;
        self
    }

    // --- Getters ---

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn source_tier(&self) -> DeviceTier {
        self.source_tier
    }
    pub fn min_tier(&self) -> DeviceTier {
        self.min_tier
    }
    pub fn memory_required(&self) -> usize {
        self.memory_required
    }
    pub fn compute_class(&self) -> ComputeClass {
        self.compute_class
    }
    pub fn dependencies(&self) -> &[String] {
        &self.dependencies
    }
    pub fn degraded_versions(&self) -> &[Feature] {
        &self.degraded_versions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_construction_and_getters() {
        let f = Feature::new(
            "gps",
            "GPS position fix",
            DeviceTier::Mcu,
            DeviceTier::Mcu,
            4096,
            ComputeClass::Trivial,
        );
        assert_eq!(f.name(), "gps");
        assert_eq!(f.description(), "GPS position fix");
        assert_eq!(f.source_tier(), DeviceTier::Mcu);
        assert_eq!(f.min_tier(), DeviceTier::Mcu);
        assert_eq!(f.memory_required(), 4096);
        assert_eq!(f.compute_class(), ComputeClass::Trivial);
        assert!(f.dependencies().is_empty());
        assert!(f.degraded_versions().is_empty());
    }

    #[test]
    fn feature_with_dependencies() {
        let f = Feature::new(
            "sensor_fusion",
            "Fuse IMU + GPS",
            DeviceTier::EdgeAi,
            DeviceTier::EdgeAi,
            65536,
            ComputeClass::Medium,
        )
        .with_dependencies(vec!["gps".into(), "imu".into()]);
        assert_eq!(f.dependencies(), &["gps", "imu"]);
    }

    #[test]
    fn compute_class_min_tier() {
        assert_eq!(ComputeClass::Trivial.min_tier(), DeviceTier::Mcu);
        assert_eq!(ComputeClass::Light.min_tier(), DeviceTier::Sbc);
        assert_eq!(ComputeClass::Medium.min_tier(), DeviceTier::EdgeAi);
        assert_eq!(ComputeClass::Heavy.min_tier(), DeviceTier::Workstation);
        assert_eq!(ComputeClass::Massive.min_tier(), DeviceTier::Cloud);
    }

    #[test]
    fn device_tier_display_and_ordering() {
        assert_eq!(DeviceTier::Mcu.to_string(), "mcu");
        assert_eq!(DeviceTier::Sbc.to_string(), "sbc");
        assert_eq!(DeviceTier::EdgeAi.to_string(), "edge_ai");
        assert_eq!(DeviceTier::Workstation.to_string(), "workstation");
        assert_eq!(DeviceTier::Cloud.to_string(), "cloud");
        assert!(DeviceTier::Mcu < DeviceTier::Sbc);
        assert!(DeviceTier::EdgeAi < DeviceTier::Workstation);
        assert!(DeviceTier::Workstation < DeviceTier::Cloud);
    }

    #[test]
    fn feature_with_degradation_chain() {
        let low_res = Feature::new(
            "depth_chart_low",
            "Low-res depth chart",
            DeviceTier::Sbc,
            DeviceTier::Sbc,
            16384,
            ComputeClass::Light,
        );
        let high_res = Feature::new(
            "depth_chart",
            "High-res depth chart",
            DeviceTier::Workstation,
            DeviceTier::Sbc,
            131072,
            ComputeClass::Heavy,
        )
        .with_degraded(vec![low_res]);
        assert_eq!(high_res.degraded_versions().len(), 1);
        assert_eq!(high_res.degraded_versions()[0].name(), "depth_chart_low");
    }
}
