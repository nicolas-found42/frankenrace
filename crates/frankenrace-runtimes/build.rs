use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn run_checked(cmd: &mut Command, label: &str) {
    let status = cmd
        .status()
        .unwrap_or_else(|e| panic!("failed to spawn {label}: {e}"));
    assert!(status.success(), "{label} failed with status {status}");
}

fn find_tool(name: &str, extras: &[&str]) -> Option<PathBuf> {
    if let Ok(paths) = env::var("PATH") {
        for dir in env::split_paths(&paths) {
            let cand = dir.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    for extra in extras {
        let cand = PathBuf::from(extra);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest_dir.parent().unwrap().parent().unwrap().to_path_buf();
    let langs = root.join("languages");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();

    println!("cargo:rustc-env=FRANKEN_OUT_DIR={}", out_dir.display());
    println!("cargo:rustc-env=FRANKEN_ROOT_DIR={}", root.display());

    for rel in [
        "c/track.c",
        "c/track.h",
        "cpp/tires.cpp",
        "asm/gantry_fx_aarch64.S",
        "asm/gantry_fx_x86_64.S",
        "asm/gantry_fx.wat",
        "zig/synth.zig",
        "swift/Lane.swift",
        "go/replay.go",
        "go/go.mod",
        "fortran/engineer.f",
        "verilog/gantry.v",
        "kotlin/Controls.kt",
        "java/Strategy.java",
        "scala/Director.scala",
        "csharp/Pit.cs",
        "csharp/DumpIl.cs",
        "csharp/Pit.csproj",
        "vb/Points.vb",
        "vb/Points.vbproj",
        "fsharp/Season.fs",
        "fsharp/Season.fsproj",
        "dart/Dashboard.dart",
        "cobol/classification.cob",
    ] {
        println!("cargo:rerun-if-changed={}", langs.join(rel).display());
    }

    if target_arch == "wasm32" {
        return;
    }

    // 1. C: track geometry, collisions, rankings
    cc::Build::new()
        .file(langs.join("c/track.c"))
        .include(langs.join("c"))
        .opt_level(2)
        .compile("franken_c");

    // 2. C++: tire wear & grip
    cc::Build::new()
        .cpp(true)
        .file(langs.join("cpp/tires.cpp"))
        .opt_level(2)
        .compile("franken_cpp");

    // 3. Native Assembly: gantry lamp packing, skids, particles, ordinals
    let asm_src = match target_arch.as_str() {
        "aarch64" => langs.join("asm/gantry_fx_aarch64.S"),
        "x86_64" => langs.join("asm/gantry_fx_x86_64.S"),
        other => panic!("Unsupported native assembly arch: {other}"),
    };
    cc::Build::new().file(&asm_src).compile("franken_asm");

    // 4. Zig (Language #30): real-time audio synthesizer DSP
    let zig = find_tool("zig", &["/opt/homebrew/bin/zig", "/usr/local/bin/zig"])
        .expect("zig compiler is required to build languages/zig/synth.zig");
    let zig_lib = out_dir.join("libfranken_zig.a");
    run_checked(
        Command::new(&zig)
            .arg("build-lib")
            .arg("-OReleaseFast")
            .arg(format!("-femit-bin={}", zig_lib.display()))
            .arg(langs.join("zig/synth.zig")),
        "zig build-lib",
    );
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=franken_zig");

    // 5. Swift: shared pit lane spline
    let swiftc = find_tool("swiftc", &["/usr/bin/swiftc"])
        .expect("swiftc compiler is required to build languages/swift/Lane.swift");
    let swift_obj = out_dir.join("lane.o");
    let swift_lib = out_dir.join("libfranken_swift.a");
    run_checked(
        Command::new(&swiftc)
            .args(["-O", "-parse-as-library", "-c"])
            .arg(langs.join("swift/Lane.swift"))
            .arg("-o")
            .arg(&swift_obj),
        "swiftc Lane.swift",
    );
    archive_object(&swift_obj, &swift_lib);
    println!("cargo:rustc-link-lib=static=franken_swift");

    // 6. Fortran: curvature-based corner speed
    let gfortran = find_tool(
        "gfortran",
        &["/opt/homebrew/bin/gfortran", "/usr/local/bin/gfortran"],
    )
    .expect("gfortran is required to build languages/fortran/engineer.f");
    let fortran_obj = out_dir.join("engineer.o");
    let fortran_lib = out_dir.join("libfranken_fortran.a");
    run_checked(
        Command::new(&gfortran)
            .args(["-O2", "-c"])
            .arg(langs.join("fortran/engineer.f"))
            .arg("-o")
            .arg(&fortran_obj),
        "gfortran engineer.f",
    );
    archive_object(&fortran_obj, &fortran_lib);
    println!("cargo:rustc-link-lib=static=franken_fortran");

    // 7. Go: four-car replay recorder & seek archive
    let go = find_tool("go", &["/opt/homebrew/bin/go", "/usr/local/bin/go"])
        .expect("go compiler is required to build languages/go/replay.go");
    let go_lib = out_dir.join("libfranken_go.a");
    run_checked(
        Command::new(&go)
            .current_dir(langs.join("go"))
            .args(["build", "-buildmode=c-archive", "-o"])
            .arg(&go_lib)
            .arg("."),
        "go build c-archive",
    );
    println!("cargo:rustc-link-lib=static=franken_go");
    if target_os == "macos" {
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
        println!("cargo:rustc-link-lib=framework=Security");
        println!("cargo:rustc-link-lib=resolv");
    }

    // 8. Verilog -> Yosys gate-level JSON netlist
    let yosys = find_tool("yosys", &["/opt/homebrew/bin/yosys", "/usr/local/bin/yosys"])
        .expect("yosys is required to synthesize languages/verilog/gantry.v");
    let netlist = out_dir.join("gantry-netlist.json");
    let yosys_script = format!(
        "read_verilog {}; proc; opt; write_json {}",
        langs.join("verilog/gantry.v").display(),
        netlist.display()
    );
    run_checked(
        Command::new(&yosys).args(["-q", "-p", &yosys_script]),
        "yosys gantry.v",
    );

    // 9. Kotlin + Java + Scala -> JVM .class bytecode
    let jvm_dir = out_dir.join("jvm");
    fs::create_dir_all(&jvm_dir).unwrap();
    let kotlinc = find_tool(
        "kotlinc",
        &["/opt/homebrew/bin/kotlinc", "/usr/local/bin/kotlinc"],
    )
    .expect("kotlinc is required to compile languages/kotlin/Controls.kt");
    let javac = find_tool("javac", &["/opt/homebrew/bin/javac", "/usr/bin/javac"])
        .expect("javac is required to compile languages/java/Strategy.java");
    let scalac = find_tool(
        "scalac",
        &["/opt/homebrew/bin/scalac", "/usr/local/bin/scalac"],
    )
    .expect("scalac is required to compile languages/scala/Director.scala");

    run_checked(
        Command::new(&kotlinc)
            .arg(langs.join("kotlin/Controls.kt"))
            .arg("-d")
            .arg(&jvm_dir),
        "kotlinc Controls.kt",
    );
    run_checked(
        Command::new(&javac)
            .arg("-cp")
            .arg(&jvm_dir)
            .arg(langs.join("java/Strategy.java"))
            .arg("-d")
            .arg(&jvm_dir),
        "javac Strategy.java",
    );
    run_checked(
        Command::new(&scalac)
            .arg("-d")
            .arg(&jvm_dir)
            .arg(langs.join("scala/Director.scala")),
        "scalac Director.scala",
    );

    // 10. C# + VB.NET -> ECMA-335 CIL bytecode, and F# -> .NET assembly
    let home = env::var("HOME").unwrap_or_default();
    let dotnet_home_path = format!("{home}/Library/Application Support/dotnetup/dotnet/dotnet");
    let dotnet = find_tool(
        "dotnet",
        &[
            &dotnet_home_path,
            "/usr/local/share/dotnet/dotnet",
            "/opt/homebrew/bin/dotnet",
        ],
    )
    .expect("dotnet SDK is required to build C#, VB.NET, and F# modules");
    let dotnet_art = out_dir.join("dotnet-art");
    let cil_dir = out_dir.join("cil");
    let vb_work = out_dir.join("vb-work");
    let fsharp_dir = out_dir.join("fsharp");
    fs::create_dir_all(&cil_dir).unwrap();
    fs::create_dir_all(vb_work.join("build")).unwrap();
    fs::create_dir_all(&fsharp_dir).unwrap();

    run_checked(
        Command::new(&dotnet)
            .args(["run", "-c", "Release", "--project"])
            .arg(langs.join("csharp/Pit.csproj"))
            .arg("-p:UseArtifactsOutput=true")
            .arg(format!("-p:ArtifactsPath={}", dotnet_art.display()))
            .arg("--")
            .arg(&cil_dir),
        "dotnet run Pit.csproj",
    );
    run_checked(
        Command::new(&dotnet)
            .current_dir(&vb_work)
            .args(["run", "-c", "Release", "--project"])
            .arg(langs.join("vb/Points.vbproj"))
            .arg("-p:UseArtifactsOutput=true")
            .arg(format!("-p:ArtifactsPath={}", dotnet_art.display())),
        "dotnet run Points.vbproj",
    );
    for il_name in ["Points.il", "OrderKey.il", "Compare.il"] {
        fs::copy(vb_work.join("build").join(il_name), cil_dir.join(il_name)).unwrap();
    }
    run_checked(
        Command::new(&dotnet)
            .args(["build", "-c", "Release", "--nologo", "-v", "quiet"])
            .arg(langs.join("fsharp/Season.fsproj"))
            .arg("-p:UseArtifactsOutput=true")
            .arg(format!("-p:ArtifactsPath={}", dotnet_art.display()))
            .arg("-o")
            .arg(&fsharp_dir),
        "dotnet build Season.fsproj",
    );

    // 11. Dart -> native AOT executable
    let dart = find_tool("dart", &["/opt/homebrew/bin/dart", "/usr/local/bin/dart"])
        .expect("dart SDK is required to compile languages/dart/Dashboard.dart");
    let dart_bin = out_dir.join("dart_dashboard");
    run_checked(
        Command::new(&dart)
            .args(["compile", "exe"])
            .arg(langs.join("dart/Dashboard.dart"))
            .arg("-o")
            .arg(&dart_bin),
        "dart compile exe Dashboard.dart",
    );

    // 12. COBOL -> native GnuCOBOL executable
    let cobc = find_tool("cobc", &["/opt/homebrew/bin/cobc", "/usr/local/bin/cobc"])
        .expect("cobc (GnuCOBOL) is required to compile languages/cobol/classification.cob");
    let cobol_bin = out_dir.join("cobol_classification");
    run_checked(
        Command::new(&cobc)
            .args(["-x", "-O2"])
            .arg(langs.join("cobol/classification.cob"))
            .arg("-o")
            .arg(&cobol_bin),
        "cobc classification.cob",
    );
}

fn archive_object(obj: &Path, archive: &Path) {
    let _ = fs::remove_file(archive);
    run_checked(
        Command::new("ar").arg("rcs").arg(archive).arg(obj),
        "ar rcs",
    );
}
