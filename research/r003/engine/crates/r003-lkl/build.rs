//! Links the LKL static library built by research/r003/scripts/build-lkl.sh (Linux) or the xlinuxfs Darwin
//! profile build (macOS). No download, no compilation of kernel code here: LKL_LIB_DIR must point at liblkl.a.
fn main() {
    println!("cargo:rerun-if-env-changed=LKL_LIB_DIR");
    println!("cargo:rerun-if-env-changed=LKL_NO_NET");
    println!("cargo::rustc-check-cfg=cfg(lkl_no_net)");
    // The R003 `min` profile has CONFIG_NET=n, but LKL's host library (one combined object) still references five
    // socket syscall wrappers from lib/net.c helpers we never call. LKL_NO_NET=1 provides -ENOSYS stubs for them.
    if std::env::var("LKL_NO_NET").as_deref() == Ok("1") {
        println!("cargo:rustc-cfg=lkl_no_net");
    }
    let Ok(dir) = std::env::var("LKL_LIB_DIR") else {
        panic!(
            "LKL_LIB_DIR is not set: build LKL first (research/r003/scripts/build-lkl.sh) and export LKL_LIB_DIR"
        );
    };
    let lib = std::path::Path::new(&dir).join("liblkl.a");
    assert!(lib.is_file(), "{} not found", lib.display());
    println!("cargo:rerun-if-changed={}", lib.display());
    println!("cargo:rustc-link-search=native={dir}");
    println!("cargo:rustc-link-lib=static=lkl");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-lib=dylib=pthread");
        println!("cargo:rustc-link-lib=dylib=rt");
    }
}
