//! The judge of the conformance to RFC 7643, RFC 7644 and RFC 9865.
//!
//! `tests/fixtures/conformance/requirements.json` lists each normative
//! sentence of the RFCs. Each sentence is covered by tests, or has a status
//! that says why the crate does not test it. The number of sentences not yet
//! classified is fixed here and only goes down.

use std::collections::HashSet;

use serde::Deserialize;

use scim2_rfc::ScimService;
use scim2_rfc::bytes::Bytes;

use crate::sqlite::store::{SqliteGroups, SqliteUsers, open_in_memory};
use crate::support::{FailingUsers, Groups, SpacedIdUsers, Users};
use crate::transport::{Server, Transport};

const REQUIREMENTS: &str = include_str!("../fixtures/conformance/requirements.json");

// The number of requirements with the status "todo". Classify requirements,
// then lower it; it never goes up.
const TODO: usize = 0;

// One normative sentence of an RFC.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Requirement {
    id: String,
    rfc: u32,
    section: String,
    keywords: Vec<String>,
    text: String,
    #[serde(default)]
    context: Option<String>,
    status: Status,
    #[serde(default)]
    reason: Option<String>,
    // For a covered requirement: whether the crate follows the letter.
    #[serde(default)]
    conformance: Option<Conformance>,
    // The cases and the Rust tests that cover the requirement.
    #[serde(default)]
    cases: Vec<String>,
    #[serde(default)]
    tests: Vec<String>,
}

#[derive(Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "kebab-case")]
enum Conformance {
    Strict,
    Deviation,
}

#[derive(Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "kebab-case")]
enum Status {
    Todo,
    Covered,
    OutOfScope,
    Client,
    Application,
    Specification,
    Example,
}

fn requirements() -> serde_json::Result<Vec<Requirement>> {
    serde_json::from_str(REQUIREMENTS)
}

#[test]
fn gives_each_requirement_one_id_and_a_reason_when_it_is_not_tested() -> serde_json::Result<()> {
    let requirements = requirements()?;

    let mut ids = HashSet::new();
    for requirement in &requirements {
        assert!(
            ids.insert(&requirement.id),
            "{} is not unique",
            requirement.id
        );
        assert!(
            [7643, 7644, 9865].contains(&requirement.rfc),
            "{}",
            requirement.id
        );
        assert!(
            requirement
                .id
                .starts_with(&format!("{}-{}-", requirement.rfc, requirement.section)),
            "{}",
            requirement.id
        );
        assert!(!requirement.keywords.is_empty() && !requirement.text.is_empty());
        let covered = requirement.status == Status::Covered;
        let needs_reason = !matches!(requirement.status, Status::Todo | Status::Covered)
            || requirement.conformance == Some(Conformance::Deviation);
        assert_eq!(
            requirement.reason.is_some(),
            needs_reason,
            "{}: a reason goes with a deviation, or a status other than todo and covered",
            requirement.id
        );
        assert_eq!(
            requirement.conformance.is_some(),
            covered,
            "{}: a covered requirement, and only it, says its conformance",
            requirement.id
        );
        assert_eq!(
            !requirement.cases.is_empty() || !requirement.tests.is_empty(),
            covered,
            "{}: a covered requirement, and only it, cites its cases or tests",
            requirement.id
        );
        let _ = &requirement.context;
    }
    Ok(())
}

#[test]
fn counts_the_requirements_not_yet_classified() -> serde_json::Result<()> {
    let todo = requirements()?
        .iter()
        .filter(|requirement| requirement.status == Status::Todo)
        .count();

    assert_eq!(todo, TODO, "update TODO in tests/api/conformance.rs");
    Ok(())
}

const CASES: &str = "tests/fixtures/conformance/cases";
const BASE_URL: &str = "https://example.com/scim/v2";

