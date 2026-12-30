fn main() {
    let include = std::env::var("NX_ORT_INCLUDE").expect("NX_ORT_INCLUDE required");
    let lib = std::env::var("NX_ORT_LIB").expect("NX_ORT_LIB required");
    println!("cargo:rerun-if-env-changed=NX_ORT_INCLUDE");
    println!("cargo:rerun-if-env-changed=NX_ORT_LIB");
    println!("cargo:rerun-if-changed=src/session.c");
    cc::Build::new()
        .file("src/session.c")
        .include(include)
        .flag_if_supported("-std=c11")
        .warnings(true)
        .compile("nx_session");
    println!("cargo:rustc-link-search=native={lib}");
    println!("cargo:rustc-link-lib=dylib=onnxruntime");
    println!("cargo:rustc-link-lib=m");
    println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
}
