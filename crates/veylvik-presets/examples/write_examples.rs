//! Writes the example projects (see `veylvik_presets::examples`) into a folder:
//! `cargo run -p veylvik-presets --example write_examples -- examples`.
fn main() {
    let folder =
        std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "examples".into()));
    std::fs::create_dir_all(&folder).expect("the examples folder can be made");
    for (name, composition) in veylvik_presets::examples::all().expect("every example builds") {
        let path = folder.join(name);
        composition.save(&path).expect("the example is written");
        println!("{}", path.display());
    }
}
