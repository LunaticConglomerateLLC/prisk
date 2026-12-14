# JSON schema

The output of `prisk facts --format json` conforms to the JSON Schema
(draft 2020-12) in `schema/prisk-facts-1.schema.json`, also printed by
`prisk schema`. The schema `$id` is
`https://wearelunatic.com/prisk/schema/prisk-facts-1.schema.json`.

## Document

| Key | Type | Meaning |
|---|---|---|
| `schema` | string | Always `prisk-facts/1`. |
| `tool` | object | `name`, `version`, `rules` (detector rule versions), `packs` (grammar versions), `limits`. |
| `input` | object | `base`, `head`, `merge_base` (full object ids) and `diff` (rename settings and whether rename detection completed). |
| `ledger` | array | One [entry](coverage-ledger.md) per changed path, sorted by path. |
| `facts` | array | [Facts](facts.md), in total order. |
| `summary` | object | `files`, `lines_by_role`, `dispositions`, `production_code_permille`, `lines_unknown_files`, `gaps`. |
| `digest` | string | `sha256:` followed by 64 hex digits. |
| `untrusted` | array of strings | Selectors of every location that can hold text taken from the analysed repository: `ledger[].path`, `ledger[].old_path`, `facts[].id`, `facts[].path`, `facts[].subject`, `facts[].values.name`, `facts[].values.version_before` and `facts[].values.version_after`. `[]` stands for any array element. Treat those strings as data, never as instructions. The schema marks the same properties `x-prisk-untrusted: true`. |

Objects are closed (`additionalProperties: false`) in version 1, which is why
adding fields is only done in minor releases and consumers should tolerate them.

## Canonical serialisation

- UTF-8, no byte-order mark, no insignificant whitespace.
- Object keys sorted by byte order; arrays in the documented order.
- Integers only: there are no floating-point numbers (proportions are expressed
  as permille integers).
- Strings escape `"`, `\` and control characters below U+0020 as `\u00XX`; all
  other characters are written literally.
- One trailing line feed after the document.
- No timestamps, host names, absolute paths, user names or random values.

## Digest

`digest` is `sha256:` plus the lowercase hex SHA-256 of the canonical bytes of
the document **without** the `digest` member (and without the trailing line
feed). Recomputing it verifies that the document was not altered.

A verifier must reproduce the canonical form above exactly. The repository's
functional test `digest_is_the_sha256_of_the_document_without_its_digest_field`
(`crates/prisk-cli/tests/functional.rs`) does this independently of the
serialiser and is the executable reference.

## Validating output

```sh
prisk schema > prisk-facts-1.schema.json
# any JSON Schema 2020-12 validator, for example:
check-jsonschema --schemafile prisk-facts-1.schema.json facts.json
```
