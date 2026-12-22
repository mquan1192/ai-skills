//! Temporary golden harness of RS-06: `gold <group> <cmd> ...` = `q <group> <cmd> ...` without the other crates.
//! Golden cases were recorded on a local machine: a cloud session that runs them must give the same output.
fn main() {
    let local = qsetup::env::Machine { remote: None, ..qsetup::env::Machine::real() };
    let code = match qlib::args::os_args() {
        Ok(a) => qsetup::env::with(local, || qsetup::dispatch(&a)),
        Err(e) => qlib::err::finish(Err(e)),
    };
    qlib::out::flush();
    std::process::exit(code);
}
