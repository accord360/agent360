"""Build a standalone SDK consumer. No credentials, external network or application state."""
from pathlib import Path
import tempfile, json, subprocess
root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory(prefix="mounted-project-") as tmp:
    crate = Path(tmp)
    (crate / "Cargo.toml").write_text(
        '[package]\nname="mounted-project"\nversion="0.1.0"\nedition="2024"\n'
        '[dependencies]\nagent360-sdk={path=' + json.dumps(str(root / "packages/sdk")) + '}\n[workspace]\n')
    src = crate / "src/agent360_src"
    src.mkdir(parents=True)
    (src / "project.rs").write_text((root / "scripts/fixtures/workspace-project.rs").read_text())
    (crate / "src/main.rs").write_text("mod agent360_src {pub mod project;} fn main(){agent360_src::project::run().unwrap()}")
    subprocess.run(["cargo", "run", "--offline", "--target-dir", root / "target"],cwd=crate,check=True)
