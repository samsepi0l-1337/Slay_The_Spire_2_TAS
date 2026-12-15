"""Check project source sizes, the documentation index and code-change documentation."""

import argparse
import re
import subprocess
import sys
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("--base", help="compare tracked code and documentation to this commit")
args = parser.parse_args()
errors = []
source = {".cs", ".rs", ".py", ".sh", ".ps1", ".yml", ".yaml", ".csproj"}


def git_files(*command):
    result = subprocess.check_output(["git", *command, "-z"])
    return {Path(name) for name in result.decode().split("\0") if name}


files = git_files("ls-files", "--cached", "--others", "--exclude-standard")
for path in sorted(files):
    if path.parts[0] == "vendor" or path.suffix not in source | {".md"} or not path.is_file():
        continue
    count = len(path.read_bytes().splitlines())
    if count > 400:
        errors.append(f"{path} has {count} lines. Split the file into units of at most 400 lines.")

index = Path("docs/README.md")
links = set()
for target in re.findall(r"\]\(([^)#]+)(?:#[^)]*)?\)", index.read_text(encoding="utf8")):
    if "://" in target:
        continue
    document = index.parent / target
    if not document.is_file():
        errors.append(f"{index} links to missing {target}. Repair the link or restore the file.")
    links.add(document.resolve())
for document in sorted(files):
    if document.parts[0] == "docs" and document.suffix == ".md" and document != index:
        if document.is_file() and document.resolve() not in links:
            errors.append(f"Add a link to {document} in {index}.")

if args.base:
    changed = git_files("diff", "--name-only", "--no-renames", args.base)
    code = any(p.suffix in source and p.parts[0] != "vendor" for p in changed)
    docs = any(p.suffix == ".md" and (p.parts[0] == "docs" or p == Path("README.md")) for p in changed)
    if code and not docs:
        errors.append("Code changed. Update README.md or the relevant document in docs/.")

if errors:
    sys.exit("\n".join(errors))
