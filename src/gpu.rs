pub trait GpuBackend {
    fn name(&self) -> &str;
    fn usage(&self) -> Option<f32>;
    fn memory(&self) -> Option<(u64, u64)>;
    /// Per-process GPU utilization as (pid, util %), if the backend supports it.
    /// macOS has no good API for this; only the NVIDIA backend currently returns Some.
    fn processes(&self) -> Option<Vec<(u32, f32)>> {
        None
    }
    fn refresh(&mut self) {}
}

pub struct NoGpu;

impl GpuBackend for NoGpu {
    fn name(&self) -> &str {
        "unavailable"
    }
    fn usage(&self) -> Option<f32> {
        None
    }
    fn memory(&self) -> Option<(u64, u64)> {
        None
    }
}

pub fn detect() -> Box<dyn GpuBackend> {
    #[cfg(feature = "gpu-nvidia")]
    if let Some(b) = nvidia::NvidiaGpu::detect() {
        return Box::new(b);
    }
    #[cfg(target_os = "macos")]
    if let Some(b) = macos::MacGpu::detect() {
        return Box::new(b);
    }
    Box::new(NoGpu)
}

#[cfg(feature = "gpu-nvidia")]
mod nvidia {
    use super::GpuBackend;
    use nvml_wrapper::Nvml;

    /// GPU backend for NVIDIA cards via NVML. Picks the first device the
    /// driver reports. The NVML shared library is loaded lazily at runtime,
    /// so `detect()` returns None on machines without the NVIDIA driver
    /// installed — this allows the same binary to ship on macOS/Linux/Windows.
    pub struct NvidiaGpu {
        nvml: Nvml,
        device_index: u32,
        name: String,
        usage: Option<f32>,
        memory: Option<(u64, u64)>,
        processes: Option<Vec<(u32, f32)>>,
        last_seen_us: u64,
    }

    impl NvidiaGpu {
        pub fn detect() -> Option<Self> {
            let nvml = Nvml::init().ok()?;
            // Require at least one device
            let count = nvml.device_count().ok()?;
            if count == 0 {
                return None;
            }
            let mut me = Self {
                nvml,
                device_index: 0,
                name: String::new(),
                usage: None,
                memory: None,
                processes: None,
                last_seen_us: 0,
            };
            // Initial sample so name is populated; ignore errors so we can
            // still report "unknown" gracefully if the driver is flaky.
            me.refresh();
            if me.name.is_empty() {
                me.name = "NVIDIA GPU".to_string();
            }
            Some(me)
        }

        fn poll(&mut self) -> Result<(), nvml_wrapper::error::NvmlError> {
            let device = self.nvml.device_by_index(self.device_index)?;
            self.name = device.name()?;
            let util = device.utilization_rates()?;
            self.usage = Some(util.gpu as f32);
            let mem = device.memory_info()?;
            self.memory = Some((mem.used, mem.total));

            // Per-process utilization. NVML reports samples since
            // last_seen_us; we keep a running cursor and dedupe by PID.
            match device.process_utilization_stats(self.last_seen_us) {
                Ok(samples) => {
                    let mut latest: std::collections::HashMap<u32, (u64, f32)> =
                        std::collections::HashMap::new();
                    let mut max_ts = self.last_seen_us;
                    for s in samples {
                        if s.timestamp > max_ts {
                            max_ts = s.timestamp;
                        }
                        let entry = latest.entry(s.pid).or_insert((0, 0.0));
                        if s.timestamp >= entry.0 {
                            *entry = (s.timestamp, s.sm_util as f32);
                        }
                    }
                    self.last_seen_us = max_ts;
                    self.processes = Some(latest.into_iter().map(|(p, (_, u))| (p, u)).collect());
                }
                Err(_) => {
                    // NotFound is normal when no process has used the GPU
                    // in the sample window; keep last value or empty.
                    if self.processes.is_none() {
                        self.processes = Some(Vec::new());
                    }
                }
            }
            Ok(())
        }
    }

    impl GpuBackend for NvidiaGpu {
        fn name(&self) -> &str {
            &self.name
        }
        fn usage(&self) -> Option<f32> {
            self.usage
        }
        fn memory(&self) -> Option<(u64, u64)> {
            self.memory
        }
        fn processes(&self) -> Option<Vec<(u32, f32)>> {
            self.processes.clone()
        }
        fn refresh(&mut self) {
            let _ = self.poll();
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::GpuBackend;
    use std::process::Command;

    /// GPU backend for Apple Silicon (and Intel discrete) Macs that scrapes
    /// `ioreg -r -c IOAccelerator`. Works without sudo. The GPU on Apple
    /// Silicon shares system RAM (unified memory), so `memory()` is left as
    /// None — the GPU's allocation is a moving slice of system RAM, not a
    /// fixed VRAM total.
    pub struct MacGpu {
        name: String,
        usage: Option<f32>,
    }

    impl MacGpu {
        pub fn detect() -> Option<Self> {
            let snap = read_ioreg()?;
            let name = snap.model?;
            Some(Self {
                name,
                usage: snap.utilization,
            })
        }
    }

    impl GpuBackend for MacGpu {
        fn name(&self) -> &str {
            &self.name
        }
        fn usage(&self) -> Option<f32> {
            self.usage
        }
        fn memory(&self) -> Option<(u64, u64)> {
            None
        }
        fn refresh(&mut self) {
            if let Some(snap) = read_ioreg() {
                self.usage = snap.utilization;
            }
        }
    }

    struct Snapshot {
        model: Option<String>,
        utilization: Option<f32>,
    }

    fn read_ioreg() -> Option<Snapshot> {
        let output = Command::new("ioreg")
            .args(["-r", "-c", "IOAccelerator", "-d", "1"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        Some(Snapshot {
            model: extract_quoted(&text, "model"),
            utilization: extract_int_after(&text, "\"Device Utilization %\"").map(|i| i as f32),
        })
    }

    /// Find `"<key>" = "<value>"` and return value.
    fn extract_quoted(text: &str, key: &str) -> Option<String> {
        let needle = format!("\"{}\"", key);
        let idx = text.find(&needle)?;
        let rest = text[idx + needle.len()..].trim_start();
        let rest = rest.strip_prefix('=')?.trim_start();
        let rest = rest.strip_prefix('"')?;
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    }

    /// Find `<key>=<digits>` (key includes its own quotes) and return the int.
    fn extract_int_after(text: &str, key: &str) -> Option<u64> {
        let idx = text.find(key)?;
        let rest = text[idx + key.len()..].trim_start();
        let rest = rest.strip_prefix('=')?.trim_start();
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        rest[..end].parse().ok()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const SAMPLE: &str = r#"
+-o AGXAcceleratorG17X  <class AGXAcceleratorG17X, id 0x10000060f>
    {
      "PerformanceStatistics" = {"Device Utilization %"=42,"Tiler Utilization %"=17}
      "model" = "Apple M5 Pro"
      "gpu-core-count" = 20
    }
"#;

        #[test]
        fn parses_model_and_utilization() {
            assert_eq!(
                extract_quoted(SAMPLE, "model").as_deref(),
                Some("Apple M5 Pro")
            );
            assert_eq!(
                extract_int_after(SAMPLE, "\"Device Utilization %\""),
                Some(42)
            );
        }

        #[test]
        fn missing_key_returns_none() {
            assert_eq!(extract_quoted(SAMPLE, "no-such-key"), None);
            assert_eq!(extract_int_after(SAMPLE, "\"No Such Stat\""), None);
        }
    }
}
