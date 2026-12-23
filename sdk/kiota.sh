# Kiota for every library under sdk/ that it generates: one pinned version, checked against the SHA-256 of its release
# before it is unpacked, and one way to run it, so that the libraries cannot drift apart. Sourced by
# sdk/<language>/generate.sh, never run on its own:
#
#   . "$(dirname "$0")/../kiota.sh"
#   kiota_generate <language dir> <output, relative to it> [--check] -- <kiota generate options>
#
# kiota_generate runs `kiota generate --openapi ../contract/openapi.json --output <output> --clean-output <options>`
# from the language's directory. With --check it generates into a scratch copy of the same layout and fails when the
# result differs from what is committed.
#
# Kiota is fetched once into $KIOTA_CACHE (default ~/.cache/qloudpulse/kiota-<version>-<platform>). On macOS on Apple
# silicon and on Linux x86-64 only, the two places it runs: a maintainer's Mac and the CI runner.
#
# To move to another version of Kiota, change the version and both sums together, from the release's assets
# (https://api.github.com/repos/microsoft/kiota/releases/tags/v<version>, each asset's "digest"), and regenerate every
# library. A version that changes generated names is a new major version of each library it changes.

KIOTA_VERSION=1.40.0
KIOTA_SHA256_OSX_ARM64=d70721400ae7c6b7c3f4f5614f22ea9262a1e72028a8708ee775bbbede094543
KIOTA_SHA256_LINUX_X64=447797aa669a084cf5b18e6d5d96b6d59d43f93d10f30a2c450635cd4e864152

# The routes of offline collection: qloudpulse-collect calls them, a company's own code does not.
KIOTA_EXCLUDE_PATHS=(
  --exclude-path /v1/collection-bundles
  --exclude-path /v1/collect-setup-progress
  --exclude-path /v1/collect-source-access
  --exclude-path /v1/collect-source-schedule
  --exclude-path /v1/collect-source-setup
  --exclude-path '/v1/collection-sources/{sourceId}'
)

kiota_binary() {
  local platform sha256 cache zip actual
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) platform=osx-arm64; sha256=$KIOTA_SHA256_OSX_ARM64 ;;
    Linux-x86_64) platform=linux-x64; sha256=$KIOTA_SHA256_LINUX_X64 ;;
    *) echo "kiota: no pinned Kiota for $(uname -s)-$(uname -m)" >&2; return 1 ;;
  esac
  cache=${KIOTA_CACHE:-$HOME/.cache/qloudpulse/kiota-$KIOTA_VERSION-$platform}
  if [ ! -x "$cache/kiota" ]; then
    mkdir -p "$cache"
    zip=$cache/$platform.zip
    curl -fsSL --proto '=https' --tlsv1.2 -o "$zip" \
      "https://github.com/microsoft/kiota/releases/download/v$KIOTA_VERSION/$platform.zip" >&2
    actual=$( (command -v sha256sum >/dev/null && sha256sum "$zip" || shasum -a 256 "$zip") | cut -d' ' -f1)
    [ "$actual" = "$sha256" ] || { rm -f "$zip"; echo "kiota: $platform.zip does not match its SHA-256" >&2; return 1; }
    unzip -q -o "$zip" -d "$cache" >&2
    rm -f "$zip"
    chmod 755 "$cache/kiota"
  fi
  echo "$cache/kiota"
}

kiota_generate() {
  local dir=$1 out=$2 check=false
  shift 2
  if [ "${1:-}" = --check ]; then check=true; shift; fi
  [ "${1:-}" = -- ] && shift
  local name contract kiota root scratch
  name=$(basename "$dir")
  contract=$dir/../contract/openapi.json
  [ -f "$contract" ] || { echo "generate: no contract at $contract" >&2; return 1; }
  kiota=$(kiota_binary) || return 1

  # Kiota sends usage telemetry to Microsoft unless told not to. It also asks GitHub for a newer version of itself on
  # every run and cannot be told not to from here; offline that prints "Unable to check for updates", harmlessly.
  export KIOTA_CLI_TELEMETRY_OPTOUT=true
  # Kiota (.NET) takes its culture from the locale, and the culture changes the contract hash in kiota-lock.json: a
  # Mac set to Sweden's region writes a different descriptionHash than Linux. en_US makes them agree, and leaves the
  # generated code as Linux makes it; invariant culture (DOTNET_SYSTEM_GLOBALIZATION_INVARIANT) would not, since it
  # sorts declarations differently.
  export LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8

  # kiota-lock.json records the contract by its path relative to the output, so --check generates into a copy of the
  # same layout (sdk/contract/openapi.json beside sdk/<language>), and --output is always relative.
  root=$dir
  if $check; then
    scratch=$(mktemp -d "${TMPDIR:-/tmp}/generate.XXXXXX")
    # shellcheck disable=SC2064 # the path is fixed now, on purpose
    trap "rm -rf '$scratch'" EXIT
    mkdir -p "$scratch/sdk/contract" "$scratch/sdk/$name"
    cp "$contract" "$scratch/sdk/contract/openapi.json"
    root=$scratch/sdk/$name
  fi

  (cd "$root" && "$kiota" generate --openapi ../contract/openapi.json --output "$out" --clean-output \
    --log-level Warning "${KIOTA_EXCLUDE_PATHS[@]}" "$@") || return 1
  # Kiota's own log of the run, which names this machine's paths.
  rm -f "$root/$out/.kiota.log"

  if $check; then
    # .claude: the empty marker folders a Claude Code sandbox leaves where it worked; Kiota never writes one.
    if ! diff -r -x .claude "$dir/$out" "$root/$out" >"$scratch/diff"; then
      head -100 "$scratch/diff" >&2
      echo "generate: sdk/$name/$out is not what Kiota $KIOTA_VERSION makes from sdk/contract/openapi.json; run sdk/$name/generate.sh and commit the result" >&2
      return 1
    fi
    echo "generate: sdk/$name/$out is what Kiota $KIOTA_VERSION makes from sdk/contract/openapi.json"
  fi
}
