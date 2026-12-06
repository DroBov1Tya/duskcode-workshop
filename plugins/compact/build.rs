// The page and its notices are inside the program: build again when they change.
fn main() {
    println!("cargo:rerun-if-changed=web");
    println!("cargo:rerun-if-changed=licenses");
    println!("cargo:rerun-if-changed=src/bridge.js");
}
