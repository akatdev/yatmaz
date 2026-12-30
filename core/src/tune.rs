//! Search hook for the numbers of the step. Without the `tune` feature every
//! knob is its plain default and costs nothing.
#[cfg(feature = "tune")]
thread_local! {
    pub static KNOBS: std::cell::RefCell<Vec<f32>> = std::cell::RefCell::new(
        std::env::var("KNOB").map_or(vec![], |s| {
            // KNOB=@177=0.8,178=0.17 names them.
            if let Some(s) = s.strip_prefix('@') {
                let mut v = vec![f32::NAN; 1100];
                for (k, x) in s.split(',').filter_map(|p| p.split_once('=')) {
                    v[k.parse::<usize>().unwrap()] = x.parse().unwrap();
                }
                return v;
            }
            s.split(',').map(|x| x.parse().unwrap_or(f32::NAN)).collect()
        })
    );
}
#[cfg(feature = "tune")]
pub(crate) fn knob(k: usize, default: f32) -> f32 {
    KNOBS.with_borrow(|v| v.get(k).copied().filter(|x| !x.is_nan()).unwrap_or(default))
}
#[cfg(not(feature = "tune"))]
#[inline(always)]
pub(crate) fn knob(_: usize, default: f32) -> f32 {
    default
}
/// `TRACE=1` prints what the step planner decides.
macro_rules! trace {
    ($($arg:tt)*) => {
        #[cfg(feature = "tune")]
        if std::env::var("TRACE").is_ok() {
            eprintln!($($arg)*);
        }
    };
}
pub(crate) use trace;
