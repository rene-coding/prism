pub trait GpuBackend {
    fn name(&self) -> &str;
    fn usage(&self) -> Option<f32>;
    fn memory(&self) -> Option<(u64, u64)>;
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
    #[cfg(target_os = "macos")]
    if let Some(b) = macos::MacGpu::detect() {
        return Box::new(b);
    }
    Box::new(NoGpu)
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
