fn main() -> std::io::Result<()> {
    syrup_build::embed_folder("ui/dist", "ui")
}
