//! The function the schemata add to each file they build with mutants.

/// The function each file built with mutants gains: which mutant runs,
/// noting, when asked, which thread reached which function.
pub(super) const CHOOSE: &str = r#"
#[doc(hidden)]
#[allow(dead_code, unused, clippy::all)]
fn __flot_schemata(function: u32) -> u32 {
    static ACTIVE: ::std::sync::OnceLock<u32> = ::std::sync::OnceLock::new();
    static TRACE: ::std::sync::OnceLock<Option<::std::path::PathBuf>> = ::std::sync::OnceLock::new();
    ::std::thread_local! {
        static SEEN: ::std::cell::RefCell<::std::collections::BTreeSet<u32>> =
            ::std::cell::RefCell::new(::std::collections::BTreeSet::new());
    }
    let trace = TRACE.get_or_init(|| ::std::env::var_os("FLOT_SCHEMATA_TRACE").map(::std::path::PathBuf::from));
    if let Some(dir) = trace {
        if SEEN.try_with(|seen| seen.borrow_mut().insert(function)).unwrap_or(false) {
            let thread = ::std::thread::current();
            let line = format!("{} {}\n", function, thread.name().unwrap_or(""));
            let path = dir.join(::std::process::id().to_string());
            if let Ok(mut file) = ::std::fs::OpenOptions::new().create(true).append(true).open(path) {
                let _ = ::std::io::Write::write_all(&mut file, line.as_bytes());
            }
        }
    }
    *ACTIVE.get_or_init(|| {
        ::std::env::var("FLOT_SCHEMATA_MUTANT").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
    })
}
"#;
