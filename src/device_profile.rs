use crate::feature::DeviceTier;

/// Capability profile describing a target hardware device.
#[derive(Debug, Clone)]
pub struct DeviceProfile {
    name: String,
    tier: DeviceTier,
    ram_bytes: usize,
    flash_bytes: usize,
    cpu_mhz: u32,
    has_gpu: bool,
    has_display: bool,
    has_network: bool,
    battery_powered: bool,
}

impl DeviceProfile {
    pub fn new(
        name: impl Into<String>,
        tier: DeviceTier,
        ram_bytes: usize,
        flash_bytes: usize,
        cpu_mhz: u32,
    ) -> Self {
        Self {
            name: name.into(),
            tier,
            ram_bytes,
            flash_bytes,
            cpu_mhz,
            has_gpu: false,
            has_display: false,
            has_network: false,
            battery_powered: false,
        }
    }

    // --- Builder-style setters ---

    pub fn with_gpu(mut self, has: bool) -> Self {
        self.has_gpu = has;
        self
    }
    pub fn with_display(mut self, has: bool) -> Self {
        self.has_display = has;
        self
    }
    pub fn with_network(mut self, has: bool) -> Self {
        self.has_network = has;
        self
    }
    pub fn battery_powered(mut self, is_battery: bool) -> Self {
        self.battery_powered = is_battery;
        self
    }

    // --- Getters ---

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn tier(&self) -> DeviceTier {
        self.tier
    }
    pub fn ram_bytes(&self) -> usize {
        self.ram_bytes
    }
    pub fn flash_bytes(&self) -> usize {
        self.flash_bytes
    }
    pub fn cpu_mhz(&self) -> u32 {
        self.cpu_mhz
    }
    pub fn has_gpu(&self) -> bool {
        self.has_gpu
    }
    pub fn has_display(&self) -> bool {
        self.has_display
    }
    pub fn has_network(&self) -> bool {
        self.has_network
    }
    pub fn is_battery_powered(&self) -> bool {
        self.battery_powered
    }

    // --- Preset profiles ---

    /// ESP32: 520 KB SRAM, 4 MB flash, 240 MHz, no GPU.
    pub fn esp32() -> Self {
        Self {
            name: "ESP32".into(),
            tier: DeviceTier::Mcu,
            ram_bytes: 520 * 1024,
            flash_bytes: 4 * 1024 * 1024,
            cpu_mhz: 240,
            has_gpu: false,
            has_display: false,
            has_network: true,
            battery_powered: true,
        }
    }

    /// Raspberry Pi 4: 4 GB RAM, no GPU.
    pub fn raspberry_pi_4() -> Self {
        Self {
            name: "Raspberry Pi 4".into(),
            tier: DeviceTier::Sbc,
            ram_bytes: 4 * 1024 * 1024 * 1024,
            flash_bytes: 32 * 1024 * 1024, // SD card boot, but not counted as flash
            cpu_mhz: 1500,
            has_gpu: false,
            has_display: true,
            has_network: true,
            battery_powered: false,
        }
    }

    /// Raspberry Pi 5: 8 GB RAM, no GPU.
    pub fn raspberry_pi_5() -> Self {
        Self {
            name: "Raspberry Pi 5".into(),
            tier: DeviceTier::Sbc,
            ram_bytes: 8 * 1024 * 1024 * 1024,
            flash_bytes: 32 * 1024 * 1024,
            cpu_mhz: 2400,
            has_gpu: false,
            has_display: true,
            has_network: true,
            battery_powered: false,
        }
    }

    /// Jetson Nano: 4 GB RAM, 128 Maxwell GPU cores.
    pub fn jetson_nano() -> Self {
        Self {
            name: "Jetson Nano".into(),
            tier: DeviceTier::EdgeAi,
            ram_bytes: 4 * 1024 * 1024 * 1024,
            flash_bytes: 16 * 1024 * 1024 * 1024,
            cpu_mhz: 1428,
            has_gpu: true,
            has_display: true,
            has_network: true,
            battery_powered: true,
        }
    }

    /// Jetson Orin: 8 GB RAM, Ampere GPU.
    pub fn jetson_orin() -> Self {
        Self {
            name: "Jetson Orin NX".into(),
            tier: DeviceTier::EdgeAi,
            ram_bytes: 8 * 1024 * 1024 * 1024,
            flash_bytes: 64 * 1024 * 1024 * 1024,
            cpu_mhz: 2000,
            has_gpu: true,
            has_display: true,
            has_network: true,
            battery_powered: true,
        }
    }

    /// Workstation with RTX 4050: 32 GB RAM, dedicated GPU.
    pub fn workstation_4050() -> Self {
        Self {
            name: "Workstation RTX 4050".into(),
            tier: DeviceTier::Workstation,
            ram_bytes: 32 * 1024 * 1024 * 1024,
            flash_bytes: 1024 * 1024 * 1024 * 1024, // 1 TB SSD
            cpu_mhz: 4500,
            has_gpu: true,
            has_display: true,
            has_network: true,
            battery_powered: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esp32_profile() {
        let d = DeviceProfile::esp32();
        assert_eq!(d.tier(), DeviceTier::Mcu);
        assert_eq!(d.ram_bytes(), 520 * 1024);
        assert_eq!(d.flash_bytes(), 4 * 1024 * 1024);
        assert!(!d.has_gpu());
        assert!(!d.has_display());
        assert!(d.has_network());
        assert!(d.is_battery_powered());
    }

    #[test]
    fn workstation_profile() {
        let d = DeviceProfile::workstation_4050();
        assert_eq!(d.tier(), DeviceTier::Workstation);
        assert_eq!(d.ram_bytes(), 32 * 1024 * 1024 * 1024);
        assert!(d.has_gpu());
        assert!(d.has_display());
        assert!(!d.is_battery_powered());
    }

    #[test]
    fn jetson_profiles() {
        let nano = DeviceProfile::jetson_nano();
        assert_eq!(nano.tier(), DeviceTier::EdgeAi);
        assert!(nano.has_gpu());
        assert_eq!(nano.cpu_mhz(), 1428);

        let orin = DeviceProfile::jetson_orin();
        assert_eq!(orin.tier(), DeviceTier::EdgeAi);
        assert!(orin.has_gpu());
        assert_eq!(orin.cpu_mhz(), 2000);
    }

    #[test]
    fn manual_profile_builder() {
        let d = DeviceProfile::new("custom", DeviceTier::Sbc, 1_000_000, 10_000_000, 1200)
            .with_gpu(true)
            .with_display(false)
            .with_network(true)
            .battery_powered(true);
        assert_eq!(d.name(), "custom");
        assert_eq!(d.ram_bytes(), 1_000_000);
        assert!(d.has_gpu());
        assert!(!d.has_display());
        assert!(d.is_battery_powered());
    }
}
