"""Check project source sizes, the documentation index and code-change documentation."""

import argparse
import shutil
import subprocess
import sys
from pathlib import Path
from urllib.parse import unquote, urlsplit

try:
    from markdown_it import MarkdownIt
except ModuleNotFoundError:
    if not shutil.which("uv"):
        sys.exit("Install markdown-it-py with python -m pip install markdown-it-py==4.0.0")
    sys.exit(subprocess.call(["uv", "run", "--no-project", "--with", "markdown-it-py==4.0.0",
                              "python", *sys.argv]))

parser = argparse.ArgumentParser()
parser.add_argument("--base", help="compare tracked code and documentation to this commit")
args = parser.parse_args()
errors = []
source = {".cs", ".rs", ".py", ".sh", ".ps1", ".yml", ".yaml", ".csproj"}


def git_files(*command):
    result = subprocess.check_output(["git", *command, "-z"])
    return {Path(name) for name in result.decode().split("\0") if name}


def production(path):
    if path.parts[0] in {"src", "examples"}:
        return path.suffix == ".rs"
    if path.parts[0] == "bridge" and len(path.parts) >= 3:
        return not path.parts[1].endswith(".Tests") and path.suffix in {".cs", ".csproj"}
    return path.parent == Path("scripts") and path.suffix in {".ps1", ".sh"}


files = git_files("ls-files", "--cached", "--others", "--exclude-standard")
for path in sorted(files):
    if path.parts[0] == "vendor" or path.suffix not in source | {".md"} or not path.is_file():
        continue
    count = len(path.read_bytes().splitlines())
    if count > 400:
        errors.append(f"{path} has {count} lines. Split the file into units of at most 400 lines.")

index = Path("docs/README.md")
links = set()
for block in MarkdownIt().parse(index.read_text(encoding="utf8")):
    for token in block.children or ():
        if token.type != "link_open":
            continue
        url = urlsplit(token.attrGet("href"))
        if url.scheme or url.netloc or not url.path:
            continue
        target = unquote(url.path)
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
    code = any(production(p) for p in changed)
    docs = any(p.suffix == ".md" and (p.parts[0] == "docs" or p == Path("README.md")) for p in changed)
    if code and not docs:
        errors.append("Code changed. Update README.md or the relevant document in docs/.")

if errors:
    sys.exit("\n".join(errors))
