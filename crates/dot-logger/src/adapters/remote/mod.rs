//! Bounded gRPC, host-driven management and receiving-application ACKs.
//! All operations are general-path. The host owns the runtime and actual IO.
mod hub;
pub(crate) mod ledger;
mod receiver;
mod server;
mod types;
mod wire;
pub use hub::{Command, CommandInbox, PendingAck, RemoteDelivery, RemoteHub};
/// Hub stream events, for the facade's switch tests (TASK-052 S2).
#[cfg(test)]
pub(crate) use hub::{Event, Subscription};
pub use receiver::{Reassembler, ReceivedRecord};
pub use server::{REASON_KEY, RemoteServer};
pub use types::*;
#[cfg(test)]
mod ledger_tests;
#[cfg(test)]
mod tests;
