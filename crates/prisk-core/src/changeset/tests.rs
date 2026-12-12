use super::{encode_path, is_binary, EncodedPath};

#[test]
fn valid_utf8_paths_are_kept_verbatim() {
    assert_eq!(
        encode_path(b"src/a b/\xc3\xa9.rs"),
        EncodedPath {
            text: "src/a b/é.rs".into(),
            escaped: false
        }
    );
    assert_eq!(
        encode_path(b"back\\slash"),
        EncodedPath {
            text: "back\\slash".into(),
            escaped: false
        }
    );
}

#[test]
fn invalid_utf8_paths_are_escaped_byte_wise() {
    assert_eq!(
        encode_path(b"a/\xff\xfe.txt"),
        EncodedPath {
            text: "a/\\xff\\xfe.txt".into(),
            escaped: true
        }
    );
}

#[test]
fn escaping_doubles_literal_backslashes_so_it_is_reversible() {
    assert_eq!(
        encode_path(b"a\\b\xff"),
        EncodedPath {
            text: "a\\\\b\\xff".into(),
            escaped: true
        }
    );
}

#[test]
fn truncated_multibyte_sequence_is_escaped() {
    assert_eq!(
        encode_path(b"x\xe2\x82"),
        EncodedPath {
            text: "x\\xe2\\x82".into(),
            escaped: true
        }
    );
}

#[test]
fn binary_means_nul_in_the_first_8000_bytes() {
    assert!(!is_binary(b""));
    assert!(!is_binary(b"plain text\n"));
    assert!(is_binary(b"abc\0def"));
    let mut late = vec![b'a'; 8000];
    late.push(0);
    assert!(!is_binary(&late));
    let mut edge = vec![b'a'; 7999];
    edge.push(0);
    assert!(is_binary(&edge));
}
