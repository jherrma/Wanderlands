//! The id rules of blocks and items (`AGENTS.md`, `## This repository`).

/// The namespace of the base game (`game-mechanics/BLOCKS.md`, Ids).
pub const BASE_NAMESPACE: &str = "wanderlands";

/// Whether `id` follows the id rules of `AGENTS.md` (`## This repository`,
/// Block and item ids).
pub fn is_valid_id(id: &str) -> bool {
    let part_ok = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    id.len() <= 64
        && match id.split_once(':') {
            Some((namespace, name)) => part_ok(namespace) && part_ok(name),
            None => false,
        }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn id_rules_accept_and_reject() {
        assert!(is_valid_id("wanderlands:grass_block"));
        assert!(is_valid_id("a:b"));
        assert!(is_valid_id("pack_2:x9"));
        for bad in [
            "",
            "dirt",
            ":dirt",
            "wanderlands:",
            "wanderlands::dirt",
            "a:b:c",
            "Wanderlands:dirt",
            "wanderlands:grass-block",
            "wanderlands:grass block",
            "wanderlands:dïrt",
        ] {
            assert!(!is_valid_id(bad), "{bad:?} breaks the id rules");
        }
        let longest = format!("a:{}", "b".repeat(62));
        assert!(is_valid_id(&longest), "64 characters is allowed");
        assert!(
            !is_valid_id(&format!("{longest}b")),
            "65 characters is too long"
        );
    }
}
