use keyglass_core::pack::Pack;

#[test]
fn bundled_packs_parse() {
    for (name, json) in [
        ("autocad", include_str!("../../../packs/autocad-default.json")),
        ("rhino", include_str!("../../../packs/rhino-default.json")),
        ("photoshop", include_str!("../../../packs/photoshop-default.json")),
    ] {
        let p = Pack::from_json(json).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(p.app, name);
        assert!(!p.bindings.is_empty());
    }
}
