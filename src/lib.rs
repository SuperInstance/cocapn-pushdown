#![deny(unsafe_code)]

pub mod compatibility;
pub mod device_profile;
pub mod fallback;
pub mod feature;
pub mod versioning;

pub use compatibility::{check_compatibility, find_best_features, generate_fallback_config};
pub use compatibility::{CompatibilityReport, Degradation, PerformanceClass};
pub use device_profile::DeviceProfile;
pub use fallback::FallbackConfig;
pub use feature::{ComputeClass, DeviceTier, Feature};
pub use versioning::{ConfigDiff, ConfigVersion, VersionManager};
