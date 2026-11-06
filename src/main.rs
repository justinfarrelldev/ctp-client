//! Thin executable entry point; startup and all shared modules belong to the library.

/// Delegates native application startup without compiling a second module tree.
fn main() {
    #[cfg(target_os = "linux")]
    if let Some(latency) = ctp_client::bootstrap::audio::pulse_latency_default(
        std::env::var_os("PULSE_LATENCY_MSEC").as_deref(),
    ) {
        // SAFETY: This is the executable's initial single-threaded entry, before
        // bootstrap initializes GTK, SDL, logging or any application workers.
        // No running audio/render/native thread can concurrently read this value.
        unsafe {
            std::env::set_var("PULSE_LATENCY_MSEC", latency);
        }
    }
    ctp_client::bootstrap::run();
}
