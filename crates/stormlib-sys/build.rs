use std::env;
use std::path::PathBuf;

fn main() {
  // Gets StormLib source path from env STORMLIB_DIR, or from the workspace
  // checkout itself. Resolve against CARGO_MANIFEST_DIR instead of the
  // build script's working directory, so the default works no matter how
  // Cargo invokes the script (path dependency, git dependency, or workspace).
  let stormlib_path = env::var("STORMLIB_DIR")
    .map(PathBuf::from)
    .unwrap_or_else(|_| {
      PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by Cargo"))
        .join("../../deps/StormLib")
    });

  println!("cargo::rerun-if-env-changed=STORMLIB_DIR");
  println!("cargo::rerun-if-changed={}", stormlib_path.display());

  // Builds StormLib using cmake
  let mut cfg = cmake::Config::new(&stormlib_path);

  #[cfg(target_os = "windows")]
  {
    cfg.cxxflag("-D UNICODE").cxxflag("-D _UNICODE");
  }

  #[cfg(target_os = "macos")]
  {
    cfg.cflag("-Wno-implicit-function-declaration");
  }

  let dst = cfg
    .define("BUILD_SHARED_LIBS", "OFF")
    .define("STORM_USE_BUNDLED_LIBRARIES", "ON")
    .build();

  let lib = dst.join("lib");

  // For gcc should link static storm first! (before adding -l flags)
  // That's very important and I've wasted an hour finding it >_<
  // source: https://stackoverflow.com/questions/29199107/c-lz-library-link-order-undefined-reference-to-symbol-inflateinit2
  println!("cargo::rustc-link-search=native={}", lib.display());

  #[cfg(target_os = "windows")]
  {
    println!("cargo::rustc-link-lib=static=StormLib");
    println!("cargo::rustc-link-lib=user32");
  }

  #[cfg(target_os = "macos")]
  {
    println!("cargo::rustc-link-lib=static=storm");
    println!("cargo::rustc-link-lib=dylib=c++");
  }

  #[cfg(target_os = "linux")]
  {
    println!("cargo::rustc-link-lib=static=storm");
    println!("cargo::rustc-link-lib=stdc++");
  }
}
