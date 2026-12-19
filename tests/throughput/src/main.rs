//! TASK-053 S1: the measurement harness of MS-013 section 8.2.
//!
//! One run measures one configuration and prints ONE JSON line on stdout.
//! `--help` lists the flags. The same binary is also the subscriber: the
//! hidden `__client` subcommand runs in a child process so the logger
//! process's `profiling` totals hold no client work.
//!
//! The four common observation points are counted independently and never
//! merged: (1) records generated, (2) records the RT path accepted (and
//! refused, by reason), (3) unique record IDs the client received, and
//! (4) the drain from the writers' stop to the client's last receive, with
//! observation kept open through the logger's shutdown report and the
//! client's end.

// The result is one large `json!` literal.
#![recursion_limit = "512"]

#[cfg(target_os = "linux")]
mod args;
#[cfg(target_os = "linux")]
mod client;
#[cfg(target_os = "linux")]
mod load;
#[cfg(target_os = "linux")]
mod observe;
#[cfg(target_os = "linux")]
mod run;
#[cfg(target_os = "linux")]
mod safety;
#[cfg(target_os = "linux")]
mod schedule;
#[cfg(target_os = "linux")]
mod verdict;

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("__client") {
        return match client::child_main(&args[1..]) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("throughput client: {error}");
                std::process::ExitCode::from(3)
            }
        };
    }
    run::main(&args)
}

#[cfg(not(target_os = "linux"))]
fn main() -> std::process::ExitCode {
    eprintln!("dot-logger-throughput runs on Linux only");
    std::process::ExitCode::from(2)
}