// A request, then the answer that the RFCs expect from the service.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    requirements: Vec<String>,
    conformance: CaseConformance,
    #[serde(default)]
    reason: Option<String>,
    // The requests that build the state before the request.
    #[serde(default)]
    given: Vec<CaseRequest>,
    // A choice that HTTP cannot show cites Rust tests instead of a request.
    #[serde(default)]
    request: Option<CaseRequest>,
    #[serde(default)]
    expected: Option<Expected>,
    #[serde(default)]
    tests: Vec<String>,
    // The answer that the letter of the RFCs expects, for a deviation.
    #[serde(default)]
    letter: Option<Expected>,
    // "failing" for a store of users whose storage fails.
    #[serde(default)]
    store: Option<String>,
}

#[derive(Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "kebab-case")]
enum CaseConformance {
    Letter,
    Choice,
    Deviation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseRequest {
    method: String,
    path: String,
    #[serde(default)]
    headers: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    body: Option<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    status: u16,
    #[serde(default)]
    headers: std::collections::BTreeMap<String, String>,
    // The members that the body holds; it can hold others.
    #[serde(default)]
    body: Option<serde_json::Value>,
    // The JSON pointers that the body does not hold.
    #[serde(default)]
    absent: Vec<String>,
    // The values that the body does not hold at these JSON pointers, such as
    // a read-only value that the request sent.
    #[serde(default)]
    unequal: std::collections::BTreeMap<String, serde_json::Value>,
    // The headers that the answer does not hold.
    #[serde(default)]
    absent_headers: Vec<String>,
}

// Reads the cases of every file of the corpus.
fn cases() -> Result<Vec<Case>, Box<dyn std::error::Error>> {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(CASES);
    let mut files: Vec<_> = std::fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    let mut cases = Vec::new();
    for file in files {
        let mut read: Vec<Case> = serde_json::from_str(&std::fs::read_to_string(file)?)?;
        cases.append(&mut read);
    }
    Ok(cases)
}

// The answer of the service to a request.
struct Answer {
    status: u16,
    headers: scim2_rfc::http::HeaderMap,
    body: serde_json::Value,
}

async fn send(
    server: &Server,
    request: &CaseRequest,
) -> Result<Answer, Box<dyn std::error::Error>> {
    let mut builder = scim2_rfc::http::Request::builder()
        .method(request.method.as_str())
        .uri(request.path.as_str());
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    let request = match &request.body {
        Some(body) => builder
            .header("content-type", "application/scim+json")
            .body(Bytes::from(body.to_string()))?,
        None => builder.body(Bytes::new())?,
    };
    let response = server.send(request).await?;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let bytes = response.into_body();
    let body = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    };
    Ok(Answer {
        status,
        headers,
        body,
    })
}

// Returns why `actual` does not hold the members of `expected`, if it
// does not.
fn mismatch(expected: &serde_json::Value, actual: &serde_json::Value, at: &str) -> Option<String> {
    use serde_json::Value;
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            expected.iter().find_map(|(key, value)| {
                let at = format!("{at}/{key}");
                match actual.get(key) {
                    Some(actual) => mismatch(value, actual, &at),
                    None => Some(format!("{at} is missing")),
                }
            })
        }
        (Value::Array(expected), Value::Array(actual)) if expected.len() == actual.len() => {
            expected
                .iter()
                .zip(actual)
                .enumerate()
                .find_map(|(index, (expected, actual))| {
                    mismatch(expected, actual, &format!("{at}/{index}"))
                })
        }
        (expected, actual) if expected == actual => None,
        (expected, actual) => Some(format!("{at} is {actual}, not {expected}")),
    }
}

