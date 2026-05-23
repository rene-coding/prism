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
    Box::new(NoGpu)
}
