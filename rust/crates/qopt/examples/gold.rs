//! Temporary golden harness of RS-15: `gold <group> <cmd> ...` = `q <group> <cmd> ...` without the other crates.
fn main() {
    let code = match qlib::args::os_args() {
        Ok(a) => qopt::dispatch(&a),
        Err(e) => qlib::err::finish(Err(e)),
    };
    qlib::out::flush();
    std::process::exit(code);
}
