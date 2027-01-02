#![forbid(unsafe_code)]

//! The FHIR content contract — a technology of `xmip-core-contract`.
//!
//! Two claims, decided 2026-09-07 (ADR-0042): **well-formedness is a given**
//! and **conformance is a given once a contract is named**.
//!
//! Well-formed here is a *FHIR JSON resource*: a JSON object with a
//! `resourceType` string, an `id` that is a FHIR id when present, and, for a
//! `Bundle`, an `entry` array whose every entry carries a `resource` that is
//! itself well-formed. Conformance is the resource type: a Location that names
//! this contract with `Patient` bound has every resource held to that type, and
//! `Patient:R4` holds `meta.profile` or the bound release's structure
//! definition base. Every FHIR release is a version of this one technology and
//! lives here; the XML form arrives when the `xml-schema` contract is bound
//! with the FHIR schemas, not as a second technology.
//!
//! Profiles, the `StructureDefinition`s a national base or an implementation
//! guide adds, are the next layer here, bound the way a schema is.
//!
//! **Built with its `declaration` feature alone** the crate is
//! [`declaration`].

#[cfg(feature = "declaration")]
pub mod declaration;

#[cfg(feature = "default")]
use std::borrow::Cow;

#[cfg(feature = "default")]
use contract::place::Place;
#[cfg(feature = "default")]
use contract::{
    Contract, ContractDescriptor, ContractError, ContractFactory, ContractId, ValidationIssue,
    ValidationResult,
};
#[cfg(feature = "default")]
use serde_json::Value;
#[cfg(feature = "default")]
use stream::BaseStream;
#[cfg(feature = "default")]
use xcore::settings::Settings;

/// The bound resource type, with the release when named: `Patient`,
/// `Patient:R4`, `Bundle:R5`.
#[cfg(feature = "default")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceType {
    pub name: String,
    pub release: Option<String>,
}

#[cfg(feature = "default")]
impl ResourceType {
    /// `Patient` or `Patient:R4`.
    ///
    /// # Errors
    /// An empty type, or a release that is not `R4`, `R4B` or `R5`.
    pub fn parse(reference: &str) -> Result<Self, ContractError> {
        let (name, release) = reference
            .split_once(':')
            .map_or((reference, None), |(n, r)| {
                (n, Some(r.trim().to_ascii_uppercase()))
            });
        let name = name.trim();
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(ContractError::new(format!(
                "{reference:?} is not a resource type"
            )));
        }
        if let Some(release) = &release
            && !matches!(release.as_str(), "R4" | "R4B" | "R5")
        {
            return Err(ContractError::new(format!(
                "{release} is not a FHIR release this contract knows"
            )));
        }
        Ok(Self {
            name: name.to_string(),
            release,
        })
    }

    /// `TYPE:RELEASE`, or the type alone, borrowed when it is alone.
    fn reference(&self) -> Cow<'_, str> {
        match &self.release {
            Some(release) => Cow::Owned(format!("{}:{release}", self.name)),
            None => Cow::Borrowed(&self.name),
        }
    }
}

/// The FHIR contract, bare or bound to a resource type.
#[cfg(feature = "default")]
#[derive(Debug)]
pub struct Fhir {
    descriptor: ContractDescriptor,
    resource_type: Option<ResourceType>,
}

#[cfg(feature = "default")]
impl Fhir {
    /// Any well-formed resource.
    #[must_use]
    pub fn new() -> Self {
        Self {
            descriptor: descriptor("fhir".to_string()),
            resource_type: None,
        }
    }

    /// A well-formed resource of `resource_type`.
    #[must_use]
    pub fn of(resource_type: ResourceType) -> Self {
        Self {
            descriptor: descriptor(format!("fhir:{}", resource_type.reference())),
            resource_type: Some(resource_type),
        }
    }
}

#[cfg(feature = "default")]
impl Default for Fhir {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "default")]
fn descriptor(id: String) -> ContractDescriptor {
    ContractDescriptor {
        id: ContractId(id),
        version: "1".to_string(),
        representation: codec::mime::FHIR_JSON.to_string(),
    }
}

