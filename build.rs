fn main() {
    println!("cargo:rerun-if-changed=graphite.ico");
    winresource::WindowsResource::new()
        .set_icon("graphite.ico")
        .set("ProductName", "Graphite Lab")
        .set("FileDescription", "Graphite Lab")
        .compile()
        .expect("Unable to compile the Windows icon");
}