// Returns why an answer is not the expected one, if it is not.
fn judge(expected: &Expected, answer: &Answer) -> Option<String> {
    if answer.status != expected.status {
        return Some(format!(
            "status {}, not {}: {}",
            answer.status, expected.status, answer.body
        ));
    }
    for (name, value) in &expected.headers {
        let actual = answer
            .headers
            .get(name.as_str())
            .and_then(|value| value.to_str().ok());
        if actual != Some(value.as_str()) {
            return Some(format!("header {name} is {actual:?}, not {value:?}"));
        }
    }
    if let Some(body) = &expected.body {
        if let Some(reason) = mismatch(body, &answer.body, "") {
            return Some(reason);
        }
    }
    if let Some(pointer) = expected
        .unequal
        .iter()
        .find(|(pointer, value)| answer.body.pointer(pointer) == Some(value))
        .map(|(pointer, _)| pointer)
    {
        return Some(format!("{pointer} keeps the value of the request"));
    }
    if let Some(name) = expected
        .absent_headers
        .iter()
        .find(|name| answer.headers.contains_key(name.as_str()))
    {
        return Some(format!("header {name} is present"));
    }
    expected
        .absent
        .iter()
        .find(|pointer| answer.body.pointer(pointer).is_some())
        .map(|pointer| format!("{pointer} is present"))
}

// Returns the cases whose answer through `transport` is not the expected
// one, with the reason.
// The stores of the cases without a store of their own.
#[derive(Clone, Copy)]
enum Stores {
    // The stores in memory of the tests.
    Memory,
    // The stores of the SQLite example.
    Sqlite,
}

async fn failures_through(
    transport: Transport,
    stores: Stores,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut failures = Vec::new();
    for case in cases()? {
        let server = match (case.store.as_deref(), stores) {
            (None, Stores::Memory) => {
                let service = ScimService::new(Users::default(), Groups::default(), BASE_URL);
                transport.serve(service).await
            }
            (None, Stores::Sqlite) => {
                let pool = open_in_memory().await?;
                let service = ScimService::new(
                    SqliteUsers::new(pool.clone()),
                    SqliteGroups::new(pool),
                    BASE_URL,
                );
                transport.serve(service).await
            }
            // A case with a store of its own runs once.
            (Some(_), Stores::Sqlite) => continue,
            (Some("spaced-ids"), Stores::Memory) => {
                let service =
                    ScimService::new(SpacedIdUsers::default(), Groups::default(), BASE_URL);
                transport.serve(service).await
            }
            (Some("failing"), Stores::Memory) => {
                let service = ScimService::new(FailingUsers, Groups::default(), BASE_URL);
                transport.serve(service).await
            }
            (Some(other), Stores::Memory) => {
                return Err(format!("{}: unknown store {other}", case.id).into());
            }
        };
        for given in &case.given {
            let answer = send(&server, given).await?;
            assert!(
                answer.status < 400,
                "{} through {}: a given request failed: {}",
                case.id,
                server.name(),
                answer.body
            );
        }
        let (Some(request), Some(expected)) = (&case.request, &case.expected) else {
            continue;
        };
        let answer = send(&server, request).await?;
        if let Some(reason) = judge(expected, &answer) {
            failures.push(format!("{} through {}: {reason}", case.id, server.name()));
        }
        // A deviation answers something else than the letter of the RFCs.
        if let Some(letter) = &case.letter {
            if judge(letter, &answer).is_none() {
                failures.push(format!(
                    "{} through {}: gives the answer of the letter",
                    case.id,
                    server.name()
                ));
            }
        }
    }
    Ok(failures)
}

