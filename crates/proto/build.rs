//! Generates the Rust code of `proto/*.proto` at compile time, like the
//! `protobuf-maven-plugin` in Java. Needs `protoc` installed
//! (`apt install protobuf-compiler`, `brew install protobuf`).

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);
    tonic_prost_build::configure()
        // The compiled schema, embedded for gRPC reflection (`grpcurl`).
        .file_descriptor_set_path(out_dir.join("taquilla_descriptor.bin"))
        .compile_protos(&["proto/booking.proto"], &["proto"])?;
    // Regenerate only when the contract changes, not on every build.
    println!("cargo:rerun-if-changed=proto");
    Ok(())
}
