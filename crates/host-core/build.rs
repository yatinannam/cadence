//! Re-embed the receiver page whenever `web/receiver/dist` changes (D-0023).
//!
//! rust-embed only tracks files that existed at compile time, so without this a host built
//! before `bun run build` keeps serving the "not built" page.

fn main() {
    let dist = std::path::Path::new("../../web/receiver/dist");
    if dist.exists() {
        println!("cargo:rerun-if-changed=../../web/receiver/dist");
    } else {
        // Not built yet: watch the parent, so creating dist/ triggers a rebuild.
        println!("cargo:rerun-if-changed=../../web/receiver");
    }
}
