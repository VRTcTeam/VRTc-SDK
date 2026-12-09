# M41 — Registry CSV Record Integrity

**Status:** Implemented; CI verification required before merge  
**Area:** Offline IANA registry audit input validation  
**Parent:** M40 IANA Registry Drift Audit

## Objective

Prevent malformed CSV rows from being silently omitted or partially compared. A drift report is only meaningful when each non-empty record has the same number of cells as the header and includes an Address Block.

## Behavior

The offline audit tool:

- Rejects rows containing surplus cells.
- Rejects short rows with missing cells.
- Rejects non-empty rows with an empty Address Block.
- Ignores fully blank records.
- Rejects header-only or otherwise empty snapshots so a truncated export cannot be reported as every prefix having been removed.
- Uses strict CSV parsing so malformed quoting is reported.
- Uses the CSV reader's physical line counter in diagnostics.
- Preserves valid empty policy-field values; an empty field is distinct from a missing CSV cell.
- Keeps prefix syntax, canonicalization, duplicate detection, and IPv4/IPv6 family checks from M40.

The parser does not fetch registry data and does not alter the Rust Network Engine or runtime policy.

## Verification

The regression suite covers extra cells, missing cells, non-empty rows without an Address Block, blank records, malformed quoting, and the existing M40 comparison and prefix-validation cases. CI runs the suite with python3 -m unittest discover -s scripts/tests -v.

## Security and operational boundaries

- Snapshot comparison remains offline.
- No registry change is applied automatically.
- CSV validation is input-integrity checking, not a policy decision.
- Empty values in registry policy columns remain representable because blank registry fields may be meaningful; only absent cells are rejected.
