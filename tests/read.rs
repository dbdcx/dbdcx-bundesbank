//! The functions through `dbdcx-driver`, which answers their requests with the files of tests/answers: the first two
//! records of real answers, with short geometries and texts.

use std::cell::RefCell;
use std::sync::LazyLock;

use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::{Float64Type, Int64Type};
use dbdcx::arrow_array::{Array, RecordBatch};
use dbdcx::arrow_schema::DataType;
use dbdcx_driver::{Argument, Call, Extension, Host, HttpRequest, HttpResponse, Kind, Output, Result};

static EXTENSION: LazyLock<Extension> = LazyLock::new(|| {
    let path = std::env::var_os("EXTENSION_WASM").expect("EXTENSION_WASM is set by bazel test");
    Extension::load_file(path).unwrap()
});

/// Answers requests with a function that also gets the number of the requests before, and keeps them.
struct Source<F> {
    answer: F,
    requests: RefCell<Vec<HttpRequest>>,
}

impl<F: Fn(&HttpRequest, usize) -> HttpResponse> Source<F> {
    fn new(answer: F) -> Self {
        Self {
            answer,
            requests: RefCell::default(),
        }
    }
}

impl<F: Fn(&HttpRequest, usize) -> HttpResponse> Host for Source<F> {
    fn http(&self, request: HttpRequest) -> Result<HttpResponse> {
        let count = self.requests.borrow().len();
        self.requests.borrow_mut().push(request.clone());
        Ok((self.answer)(&request, count))
    }
}

fn respond(status: u16, body: impl Into<Vec<u8>>) -> HttpResponse {
    HttpResponse {
        status,
        headers: Vec::new(),
        body: body.into(),
    }
}

fn file(name: &str) -> Vec<u8> {
    std::fs::read(format!("tests/answers/{name}")).unwrap()
}

fn text(text: &str) -> Argument {
    Argument::Text(text.into())
}

fn run(function: &str, arguments: impl Into<Vec<Argument>>, host: &dyn Host) -> Result<Output> {
    let mut call = Call::new(Kind::Table, function);
    call.arguments = arguments.into();
    let output = EXTENSION.run(&call, host)?;
    assert_eq!(output.live_http_requests, 0, "every request was dropped");
    Ok(output)
}

fn error(function: &str, arguments: impl Into<Vec<Argument>>, host: &dyn Host) -> String {
    match run(function, arguments, host) {
        Ok(_) => panic!("{function} did not fail"),
        Err(error) => error.0,
    }
}

/// The values of a column as texts, `NULL` for NULL. Dates are days since 1970, and times microseconds.
fn column(output: &Output, name: &str) -> Vec<String> {
    let values = |batch: RecordBatch| {
        let column = batch
            .column_by_name(name)
            .unwrap_or_else(|| panic!("a column {name}"))
            .clone();
        let value = move |row| {
            if column.is_null(row) {
                return "NULL".to_owned();
            }
            match column.data_type() {
                DataType::Int64 => column.as_primitive::<Int64Type>().value(row).to_string(),
                DataType::Float64 => column.as_primitive::<Float64Type>().value(row).to_string(),
                _ => column.as_string::<i32>().value(row).to_owned(),
            }
        };
        (0..batch.num_rows()).map(value).collect::<Vec<_>>()
    };
    output.batches().unwrap().into_iter().flat_map(values).collect()
}

/// Runs a function whose requests go to the URL and are answered with the file, and compares some columns.
fn reads(function: &str, arguments: impl Into<Vec<Argument>>, url: &str, answer: &str, columns: &[(&str, &[&str])]) {
    let source = Source::new(|_, _| respond(200, file(answer)));
    let output = run(function, arguments, &source).unwrap();
    for request in source.requests.borrow().iter() {
        assert!(
            request.method == "GET" && request.url.starts_with(url),
            "{}",
            request.url
        );
    }
    for (name, values) in columns {
        assert_eq!(column(&output, name), *values, "{name}");
    }
}

