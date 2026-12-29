fn main() -> std::io::Result<()> {
    syrup_build::embed_folder("ui", "ui")?;
    syrup_build::embed_folder("presets", "presets")
}
