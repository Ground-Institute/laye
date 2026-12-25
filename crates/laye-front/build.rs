// "check the proto that's being created for rns"
// 「[Opus 5.5] The contract is proto/rns/v1/rns.proto, as teranos/ios-common has it, and laye's calls to」
// 「[Opus 5.5] remote-notification-service are built from it: there is no second writing of it in Rust. It is」
// 「[Opus 5.5] compiled by protox, which holds the google/protobuf files it imports, so no builder needs protoc:」
// 「[Opus 5.5] CI's protoc had no google/protobuf/struct.proto (laye#155, run 50688961954).」
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=../../proto/rns/v1/rns.proto");
    let contract = protox::compile(["rns/v1/rns.proto"], ["../../proto"])?;
    prost_build::Config::new().compile_fds(contract)?;
    Ok(())
}
