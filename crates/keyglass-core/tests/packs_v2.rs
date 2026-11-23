use keyglass_core::{library, pack::{parse_any, AnyPack, PackError}};

const V2: &str = r#"{"schema":2,"id":"test","apps":["autocad"],"name":"Test","version":"1","author":"Test","functions":[{"command":"_SAVE","title":"Save","plain":"Keep your work","steps":["Press the keys"],"topics":["files"],"essential":true,"shortcuts":["Ctrl+S"],"aliases":["QSAVE"]}]}"#;

#[test]
fn schema_two_preserves_teaching_and_both_trigger_types() {
    let AnyPack::V2(pack) = parse_any(V2).unwrap() else { panic!("not schema 2") };
    let facts = pack.facts(library::Origin::User);
    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].id, "save");
    assert_eq!(facts[0].plain.as_deref(), Some("Keep your work"));
    assert_eq!(facts[0].steps, ["Press the keys"]);
    assert!(facts[0].essential);
    assert_eq!(facts[0].triggers.len(), 2);
    assert!(facts[0].triggers.iter().all(|t| t.origin == library::Origin::User));
}

#[test]
fn schema_two_rejects_unknown_top_level_and_function_fields() {
    assert!(parse_any(&V2.replacen("\"schema\":2", "\"unexpected\":true,\"schema\":2", 1)).is_err());
    assert!(parse_any(&V2.replacen("\"command\":", "\"unexpected\":true,\"command\":", 1)).is_err());
}

#[test]
fn pack_size_limit_accepts_boundary_and_rejects_one_extra_byte() {
    let mut json = V2.to_string();
    json.push_str(&" ".repeat(2 * 1024 * 1024 - json.len()));
    assert!(parse_any(&json).is_ok());
    json.push(' ');
    assert!(matches!(parse_any(&json), Err(PackError::TooLarge)));
}

#[test]
fn bundled_packs_load_into_function_libraries() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        // Data files that sit beside the packs: the app registry and the sourcing backlog.
        // Everything else in this directory must parse as a pack.
        if path.extension().and_then(|s| s.to_str()) != Some("json") { continue; }
        if matches!(path.file_name().and_then(|s| s.to_str()), Some("apps.json" | "targets.json")) { continue; }
        let json = std::fs::read_to_string(&path).unwrap();
        let parsed = parse_any(&json).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let facts = match parsed {
            AnyPack::V1(pack) => library::from_bindings(&pack.bindings, library::Origin::Pack),
            AnyPack::V2(pack) => pack.facts(library::Origin::Pack),
        };
        let functions = library::build(facts);
        assert!(functions.len() >= 20, "{} has {} functions", path.display(), functions.len());
        assert!(functions.iter().all(|function| !function.id.is_empty()));
        count += 1;
    }
    assert!(count >= 4, "the three showcase packs and Windows common pack must be covered");
}
