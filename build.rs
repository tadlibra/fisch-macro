// Fisch.res (icon + thông tin file) tạo từ Fisch.rc: rc.exe /fo Fisch.res Fisch.rc
fn main() {
    println!("cargo:rerun-if-changed=Fisch.res");
    println!("cargo:rustc-link-arg-bins={}/Fisch.res", std::env::var("CARGO_MANIFEST_DIR").unwrap());
}
