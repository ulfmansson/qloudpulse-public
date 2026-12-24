#!/usr/bin/env bash
# Generates src/apis/, src/models/ and src/problem_types.rs from sdk/contract/openapi.json. The first two come from
# OpenAPI Generator's `rust` generator, pinned to one version and checked against the SHA-256 of its jar before it
# runs; the third, the `type` URIs of the contract's components.x-problems as constants, from this script. All three
# are committed and never edited by hand: what the generator gets wrong is fixed in the contract, in the options
# below, or in the layer beside them (src/client.rs, src/problems.rs).
#
#   sdk/rust/generate.sh           regenerate
#   sdk/rust/generate.sh --check   regenerate into a scratch directory and fail if it differs from what is committed
#
# Needs Java 17 or later ($JAVA, else `java` on PATH), python3 and curl. The jar is fetched once from Maven Central
# into $OPENAPI_GENERATOR_CACHE (default ~/.cache/qloudpulse/openapi-generator-<version>).
#
# To move to another version, change the version and the sum together. The sum is the jar's SHA-256; Maven Central
# publishes its SHA-1 beside it (<jar>.sha1), so check that the jar you hash also matches that. A version that changes
# generated names is a new major version of the crate.
#
# The command, as this script runs it on the filtered copy of the contract:
#
#   java -jar openapi-generator-cli-7.28.0.jar generate -i openapi.json -g rust -o <out> \
#     --additional-properties=packageName=qloudpulse-api,library=reqwest,supportAsync=true,avoidBoxedModels=true,supportMiddleware=true,useChrono=false
#
# supportMiddleware makes the configured client a reqwest-middleware client, so that the layer can retry a 429 and
# read Deprecation and Sunset on every answer. useChrono=false makes dates and date-times strings, as the contract
# sends them (ISO 8601): chrono is unmaintained, and a date type in the generated models would be part of the crate's
# API. Parse them with the date library you use (jiff, time, chrono).
set -euo pipefail

GENERATOR_VERSION=7.28.0
GENERATOR_SHA256=5790e99b92fb0d3c423aebe524222fbb7b835e7088bafcc4f241f93f73845b00 # SHA-1 a10cb96f3df8ce586151cb1dc8d6b00d566a0a8a
GENERATOR_URL=https://repo1.maven.org/maven2/org/openapitools/openapi-generator-cli/$GENERATOR_VERSION/openapi-generator-cli-$GENERATOR_VERSION.jar
PROPERTIES=packageName=qloudpulse-api,library=reqwest,supportAsync=true,avoidBoxedModels=true,supportMiddleware=true,useChrono=false

here=$(cd "$(dirname "$0")" && pwd)
contract=$here/../contract/openapi.json

check=false
case "${1:-}" in
  --check) check=true ;;
  "") ;;
  *) echo "usage: $0 [--check]" >&2; exit 2 ;;
esac

[ -f "$contract" ] || { echo "generate: no contract at $contract" >&2; exit 1; }

java=${JAVA:-java}
"$java" -version >/dev/null 2>&1 || { echo "generate: no Java; set JAVA to a Java 17 or later" >&2; exit 1; }

cache=${OPENAPI_GENERATOR_CACHE:-$HOME/.cache/qloudpulse/openapi-generator-$GENERATOR_VERSION}
jar=$cache/openapi-generator-cli-$GENERATOR_VERSION.jar
sha256() { (command -v sha256sum >/dev/null && sha256sum "$1" || shasum -a 256 "$1") | cut -d' ' -f1; }
if [ ! -f "$jar" ] || [ "$(sha256 "$jar")" != "$GENERATOR_SHA256" ]; then
  mkdir -p "$cache"
  curl -fsSL --proto '=https' --tlsv1.2 -o "$jar.partial" "$GENERATOR_URL"
  [ "$(sha256 "$jar.partial")" = "$GENERATOR_SHA256" ] \
    || { rm -f "$jar.partial"; echo "generate: $GENERATOR_URL does not match its SHA-256" >&2; exit 1; }
  mv "$jar.partial" "$jar"
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/generate-rust.XXXXXX")
trap 'rm -rf "$work"' EXIT

# The filtered copy: the routes of offline collection are left out (qloudpulse-collect calls them), and with them
# every component that only they use, so no model of theirs is generated.
python3 -I - "$contract" "$work/openapi.json" <<'PY'
import json, sys