#[test]
fn reads_bundesbank_series() {
    reads(
        "bundesbank_series",
        [text("BBEX3"), text("D.USD+GBP.EUR.BB.AC.000"), text("2026-12-23")],
        "https://api.statistiken.bundesbank.de/rest/data/BBEX3/D.USD%2BGBP.EUR.BB.AC.000",
        "bundesbank_series.csv",
        &[
            ("series", &["BBEX3.D.GBP.EUR.BB.AC.000", "BBEX3.D.GBP.EUR.BB.AC.000"]),
            (
                "title",
                &[
                    "Euro-Referenzkurs der EZB / 1 EUR = ... GBP / Vereinigtes Königreich",
                    "Euro-Referenzkurs der EZB / 1 EUR = ... GBP / Vereinigtes Königreich",
                ],
            ),
            ("period", &["2026-12-23", "2026-12-24"]),
            ("value", &["0.8367", "0.83718"]),
            ("unit", &["GBP", "GBP"]),
            ("unit_multiplier", &["0", "0"]),
            ("change", &["0.1", "0.1"]),
            (
                "source",
                &["Europäische Zentralbank (EZB).", "Europäische Zentralbank (EZB)."],
            ),
        ],
    );
}

#[test]
fn retries_when_the_server_fails() {
    let source = Source::new(|_, count| match count {
        0 | 1 => respond(503, "busy"),
        _ => respond(200, file("bundesbank_series.csv")),
    });
    run(
        "bundesbank_series",
        [text("BBEX3"), text("D.USD+GBP.EUR.BB.AC.000"), text("2026-12-23")],
        &source,
    )
    .unwrap();
    let source = Source::new(|_, _| respond(503, "busy"));
    let message = error(
        "bundesbank_series",
        [text("BBEX3"), text("D.USD+GBP.EUR.BB.AC.000"), text("2026-12-23")],
        &source,
    );
    assert!(message.contains("HTTP 503") && message.contains("busy"), "{message}");
    assert_eq!(source.requests.borrow().len(), 3);
    let source = Source::new(|_, _| respond(404, "gone"));
    assert!(
        error(
            "bundesbank_series",
            [text("BBEX3"), text("D.USD+GBP.EUR.BB.AC.000"), text("2026-12-23")],
            &source
        )
        .contains("HTTP 404")
    );
    assert_eq!(source.requests.borrow().len(), 1);
}

#[test]
fn series_have_a_range() {
    let source = Source::new(|_, _| respond(200, file("bundesbank_series.csv")));
    let arguments = [
        text("BBEX3"),
        text("D..EUR"),
        text("2026-01-01"),
        text("2026-07-01"),
        Argument::Integer(3),
    ];
    run("bundesbank_series", arguments, &source).unwrap();
    assert_eq!(
        source.requests.borrow()[0].url,
        "https://api.statistiken.bundesbank.de/rest/data/BBEX3/D..EUR?format=sdmx_csv&startPeriod=2026-01-01&endPeriod=2026-07-01\
         &lastNObservations=3"
    );
    let arguments = [
        text("BBEX3"),
        text("D"),
        Argument::Null,
        Argument::Null,
        Argument::Integer(0),
    ];
    error("bundesbank_series", arguments, &source);
    assert_eq!(source.requests.borrow().len(), 1);
}

#[test]
fn quarters_have_a_period_of_their_own() {
    let source = Source::new(|_, _| respond(200, file("bundesbank_series.csv")));
    let arguments = [text("BBNZ1"), text("Q.DE.N"), text("2025-12-31"), text("2026-04-01")];
    run("bundesbank_series", arguments, &source).unwrap();
    let url = &source.requests.borrow()[0].url;
    assert!(url.ends_with("&startPeriod=2025-Q4&endPeriod=2026-Q2"), "{url}");
}

#[test]
fn lists_the_dataflows() {
    let source = Source::new(|_, _| respond(200, file("bundesbank_dataflows.xml")));
    let output = run("bundesbank_dataflows", [], &source).unwrap();
    for (name, values) in [
        ("flow", ["BBAF3", "BBAF4"]),
        (
            "name_german",
            [
                "Gesamtwirtschaftliche Finanzierungsrechnung - Internetzeitreihen",
                "Zeitreihen ESVG 95",
            ],
        ),
        ("structure", ["BBK_AQFA2010", "BBK_BBAFK"]),
    ] {
        assert_eq!(column(&output, name), values, "{name}");
    }
}
