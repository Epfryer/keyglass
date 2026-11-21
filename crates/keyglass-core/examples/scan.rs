use keyglass_core::store::load_user_bindings;

fn main() {
    let appdata = std::env::var_os("APPDATA").expect("APPDATA not set");
    let (found, warnings) = load_user_bindings(std::path::Path::new(&appdata));
    for (app, b) in &found {
        println!("{}: {} aliases", app.as_str(), b.len());
    }
    for w in &warnings {
        println!("warning: {w}");
    }
}
