//! G11: the user's own shortcut files (AutoCAD CUIx, Photoshop .kys).
//! Fixtures are trimmed copies of real files (AutoCAD 2026 acad.cuix, Photoshop 2027
//! "Default Keyboard Shortcuts.kys"); user.kys is the default with three edits.
use keyglass_core::{
    apps::AppId,
    discover,
    pack::{Binding, BindingKind, Source},
    parsers::{acad_cuix, ps_kys},
    store,
};
use std::io::Write;
use std::path::{Path, PathBuf};

const ACCEL: &str = include_str!("fixtures/cuix/AcceleratorRoot.cui");
const MENU: &str = include_str!("fixtures/cuix/MenuGroup.cui");
const HEADER: &str = include_str!("fixtures/cuix/Header.cui");
const KYS_DEFAULT: &str = include_str!("fixtures/kys/default.kys");
const KYS_USER: &str = include_str!("fixtures/kys/user.kys");

/// Builds a .cuix (a ZIP of .cui XML parts, deflated like the real ones).
fn cuix(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in parts {
        w.start_file(*name, opts).unwrap();
        // Real parts start with a UTF-8 BOM.
        w.write_all(b"\xEF\xBB\xBF").unwrap();
        w.write_all(body.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn main_cuix() -> Vec<u8> {
    cuix(&[("AcceleratorRoot.cui", ACCEL), ("MenuGroup.cui", MENU), ("Header.cui", HEADER), ("[Content_Types].xml", "<Types/>")])
}

fn find<'a>(bs: &'a [Binding], trigger: &str) -> &'a Binding {
    bs.iter().find(|b| b.trigger == trigger).unwrap_or_else(|| panic!("no binding for {trigger}: {bs:?}"))
}

fn write(root: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn cuix_reads_accelerators_with_macro_names_and_commands() {
    let c = acad_cuix::parse(&main_cuix()).unwrap();
    assert_eq!(c.partials, vec!["custom.cuix", "acetmain.cuix"]);
    assert_eq!(c.bindings.len(), 6);
    assert!(c.bindings.iter().all(|b| b.kind == BindingKind::Shortcut && b.source == Source::User));

    let k = find(&c.bindings, "Ctrl+K");
    assert_eq!(k.command, "HYPERLINK"); // CLICommand wins
    assert_eq!(k.description.as_deref(), Some("Hyperlink")); // "Hyperlink..." without the dots
    assert_eq!(find(&c.bindings, "Ctrl+F2").command, "TEXTSCR"); // VirtualChar, ^P'_textscr
    assert_eq!(find(&c.bindings, "Ctrl+Shift+S").command, "SAVEAS"); // accKeys="SHIFT+CTRL"
    assert_eq!(find(&c.bindings, "Ctrl+S").command, "QSAVE");
    // ^O has no command name: fall back to the macro's name.
    assert_eq!(find(&c.bindings, "Ctrl+L").command, "Toggle Ortho");
    // A macro named after its own key ("CTRL+H") is not a useful description.
    let h = find(&c.bindings, "Ctrl+H");
    assert_eq!(h.command, "SETVAR");
    assert_ne!(h.description.as_deref(), Some("CTRL+H"));
}

#[test]
fn cuix_tolerates_missing_parts_and_rejects_garbage() {
    let partial = cuix(&[("MenuGroup.cui", MENU), ("Header.cui", "<CustSection/>")]);
    let c = acad_cuix::parse(&partial).unwrap();
    assert!(c.bindings.is_empty());
    assert!(c.partials.is_empty());
    assert!(acad_cuix::parse(b"PK\x03\x04 not really a zip").is_err());
    assert!(acad_cuix::parse(b"").is_err());
    // Broken XML inside a valid zip is an error, not a panic.
    assert!(acad_cuix::parse(&cuix(&[("AcceleratorRoot.cui", "<AcceleratorRoot><Accel")])).is_err());
}

#[test]
fn legacy_single_xml_cui_is_read_too() {
    let body = format!(
        "<CustSection>{}{}</CustSection>",
        MENU.split_once("-->").unwrap().1.trim(),
        ACCEL.split_once("-->").unwrap().1.trim()
    );
    let c = acad_cuix::parse(body.as_bytes()).unwrap();
    assert_eq!(find(&c.bindings, "Ctrl+K").command, "HYPERLINK");
}

#[test]
fn cuix_changed_keeps_only_user_edits() {
    let defaults = acad_cuix::parse(&main_cuix()).unwrap().bindings;
    // User remapped Ctrl+K from Hyperlink to Save As (same MenuMacro reused).
    let accel = ACCEL.replacen("MenuMacroID=\"ID_Hyperlink\"", "MenuMacroID=\"ID_Saveas\"", 1);
    let user = acad_cuix::parse(&cuix(&[("AcceleratorRoot.cui", &accel), ("MenuGroup.cui", MENU)])).unwrap().bindings;
    let changed = acad_cuix::changed(&user, &defaults);
    assert_eq!(changed.len(), 1);
    assert_eq!((changed[0].trigger.as_str(), changed[0].command.as_str()), ("Ctrl+K", "SAVEAS"));
}

#[test]
fn kys_reads_menu_commands_and_tools_but_not_taskspaces() {
    let entries = ps_kys::parse(KYS_DEFAULT).unwrap();
    let bs = ps_kys::to_bindings(&entries);
    assert!(bs.iter().all(|b| b.kind == BindingKind::Shortcut && b.source == Source::User));
    assert_eq!(find(&bs, "Ctrl+S").command, "Save");
    assert_eq!(find(&bs, "Ctrl+N").command, "New"); // "New..." -> "New"
    assert_eq!(find(&bs, "Ctrl+Alt+V").command, "Vanishing Point"); // Alt+Ctrl+V normalized
    assert_eq!(find(&bs, "Ctrl+Shift+Alt+B").command, "Black & White");
    assert_eq!(find(&bs, "Ctrl+Plus").command, "Zoom In"); // "Ctrl++"
    assert_eq!(find(&bs, "Ctrl+=").command, "Zoom In");
    assert_eq!(bs.iter().filter(|b| b.command == "Cut").count(), 2);
    let mv = find(&bs, "V");
    assert_eq!((mv.command.as_str(), mv.category.as_deref()), ("Move Tool", Some("Tools")));
    assert_eq!(bs.iter().filter(|b| b.trigger == "L").count(), 2); // Lasso + Polygonal Lasso
    assert_eq!(find(&bs, "<").command, "First Brush");
    assert!(!bs.iter().any(|b| b.command == "Quick Compare" || b.command == "Blur Tool")); // empty keys
    assert!(!bs.iter().any(|b| b.command == "Quick Selection Tool")); // taskspace-only
}

#[test]
fn kys_changed_keeps_only_user_edits() {
    let defaults = ps_kys::parse(KYS_DEFAULT).unwrap();
    let user = ps_kys::parse(KYS_USER).unwrap();
    let mut got: Vec<(String, String)> = ps_kys::to_bindings(&ps_kys::changed(&user, &defaults))
        .into_iter()
        .map(|b| (b.trigger, b.command))
        .collect();
    got.sort();
    let want: Vec<(String, String)> = [("Ctrl+Shift+L", "Levels"), ("F5", "Gaussian Blur"), ("R", "Blur Tool")]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn kys_rejects_other_xml_and_garbage() {
    assert!(ps_kys::parse("<settings/>").is_err());
    assert!(ps_kys::parse("<photoshop-keyboard-shortcuts><command").is_err());
    assert!(ps_kys::parse("\u{0}\u{1}binary").is_err());
    // UTF-16 (BOM) and UTF-8 BOM decode to the same text.
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain(KYS_DEFAULT.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    assert_eq!(ps_kys::decode(&utf16), KYS_DEFAULT);
    assert_eq!(ps_kys::decode(format!("\u{feff}{KYS_DEFAULT}").as_bytes()), KYS_DEFAULT);
}

#[test]
fn discovers_cuix_and_kys_paths_and_their_install_defaults() {
    let d = tempfile::tempdir().unwrap();
    let (appdata, pf) = (d.path().join("Roaming"), d.path().join("Program Files"));
    // Upper-case extension exactly as on Ethan's PC; backups must be ignored.
    let main = write(&appdata, "Autodesk/AutoCAD 2026/R25.1/enu/Support/acad.CUIX", b"x");
    write(&appdata, "Autodesk/AutoCAD 2026/R25.1/enu/Support/acad.bak.cuix", b"x");
    write(&appdata, "Autodesk/AutoCAD 2026/R25.1/enu/Support/acad_bak1.cuix", b"x");
    assert_eq!(discover::acad_cuix(&appdata).unwrap(), main);
    let def = write(&pf, "Autodesk/AutoCAD 2026/UserDataCache/en-us/Support/acad.CUIX", b"x");
    assert_eq!(discover::install_default(&main, &pf).unwrap(), def);

    let lt = tempfile::tempdir().unwrap();
    let lt_main = write(lt.path(), "Autodesk/AutoCAD LT 2027/R33/enu/Support/acadlt.cuix", b"x");
    write(lt.path(), "Autodesk/AutoCAD LT 2027/R33/enu/Support/custom.cuix", b"x");
    assert_eq!(discover::acad_cuix(lt.path()).unwrap(), lt_main);

    let primary = write(&appdata, "Adobe/Adobe Photoshop 2027/Adobe Photoshop 2027 Settings/Keyboard Shortcuts Primary.psp", b"x");
    let saved = write(&appdata, "Adobe/Adobe Photoshop 2027/Adobe Photoshop 2027 Settings/Keyboard Shortcuts/Mine.kys", b"x");
    let found = discover::photoshop_shortcut_files(&appdata);
    assert_eq!(found.first(), Some(&primary)); // the active set comes first
    assert!(found.contains(&saved));
    let ps_def = write(&pf, "Adobe/Adobe Photoshop 2027/Locales/en_US/Support Files/Shortcuts/Win/Default Keyboard Shortcuts.kys", b"x");
    write(&pf, "Adobe/Adobe Photoshop 2027/Locales/de_DE/Support Files/Shortcuts/Win/Default Keyboard Shortcuts.kys", b"x");
    assert_eq!(discover::photoshop_default_kys(&primary, &pf).unwrap(), ps_def);

    let empty = tempfile::tempdir().unwrap();
    assert!(discover::acad_cuix(empty.path()).is_none());
    assert!(discover::photoshop_shortcut_files(empty.path()).is_empty());
    assert!(discover::photoshop_default_kys(&primary, empty.path()).is_none());
}

#[test]
fn store_loads_only_the_users_changes_from_cuix_and_kys() {
    let d = tempfile::tempdir().unwrap();
    let (appdata, pf) = (d.path().join("Roaming"), d.path().join("Program Files"));
    let support = "Autodesk/AutoCAD 2026/R25.1/enu/Support";
    let accel = ACCEL.replacen("AccelChar=\"S\"", "AccelChar=\"Q\"", 1); // Save As: Ctrl+Shift+S -> Ctrl+Shift+Q
    write(&appdata, &format!("{support}/acad.cuix"), &cuix(&[("AcceleratorRoot.cui", &accel), ("MenuGroup.cui", MENU), ("Header.cui", HEADER)]));
    write(&pf, "Autodesk/AutoCAD 2026/UserDataCache/en-us/Support/acad.cuix", &main_cuix());
    // The user's own partial CUIx (listed in Header.cui, no install default): all its keys count.
    let custom_accel = ACCEL.replacen("AccelChar=\"K\" bUseVirtual=\"false\"", "VirtualChar=\"F5\" bUseVirtual=\"true\"", 1);
    let custom_accel = custom_accel.split("<MenuAccelerator UID=\"MA_0036\">").next().unwrap().to_string() + "</AcceleratorRoot>";
    write(&appdata, &format!("{support}/custom.cuix"), &cuix(&[("AcceleratorRoot.cui", &custom_accel), ("MenuGroup.cui", MENU)]));
    // acetmain.cuix is listed but corrupt: a warning, not a failure.
    write(&appdata, &format!("{support}/acetmain.cuix"), b"PK\x03\x04garbage");

    let settings = "Adobe/Adobe Photoshop 2027/Adobe Photoshop 2027 Settings";
    write(&appdata, &format!("{settings}/Keyboard Shortcuts Primary.psp"), KYS_USER.as_bytes());
    write(&pf, "Adobe/Adobe Photoshop 2027/Locales/en_US/Support Files/Shortcuts/Win/Default Keyboard Shortcuts.kys", KYS_DEFAULT.as_bytes());

    let before = std::fs::read(appdata.join(format!("{support}/acad.cuix"))).unwrap();
    let (found, warnings) = store::load_user_bindings_from(&appdata, Some(&pf));
    assert_eq!(std::fs::read(appdata.join(format!("{support}/acad.cuix"))).unwrap(), before, "read-only");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("acetmain.cuix"));

    let acad: Vec<(&str, &str)> = found
        .iter()
        .filter(|(a, _)| *a == AppId::AutoCad)
        .flat_map(|(_, bs)| bs.iter().map(|b| (b.trigger.as_str(), b.command.as_str())))
        .collect();
    assert!(acad.contains(&("Ctrl+Shift+Q", "SAVEAS")), "{acad:?}");
    assert!(acad.contains(&("Ctrl+F5", "HYPERLINK")), "{acad:?}");
    assert!(!acad.iter().any(|(k, _)| *k == "Ctrl+S" || *k == "Ctrl+Shift+S"), "unchanged defaults are left to the pack: {acad:?}");

    let ps: Vec<&str> = found
        .iter()
        .filter(|(a, _)| *a == AppId::Photoshop)
        .flat_map(|(_, bs)| bs.iter().map(|b| b.trigger.as_str()))
        .collect();
    let mut ps = ps;
    ps.sort();
    assert_eq!(ps, vec!["Ctrl+Shift+L", "F5", "R"]);
}

#[test]
fn parsed_custom_keys_override_conflicting_pack_keys_in_the_final_library() {
    use keyglass_core::library::{self, Origin};
    let accel = ACCEL.replacen("AccelChar=\"S\"", "AccelChar=\"Q\"", 1);
    let cuix_user = acad_cuix::parse(&cuix(&[("AcceleratorRoot.cui", &accel), ("MenuGroup.cui", MENU)])).unwrap().bindings;
    let kys_user = ps_kys::to_bindings(&ps_kys::changed(&ps_kys::parse(KYS_USER).unwrap(), &ps_kys::parse(KYS_DEFAULT).unwrap()));
    for (app, bindings, key) in [("autocad", cuix_user, "Ctrl+Shift+Q"), ("photoshop", kys_user, "F5")] {
        let custom = bindings.iter().find(|b| b.trigger == key).expect("fixture custom key").clone();
        let bundled = Binding { command: "Wrong bundled command".into(), source: Source::Bundled, ..custom.clone() };
        let mut facts = library::from_bindings(&[bundled], Origin::Pack);
        facts.extend(library::from_bindings(&[custom.clone()], Origin::File));
        let final_bindings = library::to_bindings(&library::build(facts));
        let owners: Vec<_> = final_bindings.iter().filter(|b| b.trigger == key).collect();
        assert_eq!(owners.len(), 1, "{app}: one owner of the key");
        assert_eq!(owners[0].command, custom.command, "{app}: file wins over pack");
        assert_eq!(owners[0].source, Source::User);
    }
}

#[test]
fn store_without_install_defaults_uses_the_whole_user_file_and_skips_non_kys_psp() {
    let d = tempfile::tempdir().unwrap();
    let settings = "Adobe/Adobe Photoshop 2027/Adobe Photoshop 2027 Settings";
    // A binary/other-format Primary.psp is skipped; the saved .kys is used instead.
    write(d.path(), &format!("{settings}/Keyboard Shortcuts Primary.psp"), b"\x00\x01\x02 8BIM binary");
    write(d.path(), &format!("{settings}/Keyboard Shortcuts/Mine.kys"), KYS_USER.as_bytes());
    let (found, _warnings) = store::load_user_bindings_from(d.path(), Some(&d.path().join("no-program-files")));
    let ps = found.iter().find(|(a, _)| *a == AppId::Photoshop).expect("photoshop bindings");
    assert!(ps.1.iter().any(|b| b.trigger == "Ctrl+S" && b.command == "Save"));
}
