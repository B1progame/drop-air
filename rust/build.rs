#[cfg(windows)]
fn embed_icon() {
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../assets/icon/drop_air_brand.ico");
    res.set("ProductName", "Drop Air");
    res.set("FileDescription", "Drop Air");
    res.compile().expect("could not embed the Windows icon");
}

#[cfg(not(windows))]
fn embed_icon() {}

fn main() {
    println!("cargo:rerun-if-changed=../assets/icon/drop_air_brand.ico");
    embed_icon();
}
