//! Internal checked-in protocol; both copies are checked against logger.proto.
/// `Frame.kind` (logger.proto). Kinds 3-5 go only to a stream that asked
/// for markers (MS-013 §5.6).
pub(crate) const KIND_HANDSHAKE: u32 = 0;
pub(crate) const KIND_CHUNK: u32 = 1;
pub(crate) const KIND_GAP: u32 = 2;
#[allow(dead_code)] // The client reads markers in TASK-052 S4.
pub(crate) const KIND_MARKER: u32 = 3;
#[allow(dead_code)] // The client reads markers in TASK-052 S4.
pub(crate) const KIND_HEARTBEAT: u32 = 4;
#[allow(dead_code)] // The client reads markers in TASK-052 S4.
pub(crate) const KIND_END: u32 = 5;
/// `SubscribeRequest.epoch_markers`.
pub(crate) const MARKERS_OFF: u32 = 0;
#[allow(dead_code)] // The client reads markers in TASK-052 S4.
pub(crate) const MARKERS_PREFERRED: u32 = 1;
#[allow(dead_code)] // The client reads markers in TASK-052 S4.
pub(crate) const MARKERS_REQUIRED: u32 = 2;
/// `StreamEnd.reason`.
#[allow(dead_code)] // The client reads markers in TASK-052 S4.
pub(crate) const END_SHUTDOWN: u32 = 1;
#[allow(dead_code)] // The client reads markers in TASK-052 S4.
pub(crate) const END_MARKER_OVERFLOW: u32 = 2;
#[allow(dead_code)] // The client reads markers in TASK-052 S4.
pub(crate) const END_LIMIT: u32 = 3;
#[allow(dead_code)] // The client reads markers in TASK-052 S4.
pub(crate) const END_LEASE: u32 = 4;
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct Source {
    #[prost(sint64, tag = "1")]
    pub ticks: i64,
    #[prost(uint64, tag = "2")]
    pub clock_domain: u64,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct Record {
    #[prost(bytes = "vec", tag = "1")]
    pub session: Vec<u8>,
    #[prost(uint32, tag = "2")]
    pub producer: u32,
    #[prost(uint64, tag = "3")]
    pub sequence: u64,
    #[prost(uint32, tag = "4")]
    pub channel: u32,
    #[prost(bytes = "vec", tag = "5")]
    pub schema: Vec<u8>,
    #[prost(uint32, tag = "6")]
    pub schema_version: u32,
    #[prost(uint64, tag = "7")]
    pub revision: u64,
    #[prost(uint64, tag = "8")]
    pub mono: u64,
    #[prost(sint64, tag = "9")]
    pub real: i64,
    #[prost(message, optional, tag = "10")]
    pub source: Option<Source>,
    #[prost(uint32, tag = "11")]
    pub level: u32,
    #[prost(uint32, tag = "12")]
    pub importance: u32,
    #[prost(uint64, tag = "13")]
    pub payload_length: u64,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct QueryMessage {
    #[prost(uint32, tag = "1")]
    pub basis: u32,
    #[prost(uint64, tag = "2")]
    pub clock_domain: u64,
    #[prost(bytes = "vec", tag = "3")]
    pub from: Vec<u8>,
    #[prost(bytes = "vec", tag = "4")]
    pub to: Vec<u8>,
    #[prost(uint32, optional, tag = "5")]
    pub channel: Option<u32>,
    #[prost(uint32, tag = "6")]
    pub minimum_level: u32,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct Request {
    #[prost(uint32, tag = "1")]
    pub major: u32,
    #[prost(uint64, tag = "2")]
    pub handle: u64,
    #[prost(uint64, tag = "3")]
    pub cursor: u64,
    #[prost(message, optional, tag = "4")]
    pub query: Option<QueryMessage>,
    #[prost(message, optional, tag = "5")]
    pub record: Option<Record>,
    #[prost(uint32, tag = "6")]
    pub target: u32,
    #[prost(uint32, tag = "7")]
    pub boundary: u32,
    #[prost(uint64, tag = "8")]
    pub offset: u64,
    #[prost(uint32, tag = "9")]
    pub length: u32,
    #[prost(uint64, tag = "10")]
    pub generation: u64,
    #[prost(uint32, tag = "11")]
    pub action: u32,
    #[prost(uint64, tag = "12")]
    pub from: u64,
    #[prost(uint32, tag = "13")]
    pub numerator: u32,
    #[prost(uint32, tag = "14")]
    pub denominator: u32,
    #[prost(bytes = "vec", tag = "15")]
    pub data: Vec<u8>,
    #[prost(uint64, tag = "16")]
    pub other: u64,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct Item {
    #[prost(message, optional, tag = "1")]
    pub record: Option<Record>,
    #[prost(bytes = "vec", tag = "2")]
    pub inline: Vec<u8>,
    #[prost(uint64, tag = "3")]
    pub blob: u64,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct Reply {
    #[prost(uint32, tag = "1")]
    pub major: u32,
    #[prost(uint32, tag = "2")]
    pub kind: u32,
    #[prost(bytes = "vec", tag = "3")]
    pub session: Vec<u8>,
    #[prost(uint64, tag = "4")]
    pub revision: u64,
    #[prost(uint64, tag = "5")]
    pub handle: u64,
    #[prost(uint64, tag = "6")]
    pub cursor: u64,
    #[prost(uint64, tag = "7")]
    pub generation: u64,
    #[prost(uint32, tag = "8")]
    pub state: u32,
    #[prost(message, repeated, tag = "9")]
    pub items: Vec<Item>,
    #[prost(bytes = "vec", tag = "10")]
    pub data: Vec<u8>,
    #[prost(uint32, tag = "11")]
    pub confirmed: u32,
    #[prost(uint32, tag = "12")]
    pub outcome: u32,
    #[prost(uint32, tag = "13")]
    pub reason: u32,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct SubscribeRequest {
    #[prost(uint32, tag = "1")]
    pub major: u32,
    #[prost(uint32, optional, tag = "2")]
    pub channel: Option<u32>,
    #[prost(uint32, tag = "3")]
    pub minimum_level: u32,
    #[prost(bool, tag = "4")]
    pub originals: bool,
    #[prost(bool, tag = "5")]
    pub disconnect: bool,
    #[prost(uint32, tag = "6")]
    pub records: u32,
    #[prost(uint64, tag = "7")]
    pub bytes: u64,
    #[prost(uint64, tag = "8")]
    pub age_ms: u64,
    #[prost(uint32, tag = "9")]
    pub epoch_markers: u32,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct Frame {
    #[prost(uint32, tag = "1")]
    pub major: u32,
    #[prost(uint64, tag = "2")]
    pub subscription: u64,
    #[prost(uint64, tag = "3")]
    pub transfer: u64,
    #[prost(uint64, tag = "4")]
    pub generation: u64,
    #[prost(message, optional, tag = "5")]
    pub record: Option<Record>,
    #[prost(uint64, tag = "6")]
    pub total: u64,
    #[prost(uint64, tag = "7")]
    pub offset: u64,
    #[prost(uint32, tag = "8")]
    pub checksum: u32,
    #[prost(bytes = "vec", tag = "9")]
    pub data: Vec<u8>,
    #[prost(bool, tag = "10")]
    pub original: bool,
    #[prost(bool, tag = "11")]
    pub late: bool,
    #[prost(uint64, tag = "12")]
    pub gap_first: u64,
    #[prost(uint64, tag = "13")]
    pub gap_last: u64,
    #[prost(uint32, tag = "14")]
    pub kind: u32,
    #[prost(uint32, tag = "15")]
    pub gap_reason: u32,
    #[prost(bool, tag = "16")]
    pub epoch_markers: bool,
    #[prost(message, optional, tag = "17")]
    pub marker: Option<EpochMarker>,
    #[prost(message, optional, tag = "18")]
    pub end: Option<StreamEnd>,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct EpochMarker {
    #[prost(uint64, tag = "1")]
    pub epoch: u64,
    #[prost(bool, tag = "2")]
    pub enabled: bool,
    #[prost(uint64, tag = "3")]
    pub at_ns: u64,
    /// Per producer: LE `u32` producer id, then LE `u64` boundary.
    #[prost(bytes = "vec", tag = "4")]
    pub boundary: Vec<u8>,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct StreamEnd {
    #[prost(uint32, tag = "1")]
    pub reason: u32,
    #[prost(uint64, tag = "2")]
    pub cut: u64,
    #[prost(uint64, tag = "3")]
    pub unacked: u64,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct AckRequest {
    #[prost(uint32, tag = "1")]
    pub major: u32,
    #[prost(uint64, tag = "2")]
    pub subscription: u64,
    #[prost(uint64, tag = "3")]
    pub transfer: u64,
    #[prost(uint64, tag = "4")]
    pub generation: u64,
    #[prost(bytes = "vec", tag = "5")]
    pub session: Vec<u8>,
    #[prost(uint32, tag = "6")]
    pub producer: u32,
    #[prost(uint64, tag = "7")]
    pub sequence: u64,
    /// Batched items; when nonempty the single-item fields above are unused.
    #[prost(message, repeated, tag = "8")]
    pub items: Vec<AckItem>,
}
#[derive(Clone, PartialEq, ::prost::Message)]
pub(crate) struct AckItem {
    #[prost(uint64, tag = "1")]
    pub transfer: u64,
    #[prost(uint64, tag = "2")]
    pub generation: u64,
    #[prost(bytes = "vec", tag = "3")]
    pub session: Vec<u8>,
    #[prost(uint32, tag = "4")]
    pub producer: u32,
    #[prost(uint64, tag = "5")]
    pub sequence: u64,
}
