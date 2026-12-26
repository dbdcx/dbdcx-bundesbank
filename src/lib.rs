//! Deutsche Bundesbank: Time Series. sources.rs has what the functions ask for and their columns, and delimited.rs
//! their implementation.

mod dataflows;
mod delimited;
mod http;
mod parser;
mod sources;
mod value;

use delimited::Read;

dbdcx::export! {
    table "bundesbank_series" => Read<sources::Series>,
    table "bundesbank_dataflows" => dataflows::ListDataflows,
}
