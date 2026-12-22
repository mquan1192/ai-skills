//! Temporary golden harness of RS-12: `gold <group> <cmd> ...` = `q <group> <cmd> ...` without the other crates.
fn main() {
    let code = match qlib::args::os_args() {
        Ok(a) => qreview::dispatch(&a),
        Err(e) => qlib::err::finish(Err(e)),
    };
    qlib::out::flush();
    std::process::exit(code);
}
