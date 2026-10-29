//! Fileless build-contract guards: parse committed configuration, never install dependencies.

#[cfg(test)]
mod tests {
    /// Reads a named task from the selected platform overlay without invoking a shell.
    fn task<'document>(document: &'document toml::Value, name: &str) -> &'document toml::Value {
        document
            .get("tasks")
            .and_then(|tasks| tasks.get(name))
            .expect("documented platform task must exist")
    }

    /// SDL must discover non-system prefixes as well as Debian's default library paths.
    #[test]
    fn native_library_discovery_and_rust_prerequisite_are_explicit() {
        let manifest: toml::Value =
            toml::from_str(include_str!("../Cargo.toml")).expect("Cargo manifest must parse");
        assert_eq!(
            manifest["package"]["rust-version"].as_str(),
            Some("1.86"),
            "advertise the tested edition-2024 toolchain, not Rust 1.70"
        );
        let features = manifest["dependencies"]["sdl2"]["features"]
            .as_array()
            .expect("SDL native features");
        for feature in ["use-pkgconfig", "image", "ttf", "mixer"] {
            assert!(
                features.iter().any(|value| value.as_str() == Some(feature)),
                "native discovery must retain SDL feature {feature}"
            );
        }
    }

    /// Windows must not accidentally resolve one architecture against the other's DLLs.
    #[test]
    fn windows_tasks_pin_target_triplet_and_native_search_paths() {
        let overlay: toml::Value = toml::from_str(include_str!("../Makefile.platforms.toml"))
            .expect("platform overlay must parse");
        assert_eq!(
            overlay["extend"].as_str(),
            Some("Makefile.toml"),
            "inherit protected tasks"
        );
        for (architecture, target, triplet) in [
            ("x86", "i686-pc-windows-msvc", "x86-windows"),
            ("x64", "x86_64-pc-windows-msvc", "x64-windows"),
        ] {
            let build_name = format!("build-{architecture}-windows");
            let build = task(&overlay, &build_name);
            assert_eq!(build["command"].as_str(), Some("cargo"), "real Cargo build");
            assert_eq!(
                build["args"],
                toml::Value::try_from(vec!["build", "--locked", "--release", "--target", target])
                    .expect("build arguments"),
                "locked release for the exact advertised architecture"
            );
            // cargo-make task environments persist into subsequent tasks. Let
            // pkg-config emit target-specific linker paths instead of appending
            // x86 DLL/LIB directories to the following x64 build environment.
            for variable in ["LIB", "PATH"] {
                assert!(
                    build["env"].get(variable).is_none(),
                    "{build_name} must not leak {variable} across aggregate builds"
                );
            }
            for variable in ["PKG_CONFIG_PATH", "PKG_CONFIG_LIBDIR"] {
                assert!(
                    build["env"][variable]
                        .as_str()
                        .expect("native search path")
                        .contains(triplet),
                    "{build_name} must use {triplet} for {variable}"
                );
            }
            assert!(
                build["env"]["PKG_CONFIG"]
                    .as_str()
                    .expect("host tool")
                    .contains("x64-windows/tools/pkgconf/pkgconf.exe"),
                "both targets must execute a host-native pkgconf, not a target binary"
            );
            assert_eq!(
                build["env"]["PKG_CONFIG_ALLOW_CROSS"].as_str(),
                Some("1"),
                "explicit cross-target discovery"
            );
            let install_name = format!("install-deps-windows-{architecture}");
            assert_eq!(
                build["dependencies"][0_usize].as_str(),
                Some(install_name.as_str()),
                "install correct native libraries first"
            );
            let install = task(&overlay, &install_name);
            let arguments = install["args"].as_array().expect("vcpkg arguments");
            assert!(
                arguments
                    .iter()
                    .any(|value| value.as_str() == Some(&format!("--triplet={triplet}"))),
                "matching vcpkg triplet"
            );
            assert!(
                arguments
                    .iter()
                    .any(|value| value.as_str() == Some("--host-triplet=x64-windows")),
                "explicit Windows build host"
            );
        }
    }

    /// Both Linux distributions use the same GNU/Linux executable, not a multilib-only build.
    #[test]
    fn debian_and_arch_have_complete_independent_setup_and_native_build_commands() {
        let overlay: toml::Value = toml::from_str(include_str!("../Makefile.platforms.toml"))
            .expect("platform overlay must parse");
        for (distribution, package_manager, packages) in [
            (
                "debian",
                "apt-get",
                vec![
                    "libgtk-4-dev",
                    "libsdl2-dev",
                    "libsdl2-image-dev",
                    "libsdl2-ttf-dev",
                    "libsdl2-mixer-dev",
                    "libx11-dev",
                    "pkg-config",
                    "build-essential",
                ],
            ),
            (
                "arch",
                "pacman",
                vec![
                    "gtk4",
                    "sdl2-compat",
                    "sdl2_image",
                    "sdl2_ttf",
                    "sdl2_mixer",
                    "libx11",
                    "pkgconf",
                    "base-devel",
                ],
            ),
        ] {
            let setup_name = format!("install-deps-{distribution}");
            let setup = task(&overlay, &setup_name);
            let script = setup["script"]
                .as_array()
                .expect("fail-fast shell script")
                .iter()
                .map(|value| value.as_str().expect("shell line"))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                script.contains("set -eu") && script.contains(package_manager),
                "actual fail-fast package installation"
            );
            for package in packages {
                assert!(
                    script.split_whitespace().any(|word| word == package),
                    "{distribution} needs {package}"
                );
            }
            let build_name = format!("build-{distribution}-linux");
            assert_eq!(
                task(&overlay, &build_name)["alias"].as_str(),
                Some("build-x64-linux"),
                "official native x64 Linux build"
            );
            assert!(
                include_str!("../README.md").contains(&build_name),
                "README documents {build_name}"
            );
        }
        assert_eq!(
            task(&overlay, "build-x64-linux")["args"],
            toml::Value::try_from(vec![
                "build",
                "--locked",
                "--release",
                "--target",
                "x86_64-unknown-linux-gnu"
            ])
            .expect("Linux arguments"),
            "same locked target on Debian and Arch"
        );
    }

    /// A pinned Windows manifest must supply GTK4 and every enabled SDL companion library.
    #[test]
    fn windows_native_manifest_is_pinned_and_includes_runtime_codecs() {
        let manifest: serde_json::Value = serde_json::from_str(include_str!("../vcpkg.json"))
            .expect("native manifest must parse");
        let baseline = manifest["builtin-baseline"]
            .as_str()
            .expect("pinned registry");
        assert!(
            baseline.len() == 40_usize && baseline.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "full vcpkg commit hash"
        );
        let dependencies = manifest["dependencies"]
            .as_array()
            .expect("native dependencies");
        for name in [
            "gtk",
            "sdl2",
            "sdl2-image",
            "sdl2-ttf",
            "sdl2-mixer",
            "pkgconf",
        ] {
            assert!(
                dependencies
                    .iter()
                    .any(|dependency| dependency.as_str() == Some(name)
                        || dependency["name"].as_str() == Some(name)),
                "native manifest needs {name}"
            );
        }
        let mixer = dependencies
            .iter()
            .find(|dependency| dependency["name"] == "sdl2-mixer")
            .expect("mixer settings");
        assert!(
            mixer["features"]
                .as_array()
                .expect("mixer codecs")
                .iter()
                .any(|feature| feature == "mpg123"),
            "retain MP3 music support"
        );
        let pkgconf = dependencies
            .iter()
            .find(|dependency| dependency["name"] == "pkgconf")
            .expect("host discovery tool");
        assert_eq!(
            pkgconf["host"].as_bool(),
            Some(true),
            "pkgconf runs on the host"
        );
    }
}
