//! The composition root: the only place that knows both adapters, and
//! where flot's binary, started again by flot, serves as its lifeline.

fn main() -> std::process::ExitCode {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if let Some(code) = flot::engine::exec::lifeline::serve_if_asked() {
        return code;
    }
    let code = flot::adapters::cli::main(flot::adapters::mcp::serve_stdio);
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    flot::engine::exec::lifeline::close();
    code
}
