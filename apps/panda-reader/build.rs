fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        build_swift_ui();
    }
    #[cfg(windows)]
    {
        let assets = std::path::Path::new("assets");
        println!("cargo:rerun-if-changed=assets/app-icon.rc");
        println!("cargo:rerun-if-changed=assets/app-icon.ico");
        embed_resource::compile(
            assets.join("app-icon.rc"),
            embed_resource::ParamsIncludeDirs([assets]),
        )
        .manifest_optional()
        .expect("failed to embed Panda Reader icon");
    }
}

fn build_swift_ui() {
    use std::{env, fs, path::PathBuf, process::Command};

    let sources = PathBuf::from("macos");
    println!("cargo:rerun-if-changed={}", sources.display());
    println!("cargo:rerun-if-env-changed=DEVELOPER_DIR");
    println!("cargo:rerun-if-env-changed=SDKROOT");
    let arch = env::var("CARGO_CFG_TARGET_ARCH").expect("missing target architecture");
    assert_eq!(arch, "aarch64", "The SwiftUI app requires Apple silicon");
    let version = Command::new("xcrun")
        .args(["--sdk", "macosx", "--show-sdk-version"])
        .output()
        .expect("the SwiftUI app requires Xcode 27");
    let major = String::from_utf8_lossy(&version.stdout)
        .trim()
        .split('.')
        .next()
        .and_then(|part| part.parse::<u32>().ok());
    assert!(
        version.status.success() && major.is_some_and(|major| major >= 27),
        "select Xcode 27 or newer with xcode-select"
    );
    let mut files: Vec<_> = fs::read_dir(sources)
        .expect("cannot read Swift sources")
        .map(|entry| entry.expect("cannot read Swift source").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "swift"))
        .collect();
    files.sort();

    let sdk = Command::new("xcrun")
        .args(["--sdk", "macosx", "--show-sdk-path"])
        .output()
        .expect("the SwiftUI app requires Xcode 27");
    assert!(sdk.status.success(), "select Xcode 27 with xcode-select");
    let sdk_path = String::from_utf8(sdk.stdout).expect("invalid path to macOS SDK");
    let sdk_path = sdk_path.trim();
    let object = PathBuf::from(env::var_os("OUT_DIR").expect("missing Cargo output directory"))
        .join("ReadersSwiftUI.o");
    let status = Command::new("xcrun")
        .args([
            "swiftc",
            "-sdk",
            sdk_path,
            "-target",
            "arm64-apple-macosx27.0",
            "-swift-version",
            "6",
            "-parse-as-library",
            "-module-name",
            "Readers",
            "-whole-module-optimization",
            "-emit-object",
            "-O",
        ])
        .args(files)
        .args(["-import-objc-header", "macos/ReadersBridge.h"])
        .arg("-o")
        .arg(&object)
        .status()
        .expect("could not run the Xcode Swift compiler");
    assert!(status.success(), "could not compile the macOS SwiftUI app");
    println!("cargo:rustc-link-arg-bin=readers={}", object.display());
    println!("cargo:rustc-link-arg-bin=readers=-mmacosx-version-min=27.0");
    println!("cargo:rustc-link-arg-bin=readers=-L{sdk_path}/usr/lib/swift");
}
