"""Fileless packaging regressions: no downloads, subprocesses, or disk mutation."""
import io
import unittest
from pathlib import PurePosixPath
from unittest.mock import MagicMock, patch
import zipfile

from package import dependency_closure, parse_imports, archive_name, imports_from_pe, write_zip
import package


class PackageTests(unittest.TestCase):
    """Exercise the actual dependency policy with injected PE import tables."""

    def test_imports_are_case_insensitive_and_transitive_with_cycles(self):
        tables = {
            "ctp-client.exe": ["SDL2.DLL", "KERNEL32.dll"],
            "sdl2.dll": ["Codec.dll"],
            "codec.dll": ["SDL2.dll", "api-ms-win-core-synch-l1-2-0.dll"],
        }
        available = {name: PurePosixPath(name) for name in tables}
        self.assertEqual(
            dependency_closure([available["ctp-client.exe"]], available,
                               lambda path: tables[str(path)]),
            {PurePosixPath(name) for name in tables},
        )

    def test_windows_spool_driver_is_os_but_arbitrary_drivers_are_not(self):
        entry = PurePosixPath("gtk.dll")
        self.assertEqual(dependency_closure([entry], {}, lambda _path: ["WINSPOOL.DRV", "d3d9.dll", "avicap32.dll", "bcryptprimitives.dll", "pdh.dll", "wldap32.dll"]), {entry})
        with self.assertRaisesRegex(ValueError, "unknown.drv"):
            dependency_closure([entry], {}, lambda _path: ["unknown.drv"])

    def test_unresolved_non_system_dll_fails_not_silently_omitted(self):
        with self.assertRaisesRegex(ValueError, "missing-codec.dll"):
            dependency_closure([PurePosixPath("client.exe")], {},
                               lambda _path: ["missing-codec.dll"])

    def test_objdump_import_parser_handles_spaces_crlf_and_duplicates(self):
        self.assertEqual(parse_imports("\tDLL Name: GTK-4-1.dll\r\n  DLL Name: GTK-4-1.dll\nnoise"),
                         {"gtk-4-1.dll"})
        self.assertEqual(parse_imports("no imports"), set())

    def test_archive_names_are_portable_and_cannot_escape_bundle(self):
        self.assertEqual(archive_name(PurePosixPath("bin/ctp-client.exe")),
                         "ctp-client-windows/bin/ctp-client.exe")
        for path in ["../secret", "/absolute", "bin/../../secret", "C:/secret", "bin/a\\b"]:
            with self.subTest(path=path), self.assertRaises(ValueError):
                archive_name(PurePosixPath(path))

    def test_missing_rust_sources_cannot_silently_produce_unlicensed_bundle(self):
        directory = MagicMock()
        directory.glob.return_value = []
        with self.assertRaisesRegex(ValueError, "Rust dependency sources missing"):
            package.rust_crates(directory)
        directory.glob.return_value = [PurePosixPath("index/mock-1.0")]
        self.assertEqual(package.rust_crates(directory), [PurePosixPath("index/mock-1.0")])

    def test_rust_notice_names_include_both_dual_license_texts(self):
        for name in ["LICENSE", "LICENSE-MIT", "LICENSE-APACHE", "COPYING.txt", "NOTICE", "copyright", "Cargo.toml"]:
            self.assertTrue(package.is_notice(name), name)
        for name in ["src", "build.rs", "lib.rs", "README.md"]:
            self.assertFalse(package.is_notice(name), name)

    def test_pe_inspection_rejects_wrong_architecture_and_propagates_tool_failure(self):
        with patch("package.subprocess.check_output", return_value="file format pei-i386\nDLL Name: KERNEL32.dll"):
            self.assertEqual(imports_from_pe("mock.exe", "i686-w64-mingw32"), {"kernel32.dll"})
            with self.assertRaisesRegex(ValueError, "pei-x86-64"):
                imports_from_pe("mock.exe", "x86_64-w64-mingw32")
        with patch("package.subprocess.check_output", side_effect=OSError("mock objdump failure")):
            with self.assertRaises(OSError):
                imports_from_pe("mock.exe", "x86_64-w64-mingw32")

    def test_schema_compilation_requires_input_and_propagates_failure(self):
        directory = MagicMock()
        directory.glob.return_value = []
        with patch("package.subprocess.run") as run:
            with self.assertRaisesRegex(ValueError, "schemas missing"):
                package.compile_schemas(directory)
            run.assert_not_called()
        directory.glob.return_value = ["mock.gschema.xml"]
        with patch("package.subprocess.run") as run:
            package.compile_schemas(directory)
            run.assert_called_once_with(["glib-compile-schemas", "--strict", str(directory)], check=True)
        with patch("package.subprocess.run", side_effect=OSError("mock schema failure")):
            with self.assertRaises(OSError):
                package.compile_schemas(directory)

    def test_zip_has_stable_metadata_and_real_bytes_without_disk_io(self):
        root = MagicMock()
        path = MagicMock()
        path.is_symlink.return_value = False
        path.is_file.return_value = True
        path.relative_to.return_value = PurePosixPath("bin/mock.exe")
        path.open.return_value = io.BytesIO(b"mock PE bytes")
        root.rglob.return_value = [path]
        output = io.BytesIO()
        write_zip(root, output)
        with zipfile.ZipFile(output) as archive:
            entry = archive.infolist()[0]
            self.assertEqual(entry.filename, "ctp-client-windows/bin/mock.exe")
            self.assertEqual(entry.date_time, (1980, 1, 1, 0, 0, 0))
            self.assertEqual(archive.read(entry), b"mock PE bytes")
        path.is_symlink.return_value = True
        with self.assertRaisesRegex(ValueError, "symlink"):
            write_zip(root, io.BytesIO())


if __name__ == "__main__":
    unittest.main()
