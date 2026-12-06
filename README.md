# xmip-core-contract-fhir

The FHIR (Fast Healthcare Interoperability Resources) content contract: a well-formed FHIR JSON (JavaScript Object Notation) resource always, Bundles checked through, of a bound resource type and release when a Location names one. Every FHIR release lives here; profiles are not read yet, and the XML (Extensible Markup Language) form is the xml-schema contract bound with the FHIR schemas. A technology of [xmip-core-contract](https://github.com/xmip-io/xmip-core-contract).

Each departure names where it is as a JSON Pointer (`/entry/1/resource/id`),
spelled only when one is raised.

## The declaration

`src/declaration.rs`: `SETTINGS`, `reference`, the resource type a resource
is, and `NAME`, `fhir`, the word a Validate step's `format` names it by
([Adding a contract](../doc/adding-a-contract.md#the-declaration)).

## Verification

The included workflow is manual-only and calls the versioned shared workflow at
`xmip-io/.github@v1`.
