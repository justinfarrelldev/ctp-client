"""Run the real Bash entry point with all mutating/external operations stubbed."""
from pathlib import Path
import subprocess
import unittest


class CommandTests(unittest.TestCase):
    """No Docker daemon, builds, downloads, sudo, or output file writes in tests."""

    def run_command(self, architecture, status="0"):
        """Feed Bash mock functions; only read-only cd/pwd/source touch real paths."""
        script = r'''
docker() {
  printf 'MOCK docker %s\n' "$*" >&2
  case "$1" in
    create) printf 'mock-container\n' ;;
    inspect) printf '%s\n' "$MOCK_STATUS" ;;
    info|build|start|cp|rm) return 0 ;;
    *) return 99 ;;
  esac
}
mkdir() { printf 'MOCK mkdir %s\n' "$*" >&2; }
git() { printf 'mock-revision\n'; }
sudo() { printf 'UNEXPECTED sudo\n' >&2; return 99; }
export MOCK_STATUS="$3"
source "$1" "$2"
'''
        return subprocess.run(
            ["bash", "-c", script, "test", str(Path(__file__).with_name("build.sh")), architecture, status],
            text=True, capture_output=True, check=False,
        )

    def test_success_uses_isolated_source_and_copies_only_completed_outputs(self):
        result = self.run_command("x86")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("--build-arg ARCH=x86", result.stderr)
        self.assertIn("target=/src,readonly", result.stderr)
        self.assertIn("type=volume,target=/work", result.stderr)
        self.assertIn("MOCK docker cp mock-container:/out/.", result.stderr)
        self.assertIn("MOCK docker rm -fv mock-container", result.stderr)
        self.assertNotIn("UNEXPECTED", result.stderr)

    def test_container_failure_is_propagated_even_if_docker_start_returns_success(self):
        result = self.run_command("x64", "17")
        self.assertEqual(result.returncode, 17, result.stderr)
        self.assertNotIn("MOCK docker cp", result.stderr)
        self.assertIn("MOCK docker rm -fv mock-container", result.stderr)

    def test_git_checkout_keeps_container_scripts_lf_even_on_windows(self):
        attributes = Path(__file__).with_name(".gitattributes").read_text()
        self.assertIn("* text eol=lf", attributes)
        self.assertIn("launch.cmd text eol=crlf", attributes)

    def test_windows_bootstrap_has_signed_official_download_without_winget(self):
        script = Path(__file__).with_name("build.ps1").read_text()
        for requirement in ["https://desktop.docker.com/win/main/amd64/", "Get-AuthenticodeSignature", "Start-Process", "--backend=wsl-2"]:
            self.assertIn(requirement, script)
        self.assertNotIn("throw 'Install Windows App Installer", script)

    def test_invalid_architecture_fails_before_any_external_work(self):
        result = self.run_command("arm64")
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertNotIn("MOCK docker", result.stderr)


if __name__ == "__main__":
    unittest.main()
