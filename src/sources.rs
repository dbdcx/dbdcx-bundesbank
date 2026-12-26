//! The functions: what they ask the source for, and their columns.

use dbdcx::Error;
use dbdcx::arrow_array::Array;
use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::Date64Type;
use dbdcx::functions::Metadata;

use crate::delimited::Source;
use crate::http::{Url, percent_encode};
use crate::value::{Column, Type};

/// The period of a series with a date; None if it is NULL. The frequency is the first part of the key. The API takes
/// a date for the period that it is in, but not for quarters.
fn period(call: &Metadata, position: usize, key: &str) -> Result<Option<String>, Error> {
    let argument = call.constant_argument(position)?;
    if argument.is_null(0) {
        return Ok(None);
    }
    let date = argument.as_primitive::<Date64Type>().value_as_date(0);
    let date = date.ok_or("the date is out of range")?;
    let format = if key.starts_with("Q.") { "%Y-Q%q" } else { "%Y-%m-%d" };
    Ok(Some(date.format(format).to_string()))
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
        let key = call.string_argument(1)?;
        Ok(Url::new(format!(
            "https://api.statistiken.bundesbank.de/rest/data/{flow}/{}",
            percent_encode(&key)
        ))
        .with("format", "sdmx_csv")
        .with_optional("startPeriod", period(call, 2, &key)?)
        .with_optional("endPeriod", period(call, 3, &key)?)
        .with_optional("lastNObservations", last))
    }
}
