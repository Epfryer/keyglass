use keyglass_core::{library, pack::{parse_any, AnyPack}};

#[test]
fn bundled_packs_load_into_function_libraries() {
    let packs = [
        ("autocad", include_str!("../../../packs/autocad-default.json")),
        ("rhino", include_str!("../../../packs/rhino-default.json")),
        ("photoshop", include_str!("../../../packs/photoshop-default.json")),
    ];
    for (app, json) in packs {
        let parsed = parse_any(json).unwrap_or_else(|error| panic!("{app}: {error}"));
        let facts = match parsed {
            AnyPack::V1(pack) => library::from_bindings(&pack.bindings, library::Origin::Pack),
            AnyPack::V2(pack) => pack.facts(library::Origin::Pack),
        };
        let functions = library::build(facts);
        assert!(functions.len() >= 20, "{app} has {} functions", functions.len());
        assert!(functions.iter().all(|function| !function.id.is_empty()));
    }
}