#[tokio::test]
async fn gives_the_expected_answer_to_every_case() -> Result<(), Box<dyn std::error::Error>> {
    let mut failures = Vec::new();
    for transport in [Transport::Direct, Transport::Axum, Transport::Warp] {
        failures.append(&mut failures_through(transport, Stores::Memory).await?);
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[tokio::test]
async fn gives_the_expected_answer_to_every_case_with_the_sqlite_stores()
-> Result<(), Box<dyn std::error::Error>> {
    let mut failures = Vec::new();
    for transport in [Transport::Direct, Transport::Axum, Transport::Warp] {
        failures.append(&mut failures_through(transport, Stores::Sqlite).await?);
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

// actix-web runs its services on its own runtime.
#[actix_web::test]
async fn gives_the_expected_answer_to_every_case_through_actix_web()
-> Result<(), Box<dyn std::error::Error>> {
    let mut failures = failures_through(Transport::ActixWeb, Stores::Memory).await?;
    failures.append(&mut failures_through(Transport::ActixWeb, Stores::Sqlite).await?);

    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

// Returns whether a text cites a section of an RFC, such as
// "RFC 7643 §2.3.2".
fn cites_an_rfc_section(text: &str) -> bool {
    text.match_indices("RFC ").any(|(start, _)| {
        let rest = text.get(start + 4..).unwrap_or_default();
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        digits == 4
            && rest
                .get(digits..)
                .and_then(|rest| rest.strip_prefix(" §"))
                .is_some_and(|section| section.starts_with(|c: char| c.is_ascii_digit()))
    })
}

#[test]
fn finds_the_rfc_section_that_a_text_cites() {
    assert!(cites_an_rfc_section(
        "a boolean (RFC 7643 §2.3.2) is a literal"
    ));
    for text in [
        "RFC 7643",
        "RFC 7643 says so",
        "RFC 764 §2",
        "§2.3.2",
        "RFC 7643 §x",
    ] {
        assert!(!cites_an_rfc_section(text), "{text}");
    }
}

// Returns the names of the functions of the Rust sources of the crate.
fn function_names() -> Result<HashSet<String>, Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut names = HashSet::new();
    let mut directories = vec![root.join("src"), root.join("tests")];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                for line in std::fs::read_to_string(&path)?.lines() {
                    let Some((_, rest)) = line.split_once("fn ") else {
                        continue;
                    };
                    let name: String = rest
                        .chars()
                        .take_while(|character| character.is_alphanumeric() || *character == '_')
                        .collect();
                    names.insert(name);
                }
            }
        }
    }
    Ok(names)
}

#[test]
fn links_the_cases_and_the_requirements_both_ways() -> Result<(), Box<dyn std::error::Error>> {
    let requirements = requirements()?;
    let cases = cases()?;
    let functions = function_names()?;

    let mut case_ids = HashSet::new();
    for case in &cases {
        assert!(
            case_ids.insert(case.id.as_str()),
            "{} is not unique",
            case.id
        );
        match case.conformance {
            CaseConformance::Letter => assert!(case.letter.is_none(), "{}", case.id),
            // Only a choice can cite Rust tests in place of a request.
            CaseConformance::Choice => {
                assert!(
                    case.reason.is_some() && case.letter.is_none(),
                    "{}: a choice has a reason",
                    case.id
                );
            }
            CaseConformance::Deviation => assert!(
                case.reason.is_some() && case.letter.is_some(),
                "{}: a deviation has a reason and the answer of the letter",
                case.id
            ),
        }
        let replayed = case.request.is_some() && case.expected.is_some();
        assert!(
            replayed && case.tests.is_empty()
                || case.conformance == CaseConformance::Choice
                    && case.request.is_none()
                    && case.expected.is_none()
                    && !case.tests.is_empty(),
            "{}: a case has a request and its answer, or is a choice that cites tests",
            case.id
        );
        for test in &case.tests {
            let name = test.rsplit("::").next().unwrap_or(test);
            assert!(functions.contains(name), "{}: no test {test}", case.id);
        }
        // A deviation from a rule that the RFCs write without a normative
        // keyword has no requirement to cite: its reason cites the section.
        let cites_a_section = case.conformance == CaseConformance::Deviation
            && case.reason.as_deref().is_some_and(cites_an_rfc_section);
        assert!(
            !case.requirements.is_empty()
                || case.conformance == CaseConformance::Choice
                || cites_a_section,
            "{}: only a choice, or a deviation whose reason cites an RFC section, can cite no requirement",
            case.id
        );
        for id in &case.requirements {
            let requirement = requirements
                .iter()
                .find(|requirement| &requirement.id == id);
            assert!(
                requirement.is_some_and(|requirement| requirement.cases.contains(&case.id)),
                "{}: the requirement {id} does not cite it back",
                case.id
            );
        }
    }
    for requirement in &requirements {
        for id in &requirement.cases {
            let case = cases.iter().find(|case| &case.id == id);
            assert!(
                case.is_some_and(|case| case.requirements.contains(&requirement.id)),
                "{}: the case {id} does not cite it back",
                requirement.id
            );
        }
        for test in &requirement.tests {
            let name = test.rsplit("::").next().unwrap_or(test);
            assert!(
                functions.contains(name),
                "{}: no test {test}",
                requirement.id
            );
        }
        if requirement.conformance == Some(Conformance::Deviation) {
            let shown = cases.iter().any(|case| {
                case.conformance == CaseConformance::Deviation
                    && case.requirements.contains(&requirement.id)
            });
            assert!(
                shown,
                "{}: a deviation has a deviation case",
                requirement.id
            );
        }
    }
    Ok(())
}

const REPORT: &str = "tests/fixtures/conformance/REPORT.md";

// Returns the first two levels of a section number, such as "3.5" for
// "3.5.2.1": the rows of the report.
fn section_group(section: &str) -> String {
    section.split('.').take(2).collect::<Vec<_>>().join(".")
}

// Returns the conformance report that the inventory and the cases give.
fn report(requirements: &[Requirement], cases: &[Case]) -> String {
    use std::fmt::Write;

    let mut text = String::new();
    let _ = writeln!(
        text,
        "# Conformance report\n\n\
         Generated by `tests/api/conformance.rs` from `requirements.json` and the\n\
         cases. Do not edit it: run\n\
         `SCIM2_UPDATE_REPORT=1 cargo test --test api conformance` instead.\n"
    );
    let columns = [
        "strict",
        "deviation",
        "out-of-scope",
        "client",
        "application",
        "specification",
        "example",
        "todo",
    ];
    let kind = |requirement: &Requirement| match (requirement.status, requirement.conformance) {
        (Status::Covered, Some(Conformance::Deviation)) => "deviation",
        (Status::Covered, _) => "strict",
        (Status::OutOfScope, _) => "out-of-scope",
        (Status::Client, _) => "client",
        (Status::Application, _) => "application",
        (Status::Specification, _) => "specification",
        (Status::Example, _) => "example",
        (Status::Todo, _) => "todo",
    };
    let _ = writeln!(text, "## Requirements by section\n");
    let _ = writeln!(text, "| RFC | Section | {} | total |", columns.join(" | "));
    let _ = writeln!(text, "|---|---|{}---|", "---|".repeat(columns.len()));
    let mut groups: Vec<(u32, String)> = Vec::new();
    for requirement in requirements {
        let top = section_group(&requirement.section);
        if !groups.contains(&(requirement.rfc, top.clone())) {
            groups.push((requirement.rfc, top));
        }
    }
    for (rfc, top) in groups {
        let in_group: Vec<&Requirement> = requirements
            .iter()
            .filter(|requirement| {
                requirement.rfc == rfc && section_group(&requirement.section) == top
            })
            .collect();
        let counts: Vec<String> = columns
            .iter()
            .map(|column| {
                in_group
                    .iter()
                    .filter(|requirement| kind(requirement) == *column)
                    .count()
                    .to_string()
            })
            .collect();
        let _ = writeln!(
            text,
            "| {rfc} | {top} | {} | {} |",
            counts.join(" | "),
            in_group.len()
        );
    }
    let _ = writeln!(text, "\n## Deviations\n");
    for requirement in requirements
        .iter()
        .filter(|requirement| kind(requirement) == "deviation")
    {
        let _ = writeln!(
            text,
            "### {} (RFC {} §{}, {})\n\n> {}\n\n{}\n",
            requirement.id,
            requirement.rfc,
            requirement.section,
            requirement.keywords.join(", "),
            requirement.text,
            requirement.reason.as_deref().unwrap_or_default()
        );
        for case in cases.iter().filter(|case| {
            case.conformance == CaseConformance::Deviation
                && case.requirements.contains(&requirement.id)
        }) {
            let letter = case.letter.as_ref().map_or(0, |letter| letter.status);
            let status = case.expected.as_ref().map_or(0, |expected| expected.status);
            let _ = writeln!(
                text,
                "- `{}`: the crate answers {status}; the letter answers {letter}.",
                case.id
            );
        }
        let _ = writeln!(text);
    }
    // The deviations from a rule that the RFCs write without a normative
    // keyword, which cite their section in their reason.
    for case in cases.iter().filter(|case| {
        case.conformance == CaseConformance::Deviation && case.requirements.is_empty()
    }) {
        let letter = case.letter.as_ref().map_or(0, |letter| letter.status);
        let status = case.expected.as_ref().map_or(0, |expected| expected.status);
        let _ = writeln!(
            text,
            "### {}\n\n{}\n\n- the crate answers {status}; the letter answers {letter}.\n",
            case.id,
            case.reason.as_deref().unwrap_or_default()
        );
    }
    let _ = writeln!(text, "## Choices\n");
    for case in cases
        .iter()
        .filter(|case| case.conformance == CaseConformance::Choice)
    {
        let _ = writeln!(
            text,
            "- `{}`: {}",
            case.id,
            case.reason.as_deref().unwrap_or_default()
        );
    }
    text
}

#[test]
fn writes_the_report_that_the_fixtures_give() -> Result<(), Box<dyn std::error::Error>> {
    let generated = report(&requirements()?, &cases()?);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(REPORT);

    if std::env::var_os("SCIM2_UPDATE_REPORT").is_some() {
        std::fs::write(&path, &generated)?;
    }
    let committed = std::fs::read_to_string(&path)?;

    assert!(
        committed == generated,
        "{REPORT} is out of date: run SCIM2_UPDATE_REPORT=1 cargo test --test api conformance"
    );
    Ok(())
}

// Returns the comment blocks of the Rust sources of the crate, each as one
// text, with the file that holds it.
fn comment_blocks() -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut blocks = Vec::new();
    let mut directories = vec![root];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() {
                directories.push(path);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let mut block = String::new();
            for line in std::fs::read_to_string(&path)?.lines() {
                match line.trim_start().strip_prefix("//") {
                    Some(comment) => {
                        block.push(' ');
                        block.push_str(comment.trim());
                    }
                    None if !block.is_empty() => {
                        blocks.push((path.display().to_string(), std::mem::take(&mut block)));
                    }
                    None => {}
                }
            }
        }
    }
    Ok(blocks)
}

