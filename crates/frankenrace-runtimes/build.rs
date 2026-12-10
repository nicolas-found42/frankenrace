use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

const TRACKED_LANG_FILES: [&str; 24] = [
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
];

const CACHED_FILES: [&str; 10] = [
    "libfranken_c.a",
    "libfranken_cpp.a",
    "libfranken_asm.a",
    "libfranken_zig.a",
    "libfranken_swift.a",
    "libfranken_fortran.a",
    "libfranken_go.a",
    "gantry-netlist.json",
    "dart_dashboard",
    "cobol_classification",
];

const CACHED_DIRS: [&str; 3] = ["jvm", "cil", "fsharp"];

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

fn fnv1a_step(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(0x100000001b3);
    }
}

fn compute_fingerprint(
    target_os: &str,
    target_arch: &str,
    build_rs: &Path,
    langs: &Path,
) -> String {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x9e3779b97f4a7c15;
    let mut feed = |tag: &[u8], data: &[u8]| {
        fnv1a_step(&mut h1, tag);
        fnv1a_step(&mut h1, &[0]);
        fnv1a_step(&mut h1, data);
        fnv1a_step(&mut h1, &[0xff]);

        fnv1a_step(&mut h2, data);
        fnv1a_step(&mut h2, &[0x5a]);
        fnv1a_step(&mut h2, tag);
    };

    feed(b"os", target_os.as_bytes());
    feed(b"arch", target_arch.as_bytes());
    let build_bytes = fs::read(build_rs)
        .unwrap_or_else(|e| panic!("failed reading {}: {e}", build_rs.display()));
    feed(b"build.rs", &build_bytes);

    for rel in TRACKED_LANG_FILES {
        let path = langs.join(rel);
        let bytes = fs::read(&path)
            .unwrap_or_else(|e| panic!("failed reading {}: {e}", path.display()));
        feed(rel.as_bytes(), &bytes);
    }

    format!("{h1:016x}-{h2:016x}")
}

fn copy_file_preserving_perms(src: &Path, dst: &Path) -> std::io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(src, dst)?;
    let perms = fs::metadata(src)?.permissions();
    fs::set_permissions(dst, perms)?;
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if file_type.is_file() {
            copy_file_preserving_perms(&from, &to)?;
        }
    }
    Ok(())
}

fn cache_is_complete(cache_dir: &Path, fingerprint: &str) -> bool {
    let Ok(recorded) = fs::read_to_string(cache_dir.join(".fingerprint")) else {
        return false;
    };
    if recorded.trim() != fingerprint {
        return false;
    }
    CACHED_FILES
        .iter()
        .all(|name| cache_dir.join(name).is_file())
        && CACHED_DIRS
            .iter()
            .all(|name| cache_dir.join(name).is_dir())
}

fn restore_from_cache(cache_dir: &Path, out_dir: &Path) -> std::io::Result<()> {
    for name in CACHED_FILES {
        copy_file_preserving_perms(&cache_dir.join(name), &out_dir.join(name))?;
    }
    for name in CACHED_DIRS {
        let dst = out_dir.join(name);
        if dst.exists() {
            fs::remove_dir_all(&dst)?;
        }
        copy_dir_recursive(&cache_dir.join(name), &dst)?;
    }
    Ok(())
}

fn store_to_cache(out_dir: &Path, cache_dir: &Path, fingerprint: &str) -> std::io::Result<()> {
    fs::create_dir_all(cache_dir)?;
    for name in CACHED_FILES {
        copy_file_preserving_perms(&out_dir.join(name), &cache_dir.join(name))?;
    }
    for name in CACHED_DIRS {
        let dst = cache_dir.join(name);
        if dst.exists() {
            fs::remove_dir_all(&dst)?;
        }
        copy_dir_recursive(&out_dir.join(name), &dst)?;
    }
    fs::write(cache_dir.join(".fingerprint"), format!("{fingerprint}\n"))?;
    Ok(())
}

