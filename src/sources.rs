//! The functions: what they ask the source for, and their columns.

use dbdcx::Error;
use dbdcx::functions::Metadata;

use crate::delimited::Source;
use crate::http::{Url, percent_encode};
use crate::value::{Column, Type};

fn check_period(name: &str, value: Option<String>) -> Result<Option<String>, Error> {
    let known = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    match value {
        Some(value) if value.len() < 4 || !value.bytes().all(known) => Err(Error::new(format!(
            "{name} must be a period like 2026, 2026-07, 2026-Q3 or 2026-07-01, not '{value}'"
        ))),
        value => Ok(value),
    }
}

/// The values of time series
pub struct Series;

impl Source for Series {
    const COLUMNS: &'static [Column] = &[
        ("series", "BBK_ID", Type::Varchar),
        ("title", "BBK_TITLE", Type::Varchar),
        ("period", "TIME_PERIOD", Type::Varchar),
        ("value", "OBS_VALUE", Type::Double),
        ("unit", "BBK_UNIT", Type::Varchar),
        ("unit_multiplier", "BBK_UNIT_MULT", Type::BigInt),
        ("change", "BBK_DIFF", Type::Double),
        ("comment", "BBK_COMM_GEN", Type::Varchar),
        ("source", "BBK_COMM_SRC", Type::Varchar),
    ];

    fn url(call: &Metadata) -> Result<Url, Error> {
        let last = call.optional_integer_argument(4)?;
        if last.is_some_and(|last| last < 1) {
            return Err(Error::new("last must be at least 1"));
        }
        let flow = percent_encode(&call.string_argument(0)?);
        let key = percent_encode(&call.string_argument(1)?);
        Ok(
            Url::new(format!("https://api.statistiken.bundesbank.de/rest/data/{flow}/{key}"))
                .with("format", "sdmx_csv")
                .with_optional("startPeriod", check_period("start", call.optional_string_argument(2)?)?)
                .with_optional("endPeriod", check_period("end", call.optional_string_argument(3)?)?)
                .with_optional("lastNObservations", last),
        )
    }
}
