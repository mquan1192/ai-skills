//! `qdev`: maintainer tools (plan 2.2, never shipped). Frame by RS-04.
#![forbid(unsafe_code)]

fn main() {
    let argv = match qlib::args::os_args() {
        Ok(a) => a,
        Err(e) => {
            let code = qlib::err::finish(Err(e));
            qlib::out::flush();
            std::process::exit(code);
        }
    };
    let code = qdev::dispatch(&argv);
    qlib::out::flush();
    std::process::exit(code);
}