fn emit_link_directives(out_dir: &Path, target_os: &str, include_cc_libs: bool) {
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    if include_cc_libs {
        for lib in ["franken_c", "franken_cpp", "franken_asm"] {
            println!("cargo:rustc-link-lib=static={lib}");
        }
        match target_os {
            "macos" | "ios" | "freebsd" | "openbsd" => println!("cargo:rustc-link-lib=c++"),
            "linux" => println!("cargo:rustc-link-lib=stdc++"),
            _ => {}
        }
    }
    for lib in ["franken_zig", "franken_swift", "franken_fortran", "franken_go"] {
        println!("cargo:rustc-link-lib=static={lib}");
    }
    if target_os == "macos" {
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
        println!("cargo:rustc-link-lib=framework=Security");
        println!("cargo:rustc-link-lib=resolv");
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest_dir.parent().unwrap().parent().unwrap().to_path_buf();
    let langs = root.join("languages");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let build_rs = manifest_dir.join("build.rs");

    println!("cargo:rustc-env=FRANKEN_OUT_DIR={}", out_dir.display());
    println!("cargo:rustc-env=FRANKEN_ROOT_DIR={}", root.display());
    println!("cargo:rerun-if-env-changed=FRANKEN_POLYGLOT_CACHE_DIR");
    println!("cargo:rerun-if-changed={}", build_rs.display());

    for rel in TRACKED_LANG_FILES {
        println!("cargo:rerun-if-changed={}", langs.join(rel).display());
    }

    let polyglot_cache_dir = env::var_os("FRANKEN_POLYGLOT_CACHE_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let fingerprint = polyglot_cache_dir
        .as_ref()
        .map(|_| compute_fingerprint(&target_os, &target_arch, &build_rs, &langs));

    if let (Some(cache_dir), Some(fp)) = (&polyglot_cache_dir, &fingerprint)
        && cache_is_complete(cache_dir, fp)
        && restore_from_cache(cache_dir, &out_dir).is_ok()
    {
        emit_link_directives(&out_dir, &target_os, true);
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

    // Prepare directories shared/needed by concurrent compiler threads
    let jvm_dir = out_dir.join("jvm");
    let jvm_scala_dir = out_dir.join("jvm-scala");
    let dotnet_art = out_dir.join("dotnet-art");
    let cil_dir = out_dir.join("cil");
    let vb_work = out_dir.join("vb-work");
    let fsharp_dir = out_dir.join("fsharp");
    fs::create_dir_all(&jvm_dir).unwrap();
    fs::create_dir_all(&jvm_scala_dir).unwrap();
    fs::create_dir_all(&cil_dir).unwrap();
    fs::create_dir_all(vb_work.join("build")).unwrap();
    fs::create_dir_all(&fsharp_dir).unwrap();

    let zig = find_tool("zig", &["/opt/homebrew/bin/zig", "/usr/local/bin/zig"])
        .expect("zig compiler is required to build languages/zig/synth.zig");
    let swiftc = find_tool("swiftc", &["/usr/bin/swiftc"])
        .expect("swiftc compiler is required to build languages/swift/Lane.swift");
    let gfortran = find_tool(
        "gfortran",
        &["/opt/homebrew/bin/gfortran", "/usr/local/bin/gfortran"],
    )
    .expect("gfortran is required to build languages/fortran/engineer.f");
    let go = find_tool("go", &["/opt/homebrew/bin/go", "/usr/local/bin/go"])
        .expect("go compiler is required to build languages/go/replay.go");
    let yosys = find_tool("yosys", &["/opt/homebrew/bin/yosys", "/usr/local/bin/yosys"])
        .expect("yosys is required to synthesize languages/verilog/gantry.v");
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
    let dart = find_tool("dart", &["/opt/homebrew/bin/dart", "/usr/local/bin/dart"])
        .expect("dart SDK is required to compile languages/dart/Dashboard.dart");
    let cobc = find_tool("cobc", &["/opt/homebrew/bin/cobc", "/usr/local/bin/cobc"])
        .expect("cobc (GnuCOBOL) is required to compile languages/cobol/classification.cob");

    thread::scope(|scope| {
        let zig_handle = scope.spawn(|| {
            // 4. Zig (Language #30): real-time audio synthesizer DSP
            let zig_lib = out_dir.join("libfranken_zig.a");
            run_checked(
                Command::new(&zig)
                    .arg("build-lib")
                    .arg("-OReleaseFast")
                    .arg(format!("-femit-bin={}", zig_lib.display()))
                    .arg(langs.join("zig/synth.zig")),
                "zig build-lib",
            );
        });

        let swift_handle = scope.spawn(|| {
            // 5. Swift: shared pit lane spline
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
        });

        let fortran_handle = scope.spawn(|| {
            // 6. Fortran: curvature-based corner speed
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
        });

        let go_handle = scope.spawn(|| {
            // 7. Go: four-car replay recorder & seek archive
            let go_lib = out_dir.join("libfranken_go.a");
            run_checked(
                Command::new(&go)
                    .current_dir(langs.join("go"))
                    .args(["build", "-buildmode=c-archive", "-o"])
                    .arg(&go_lib)
                    .arg("."),
                "go build c-archive",
            );
        });

        let yosys_handle = scope.spawn(|| {
            // 8. Verilog -> Yosys gate-level JSON netlist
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
        });

        let jvm_kt_java_handle = scope.spawn(|| {
            // 9a. Kotlin + Java -> JVM .class bytecode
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
        });

        let scala_handle = scope.spawn(|| {
            // 9b. Scala -> JVM .class bytecode in isolated dir to avoid META-INF race
            run_checked(
                Command::new(&scalac)
                    .arg("-d")
                    .arg(&jvm_scala_dir)
                    .arg(langs.join("scala/Director.scala")),
                "scalac Director.scala",
            );
        });

        let dotnet_handle = scope.spawn(|| {
            // 10. C# + VB.NET -> ECMA-335 CIL bytecode, and F# -> .NET assembly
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
        });

        let dart_handle = scope.spawn(|| {
            // 11. Dart -> native AOT executable
            let dart_bin = out_dir.join("dart_dashboard");
            run_checked(
                Command::new(&dart)
                    .args(["compile", "exe"])
                    .arg(langs.join("dart/Dashboard.dart"))
                    .arg("-o")
                    .arg(&dart_bin),
                "dart compile exe Dashboard.dart",
            );
        });

        let cobol_handle = scope.spawn(|| {
            // 12. COBOL -> native GnuCOBOL executable
            let cobol_bin = out_dir.join("cobol_classification");
            run_checked(
                Command::new(&cobc)
                    .args(["-x", "-O2"])
                    .arg(langs.join("cobol/classification.cob"))
                    .arg("-o")
                    .arg(&cobol_bin),
                "cobc classification.cob",
            );
        });

        for handle in [
            zig_handle,
            swift_handle,
            fortran_handle,
            go_handle,
            yosys_handle,
            jvm_kt_java_handle,
            scala_handle,
            dotnet_handle,
            dart_handle,
            cobol_handle,
        ] {
            handle.join().expect("polyglot compiler thread panicked");
        }
    });

    // Merge Scala's compiled race/*.class files into jvm/race
    let scala_race_dir = jvm_scala_dir.join("race");
    let jvm_race_dir = jvm_dir.join("race");
    fs::create_dir_all(&jvm_race_dir).unwrap();
    for entry in fs::read_dir(&scala_race_dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("class") {
            fs::copy(&path, jvm_race_dir.join(entry.file_name())).unwrap();
        }
    }

    emit_link_directives(&out_dir, &target_os, false);

    if let (Some(cache_dir), Some(fp)) = (&polyglot_cache_dir, &fingerprint)
        && let Err(err) = store_to_cache(&out_dir, cache_dir, fp)
    {
        println!("cargo:warning=Failed populating polyglot cache: {err}");
    }
}

fn archive_object(obj: &Path, archive: &Path) {
    let _ = fs::remove_file(archive);
    run_checked(
        Command::new("ar").arg("rcs").arg(archive).arg(obj),
        "ar rcs",
    );
}
