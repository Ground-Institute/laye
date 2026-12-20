// "check the proto that's being created for rns"
// 「[Opus 5.5] The contract is proto/rns/v1/rns.proto, as teranos/ios-common has it, and laye's calls to」
// 「[Opus 5.5] remote-notification-service are built from it: there is no second writing of it in Rust.」
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=../../proto/rns/v1/rns.proto");
    prost_build::compile_protos(&["../../proto/rns/v1/rns.proto"], &["../../proto"])?;
    Ok(())
}
