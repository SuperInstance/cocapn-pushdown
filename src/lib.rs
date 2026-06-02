#![deny(unsafe_code)]

pub mod feature;
pub mod device_profile;
pub mod compatibility;
pub mod fallback;
pub mod versioning;

pub use feature::{ComputeClass, DeviceTier, Feature};
pub use device_profile::DeviceProfile;
pub use compatibility::{check_compatibility, find_best_features, generate_fallback_config};
pub use compatibility::{CompatibilityReport, Degradation, PerformanceClass};
pub use fallback::FallbackConfig;
pub use versioning::{ConfigDiff, ConfigVersion, VersionManager};
