//! Lists the dataflows, whose answer is XML.

use dbdcx::Error;
use dbdcx::arrow_buffer::Buffer;
use dbdcx::functions::{Description, Function, HostContext, Metadata, RunContext, TableWork, Worker};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::http;
use crate::value::{self, BatchBuilder, Column, Type};

const URL: &str = "https://api.statistiken.bundesbank.de/rest/metadata/dataflow/BBK";

const COLUMNS: &[Column] = &[
    ("flow", "", Type::Varchar),
    ("name", "", Type::Varchar),
    ("name_german", "", Type::Varchar),
    ("structure", "", Type::Varchar),
];

pub struct ListDataflows;

impl Function for ListDataflows {
    async fn describe_call(_: &Metadata, _: &HostContext) -> Result<Description, Error> {
        Description::from_schema(&value::schema(COLUMNS))
    }

    async fn run(call: &Metadata, cx: &mut RunContext) -> Result<(), Error> {
        cx.yield_work(TableWork::new(list).constant_state(call.bytes()).produces_output())
            .await?;
        Ok(())
    }
}

async fn list(_: &Buffer, worker: &mut Worker) -> Result<Vec<u8>, Error> {
    let mut response = http::send(worker.host(), URL).await?;
    let mut body = Vec::new();
    while let Some(piece) = response.next().await? {
        body.extend_from_slice(&piece);
    }
    let mut batch = BatchBuilder::new(COLUMNS);
    for flow in dataflows(&body)? {
        batch.add([flow.id, flow.name, flow.name_german, flow.structure].map(|value| value.map(Into::into)));
    }
    batch.emit(worker).await?;
    Ok(Vec::new())
}

#[derive(Debug, Default, PartialEq)]
struct Dataflow {
    id: Option<String>,
    name: Option<String>,
    name_german: Option<String>,
    structure: Option<String>,
}

fn attribute(element: &BytesStart, name: &str) -> Option<String> {
    let attribute = element.try_get_attribute(name).ok()??;
    Some(String::from_utf8_lossy(&attribute.value).into_owned())
}

/// The elements Dataflow. Each has names in some languages, and a Ref to the structure of its keys.
fn dataflows(xml: &[u8]) -> Result<Vec<Dataflow>, Error> {
    let error = |_| Error::new(format!("the Bundesbank did not answer XML: {}", http::excerpt(xml)));
    let mut reader = Reader::from_reader(xml);
    let (mut flows, mut language) = (Vec::<Dataflow>::new(), None);
    loop {
        match reader.read_event().map_err(error)? {
            Event::Start(element) | Event::Empty(element) => match (element.local_name().as_ref(), flows.last_mut()) {
                (b"Dataflow", _) => flows.push(Dataflow {
                    id: attribute(&element, "id"),
                    ..Dataflow::default()
                }),
                (b"Name", _) => language = attribute(&element, "xml:lang"),
                (b"Ref", Some(flow)) => flow.structure = attribute(&element, "id"),
                _ => {}
            },
            Event::Text(text) => {
                let name = match (flows.last_mut(), language.as_deref()) {
                    (Some(flow), Some("en")) => &mut flow.name,
                    (Some(flow), Some("de")) => &mut flow.name_german,
                    _ => continue,
                };
                let text = String::from_utf8_lossy(&text).into_owned();
                name.get_or_insert_default().push_str(&text);
            }
            // Such as &amp;, which are not in the texts
            Event::GeneralRef(reference) => {
                let name = match (flows.last_mut(), language.as_deref()) {
                    (Some(flow), Some("en")) => &mut flow.name,
                    (Some(flow), Some("de")) => &mut flow.name_german,
                    _ => continue,
                };
                let character = match reference.as_ref() {
                    b"amp" => '&',
                    b"lt" => '<',
                    b"gt" => '>',
                    b"quot" => '"',
                    b"apos" => '\'',
                    _ => reference.resolve_char_ref().ok().flatten().unwrap_or('\u{fffd}'),
                };
                name.get_or_insert_default().push(character);
            }
            Event::End(element) if element.local_name().as_ref() == b"Name" => language = None,
            Event::Eof => return Ok(flows),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dataflows_have_names_and_a_structure() {
        let xml = r#"<?xml version="1.0" ?><m:Structure><s:Dataflow agencyID="BBK" id="A"><c:Name xml:lang="en">Rates &amp;
 more</c:Name><c:Name xml:lang="de">Sätze</c:Name><s:Structure><Ref id="S"></Ref></s:Structure></s:Dataflow>
<s:Dataflow id="B"/></m:Structure>"#;
        let text = |value: &str| Some(value.to_owned());
        let expected = Dataflow {
            id: text("A"),
            name: text("Rates &\n more"),
            name_german: text("Sätze"),
            structure: text("S"),
        };
        let flows = dataflows(xml.as_bytes()).unwrap();
        assert_eq!((flows.len(), &flows[0]), (2, &expected));
        assert_eq!(flows[1].id, text("B"));
    }
}