#[test]
fn links_the_code_and_its_departures_from_the_letter() -> Result<(), Box<dyn std::error::Error>> {
    let cases = cases()?;
    let blocks = comment_blocks()?;
    let cited = |block: &str| -> Vec<String> {
        block
            .split("conformance: ")
            .skip(1)
            .map(|rest| {
                rest.chars()
                    .take_while(|character| character.is_alphanumeric() || *character == '-')
                    .collect()
            })
            .collect()
    };

    for (file, block) in &blocks {
        if !block.contains("Not in RFC") {
            continue;
        }
        let ids = cited(block);
        assert!(
            !ids.is_empty(),
            "{file}: a \"Not in RFC\" comment cites its case: {block}"
        );
        for id in ids {
            let case = cases.iter().find(|case| case.id == id);
            assert!(
                case.is_some_and(|case| case.conformance != CaseConformance::Letter),
                "{file}: {id} is not a deviation or a choice case"
            );
        }
    }
    for case in cases
        .iter()
        .filter(|case| case.conformance == CaseConformance::Deviation)
    {
        let shown = blocks
            .iter()
            .any(|(_, block)| block.contains("Not in RFC") && cited(block).contains(&case.id));
        assert!(
            shown,
            "{}: no \"Not in RFC\" comment of the code cites it",
            case.id
        );
    }
    Ok(())
}
