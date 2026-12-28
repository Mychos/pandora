use std::time::Instant;

use pandora_core::bridge::protocol::Request;
use pandora_core::bridge::socket::Stream;
pub struct Waiting {
    pub stream: Stream,
    pub caller: String,
    pub id: Option<u64>,
    pub request: Request,
    pub since: Instant,
}
