use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/lj-buddy.ico");
    println!("cargo:rerun-if-changed=assets/lj-buddy.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let (compiled, status) = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let res = out.join("lj-buddy.res");
        let status = Command::new("rc").args(["/nologo", "/i", "assets", "/fo"]).arg(&res).arg("assets/lj-buddy.rc").status();
        (res, status)
    } else {
        let object = out.join("lj-buddy-icon.o");
        let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
        let status = [format!("{arch}-w64-mingw32-windres"), "windres".into()]
            .iter()
            .map(|tool| Command::new(tool).args(["--include-dir", "assets", "-i", "assets/lj-buddy.rc", "-O", "coff", "-o"]).arg(&object).status())
            .find(|status| status.as_ref().is_ok_and(|s| s.success()))
            .unwrap_or_else(|| Err(std::io::Error::other("windres not found")));
        (object, status)
    };
    if status.is_ok_and(|s| s.success()) {
        println!("cargo:rustc-link-arg-bins={}", compiled.display());
    } else {
        println!("cargo:warning=the program icon was not embedded: windres or rc is missing");
    }
}
