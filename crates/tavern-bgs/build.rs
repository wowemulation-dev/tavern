fn main() {
    prost_build::compile_protos(&["proto/bgs.proto"], &["proto/"]).unwrap();
}
