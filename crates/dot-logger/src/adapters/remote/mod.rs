//! Bounded gRPC, host-driven management and receiving-application ACKs.
//! All operations are general-path. The host owns the runtime and actual IO.
mod hub;
pub(crate) mod ledger;
mod receiver;
mod server;
mod types;
mod wire;
#[cfg(test)]
pub(crate) use hub::unpack_boundary;
pub use hub::{Command, CommandInbox, PendingAck, RemoteDelivery, RemoteHub};
/// Hub stream events, for the facade's switch tests (TASK-052 S2·S3).
#[cfg(test)]
pub(crate) use hub::{EndCause, Event, Subscription};
pub use receiver::{Reassembler, ReceivedRecord};
pub(crate) use server::serving_runtime;
pub use server::{REASON_KEY, RemoteServer};
pub use types::*;
pub(crate) use wire::marker_frames_fit;
#[cfg(test)]
mod ledger_tests;
#[cfg(test)]
mod marker_wire_tests;
#[cfg(test)]
mod tests;