src, dst = sys.argv[1], sys.argv[2]
d = json.load(open(src, encoding="utf-8"))
drop = {
    "/v1/collection-bundles",
    "/v1/collect-setup-progress",
    "/v1/collect-source-access",
    "/v1/collect-source-setup",
    "/v1/collection-sources/{sourceId}",
}
# Left out as soon as the contract has it, and not missing before: the app repository adds it, and the contract here
# is copied from there once that has merged. Move it into `drop` then.
drop_when_there = {
    "/v1/collect-source-schedule",
}
missing = drop - d["paths"].keys()
if missing:
    sys.exit(f"generate: not in the contract any more: {sorted(missing)}; update the list in sdk/rust/generate.sh")
for p in drop | (drop_when_there & d["paths"].keys()):
    del d["paths"][p]


def refs(node, out):
    if isinstance(node, dict):
        r = node.get("$ref")
        if isinstance(r, str) and r.startswith("#/components/"):
            _, _, kind, name = r.split("/", 3)
            out.add((kind, name))
        for v in node.values():
            refs(v, out)
    elif isinstance(node, list):
        for v in node:
            refs(v, out)


keep, todo = set(), set()
refs(d["paths"], todo)
while todo:
    k = todo.pop()
    if k in keep:
        continue
    keep.add(k)
    found = set()
    refs(d["components"][k[0]][k[1]], found)
    todo |= found - keep
for kind in ("schemas", "responses", "parameters", "requestBodies", "headers", "examples"):
    section = d["components"].get(kind)
    if isinstance(section, dict):
        for name in list(section):
            if (kind, name) not in keep:
                del section[name]
used = {t for item in d["paths"].values() for op in item.values() if isinstance(op, dict) for t in op.get("tags", [])}
if "tags" in d:
    d["tags"] = [t for t in d["tags"] if t["name"] in used]
with open(dst, "w", encoding="utf-8") as f:
    json.dump(d, f, indent=2, ensure_ascii=False)
    f.write("\n")
PY

# The generator warns that its OpenAPI 3.1 support is beta, and about names it renames; both are expected. Errors
# still stop the script.
"$java" -jar "$jar" generate \
  -i "$work/openapi.json" \
  -g rust \
  -o "$work/out" \
  --additional-properties="$PROPERTIES" \
  >"$work/generator.log" 2>&1 \
  || { cat "$work/generator.log" >&2; echo "generate: OpenAPI Generator failed" >&2; exit 1; }

# The type URIs of components.x-problems, in the contract's order, as constants.
python3 -I - "$contract" "$work/problem_types.rs" <<'PY'
import json, re, sys

d = json.load(open(sys.argv[1], encoding="utf-8"))
problems = d["components"]["x-problems"]
lines = [
    "// Generated by sdk/rust/generate.sh from components.x-problems in sdk/contract/openapi.json. Do not edit.",
    "",
    "//! The `type` of each refusal the contract lists in `components.x-problems`. Tell refusals apart by these, never",
    "//! by `title` or `detail`; a type not listed here may come, and is handled by its `status`.",
    "",
]
names = []
for key, p in problems.items():
    name = re.sub(r"[^A-Za-z0-9]+", "_", key).strip("_").upper()
    names.append(name)
    title = p["title"].replace("\\", "\\\\")
    lines += [f"/// {p['status']} {title}.", f'pub const {name}: &str = "{p["type"]}";', ""]
lines += ["/// Every type above, in the contract's order.", "pub const ALL: &[&str] = &["]
lines += [f"    {n}," for n in names]
lines += ["];", ""]
with open(sys.argv[2], "w", encoding="utf-8") as f:
    f.write("\n".join(lines))
PY

if $check; then
  failed=false
  for part in apis models; do
    if ! diff -r "$here/src/$part" "$work/out/src/$part" >"$work/diff"; then
      head -100 "$work/diff" >&2
      failed=true
    fi
  done
  if ! diff "$here/src/problem_types.rs" "$work/problem_types.rs" >"$work/diff"; then
    head -100 "$work/diff" >&2
    failed=true
  fi
  if $failed; then
    echo "generate: the generated code is not what OpenAPI Generator $GENERATOR_VERSION makes from sdk/contract/openapi.json; run sdk/rust/generate.sh and commit the result" >&2
    exit 1
  fi
  echo "generate: the generated code is what OpenAPI Generator $GENERATOR_VERSION makes from sdk/contract/openapi.json"
  exit 0
fi

rm -rf "$here/src/apis" "$here/src/models"
cp -R "$work/out/src/apis" "$work/out/src/models" "$here/src/"
cp "$work/problem_types.rs" "$here/src/problem_types.rs"
echo "generate: src/apis, src/models and src/problem_types.rs regenerated with OpenAPI Generator $GENERATOR_VERSION"