/// A FHIR id: up to 64 characters of letters, digits, `-` and `.`.
#[cfg(feature = "default")]
fn is_id(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

/// Well-formedness of one resource, recursing into a Bundle's entries. Each
/// issue is placed by its JSON Pointer, spelled only when it is raised.
#[cfg(feature = "default")]
fn check_resource(value: &Value, place: &Place<'_>, out: &mut Vec<ValidationIssue>) {
    let Value::Object(members) = value else {
        out.push(ValidationIssue::at(
            "malformed",
            "a resource is a JSON object",
            place.pointer(),
        ));
        return;
    };
    let Some(kind) = members.get("resourceType").and_then(Value::as_str) else {
        out.push(ValidationIssue::at(
            "malformed",
            "no resourceType",
            place.field("resourceType").pointer(),
        ));
        return;
    };
    if let Some(id) = members.get("id")
        && !id.as_str().is_some_and(is_id)
    {
        out.push(ValidationIssue::at(
            "malformed",
            "id is not a FHIR id",
            place.field("id").pointer(),
        ));
    }
    if kind == "Bundle" {
        let entry = place.field("entry");
        match members.get("entry") {
            None => {}
            Some(Value::Array(entries)) => {
                for (index, item) in entries.iter().enumerate() {
                    let at = entry.index(index);
                    let resource = at.field("resource");
                    match item.get("resource") {
                        Some(inner) => check_resource(inner, &resource, out),
                        None => out.push(ValidationIssue::at(
                            "malformed",
                            "an entry without a resource",
                            resource.pointer(),
                        )),
                    }
                }
            }
            Some(_) => out.push(ValidationIssue::at(
                "malformed",
                "entry is not an array",
                entry.pointer(),
            )),
        }
    }
}

/// The release a resource declares through `meta.profile`, if it names the
/// HL7 base structure definition: `.../R4/...` says nothing, but a base URL
/// `http://hl7.org/fhir/StructureDefinition/Patient` carries no release, so
/// only `fhirVersion` in a `CapabilityStatement` or a profile with `|4.0.1`
/// style version can say. This reads the latter; a major version that is
/// no release it knows is answered as the profile writes it.
#[cfg(feature = "default")]
fn declared_release(value: &Value) -> Option<&str> {
    let profiles = value.pointer("/meta/profile")?.as_array()?;
    profiles
        .iter()
        .filter_map(Value::as_str)
        .find_map(|profile| {
            let (_, version) = profile.rsplit_once('|')?;
            Some(match version.split('.').next()? {
                "4" if version.starts_with("4.3") => "R4B",
                "4" => "R4",
                "5" => "R5",
                other => other,
            })
        })
}

#[cfg(feature = "default")]
impl Contract for Fhir {
    fn descriptor(&self) -> &ContractDescriptor {
        &self.descriptor
    }

    fn identify(&self, stream: &BaseStream) -> Result<bool, ContractError> {
        if stream.media_type().is_some_and(|m| {
            contract::media::essence(m).eq_ignore_ascii_case(codec::mime::FHIR_JSON)
        }) {
            return Ok(true);
        }
        Ok(contract::text(stream)?.is_ok_and(|t| t.contains("\"resourceType\"")))
    }

    fn validate(&self, stream: &BaseStream) -> Result<ValidationResult, ContractError> {
        let value = match contract::document::json(stream.load()?) {
            Ok(value) => stream.is_form(value),
            Err(error) => {
                return Ok(ValidationResult::of(vec![ValidationIssue::at(
                    "malformed",
                    format!("not valid JSON: {error}"),
                    format!("line {} column {}", error.line(), error.column()),
                )]));
            }
        };
        let mut issues = Vec::new();
        check_resource(&value, &Place::Root, &mut issues);
        if let (Some(wanted), true) = (&self.resource_type, issues.is_empty()) {
            let actual = value
                .get("resourceType")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if actual != wanted.name {
                issues.push(ValidationIssue::at(
                    "resource-type",
                    format!("is {actual}, the contract is {}", wanted.name),
                    "/resourceType",
                ));
            }
            if let (Some(release), Some(declared)) = (&wanted.release, declared_release(&value))
                && declared != release
            {
                issues.push(ValidationIssue::at(
                    "release",
                    format!("declares {declared} through meta.profile, the contract is {release}"),
                    "/meta/profile",
                ));
            }
        }
        Ok(ValidationResult::of(issues))
    }
}

/// Loads the contract a Location names: an empty reference is the bare
/// contract, anything else a resource type, `Patient` or `Patient:R4`.
#[cfg(feature = "default")]
#[derive(Debug)]
pub struct FhirFactory;

#[cfg(feature = "default")]
impl ContractFactory for FhirFactory {
    fn technology(&self) -> &'static str {
        declaration::NAME
    }

    fn settings(&self) -> &'static Settings {
        declaration::SETTINGS
    }

    fn load(&self, reference: &str) -> Result<Box<dyn Contract>, ContractError> {
        if reference.trim().is_empty() {
            return Ok(Box::new(Fhir::new()));
        }
        Ok(Box::new(Fhir::of(ResourceType::parse(reference)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::fixture::stream_as;
    use stream::XmipStream;

    fn stream(text: &str) -> XmipStream {
        stream_as(text, Some(codec::mime::FHIR_JSON))
    }

    const PATIENT: &str = concat!(
        r#"{"resourceType":"Patient","id":"p-1","name":[{"family":"Doe"}],"#,
        r#""meta":{"profile":["http://hl7.org/fhir/StructureDefinition/Patient|4.0.1"]}}"#
    );

    const JUDGED: &str = "a Stream in memory should be judged";
    const LOOKED: &str = "a Stream in memory should be looked at";
    const TYPED: &str = "the resource type should read";

    #[test]
    fn what_was_parsed_to_judge_is_what_a_path_reads() {
        let patient = stream(PATIENT);
        let _kept = patient.keep_forms();
        assert!(Fhir::new().validate(&patient).expect(JUDGED).valid);
        let read = patient.form(|_| Err::<Value, _>("parsed again"));
        assert_eq!(read.expect("the value judged")["id"], "p-1");
    }

    #[test]
    fn a_resource_holds_bare_and_a_bundle_is_checked_through() {
        let fhir = Fhir::new();
        assert!(fhir.validate(&stream(PATIENT)).expect(JUDGED).valid);
        let bundle = format!(
            concat!(
                r#"{{"resourceType":"Bundle","type":"collection","entry":[{{"resource":{}}},"#,
                r#"{{"resource":{{"name":"no type"}}}}]}}"#
            ),
            PATIENT
        );
        let held = fhir.validate(&stream(&bundle)).expect(JUDGED);
        assert_eq!(
            held.issues[0].path.as_deref(),
            Some("/entry/1/resource/resourceType")
        );
        let bad_id = r#"{"resourceType":"Patient","id":"has space"}"#;
        let held = fhir.validate(&stream(bad_id)).expect(JUDGED);
        assert_eq!(held.issues[0].path.as_deref(), Some("/id"));
    }

    #[test]
    fn a_bound_type_and_release_hold_and_name_the_departure() {
        let patient = Fhir::of(ResourceType::parse("Patient:R4").expect(TYPED));
        assert_eq!(patient.descriptor().id.0, "fhir:Patient:R4");
        assert!(patient.validate(&stream(PATIENT)).expect(JUDGED).valid);
        let observation = Fhir::of(ResourceType::parse("Observation").expect(TYPED));
        let held = observation.validate(&stream(PATIENT)).expect(JUDGED);
        assert_eq!(held.issues[0].code, "resource-type");
        let r5 = Fhir::of(ResourceType::parse("Patient:r5").expect(TYPED));
        let held = r5.validate(&stream(PATIENT)).expect(JUDGED);
        assert_eq!(held.issues[0].code, "release");
        assert!(ResourceType::parse("Patient:R2").is_err());
        assert!(ResourceType::parse("").is_err());
    }

    #[test]
    fn identifies_by_media_type_or_resource_type_key() {
        let fhir = Fhir::new();
        assert!(fhir.identify(&stream(PATIENT)).expect(LOOKED));
        let plain = stream_as(PATIENT, None);
        assert!(fhir.identify(&plain).expect(LOOKED));
        let other = stream_as(r#"{"a":1}"#, None);
        assert!(!fhir.identify(&other).expect(LOOKED));
    }

    #[test]
    fn the_factory_reads_the_type_off_the_reference() {
        let factory = FhirFactory;
        assert_eq!(factory.technology(), "fhir");
        let bare = factory
            .load("")
            .expect("an empty reference should load the bare contract");
        assert_eq!(bare.descriptor().id.0, "fhir");
        let typed = factory
            .load("Bundle:R5")
            .expect("a resource type and release should bind");
        assert_eq!(typed.descriptor().id.0, "fhir:Bundle:R5");
        assert!(factory.load("Not a type").is_err());
    }

    #[test]
    fn fhir_declares_its_settings_and_reads_through_them() {
        use declaration::SETTINGS;
        use xcore::settings::{Applies, given};
        SETTINGS.assert_sound();
        assert!(FhirFactory.open(Applies::Both, &[]).is_ok(), "bare");
        let bound = FhirFactory
            .open(Applies::Receive, &[given("reference", "Patient:R4")])
            .expect("a reference setting should bind");
        assert!(bound.descriptor().id.0.contains("fhir:Patient"));
        let refused = FhirFactory
            .open(Applies::Send, &[given("unheard_of", "x")])
            .err()
            .expect("an unknown setting should be refused");
        assert!(
            refused.message.contains("unheard_of"),
            "{}",
            refused.message
        );
    }
}
