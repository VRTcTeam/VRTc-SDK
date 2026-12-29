use vrtc_manifest::parse_and_verify;

const CSV: &[u8] = b"Address Block,Name,Destination,Globally Reachable,Forwardable,Reserved-by-Protocol\n192.0.0.0/24,Example,False,False,False,False\n";
const DIGEST: &str = "9a7ec236aa517f43e4bb555f7f2c8139055df3abdbc77cdf3d69e375426bd632";

#[test]
fn rejects_duplicate_member_inside_unknown_nested_object() {
    let input = format!(
        r#"{{"registry":"ipv4","schema_version":1,"sha256":"{DIGEST}","size_bytes":128,"metadata":{{"source":"a","source":"b"}}}}"#
    );
    let error = parse_and_verify(input.as_bytes(), "ipv4", CSV).unwrap_err();
    assert!(error.contains("duplicate JSON object member"), "{error}");
}

#[test]
fn rejects_duplicate_members_with_equivalent_escaped_names() {
    let input = format!(
        r#"{{"registry":"ipv4","\u0072egistry":"ipv4","schema_version":1,"sha256":"{DIGEST}","size_bytes":128}}"#
    );
    let error = parse_and_verify(input.as_bytes(), "ipv4", CSV).unwrap_err();
    assert!(error.contains("duplicate JSON object member"), "{error}");
}

#[test]
fn rejects_trailing_non_json_data() {
    let fixture = include_bytes!("../../../tests/fixtures/registry-manifests/v1/ipv4.json");
    let mut input = fixture.to_vec();
    input.extend_from_slice(b"{}");
    assert!(parse_and_verify(&input, "ipv4", CSV).is_err());
}
