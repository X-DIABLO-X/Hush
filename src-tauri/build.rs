fn main() {
    // Icon files aren't watched by cargo's default rerun heuristic once tauri-build emits its
    // own rerun-if-changed directives, so touching this file is what forces re-embedding the
    // .ico into the exe after the icon asset changes on disk.
    println!("cargo:rerun-if-changed=icons/icon.ico");
    tauri_build::build()
}
