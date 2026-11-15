# Bundled SARIF schema

`sarif-2.1.0.json` is the SARIF 2.1.0 JSON Schema (draft 07), copied from
[SchemaStore](https://json.schemastore.org/sarif-2.1.0.json) for **offline**
validation. It is not downloaded when PRisk runs. The copy's SHA-256 is
`c96eb2d311c37b0a38cbd18c52d79a68f778bbd2d831abed7412d9850740f785`.

SchemaStore distributes the schema under the Apache License, Version 2.0;
the license text is included in `LICENSE-APACHE-2.0` in this directory.
The engine validates the complete input against this schema. If validation
fails, individually valid results may still be imported, but an explicit
report gap preserves the incomplete coverage; unsupported constructs never
gain native authority.
