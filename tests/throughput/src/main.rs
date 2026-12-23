//! TASK-053 S1: the measurement harness of MS-013 section 8.2.
//!
//! One run measures one configuration and prints ONE JSON line on stdout.
//! `--help` lists the flags. On Windows only the network mode runs and the
//! CPU times are missing (empty `threads_cpu`, zero `writer_cpu_ms`). The same binary is also the subscriber: the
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

#[cfg(any(target_os = "linux", windows))]
mod args;
#[cfg(any(target_os = "linux", windows))]
mod client;
#[cfg(any(target_os = "linux", windows))]
mod load;
#[cfg(any(target_os = "linux", windows))]
mod observe;
#[cfg(any(target_os = "linux", windows))]
mod run;
#[cfg(any(target_os = "linux", windows))]
mod safety;
#[cfg(any(target_os = "linux", windows))]
mod schedule;
#[cfg(any(target_os = "linux", windows))]
mod verdict;

#[cfg(any(target_os = "linux", windows))]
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

#[cfg(not(any(target_os = "linux", windows)))]
fn main() -> std::process::ExitCode {
    eprintln!("dot-logger-throughput runs on Linux and Windows only");
    std::process::ExitCode::from(2)
}
