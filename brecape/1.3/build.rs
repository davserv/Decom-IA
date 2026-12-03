fn main() {
    println!("cargo:rerun-if-changed=icons/decom-ia.ico");

    // Embute ícone e metadados apenas ao compilar para Windows.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("icons/decom-ia.ico");
    resource.set("ProductName", "decom-ia");
    resource.set("FileDescription", "Chat TUI para múltiplas APIs de IA");
    resource.set("LegalCopyright", "MIT");
    resource.set("OriginalFilename", "decom-ia.exe");

    if let Err(error) = resource.compile() {
        println!("cargo:warning=falha ao embutir o ícone no executável: {error}");
    }
}
