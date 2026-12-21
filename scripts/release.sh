#!/bin/sh
# Release Backstage as a GitHub release, where install.sh and backstage update
# download it.
#
#   scripts/release.sh 0.2.0
#
# Sets the version in Cargo.toml and Cargo.lock (committing the bump when it
# changes), runs the checks, builds, signs, notarizes and staples Backstage.app
# with cargo xtask dist and Backstage.dmg around it with scripts/make-dmg.sh,
# then tags v<version>, pushes main and the tag, publishes the image, the zip
# and SHA256SUMS, and points the Homebrew cask in platret/homebrew-tap at the
# new release. Releases are cut from a clean main that matches origin/main.
#
# Environment:
#   SIGN_IDENTITY   Developer ID Application identity
#                   (default: Developer ID Application: Alexandre Platret (9R9YA6B34L))
#   NOTARY_PROFILE  notarytool keychain profile (default: backstage-notary)
set -eu

identity=${SIGN_IDENTITY:-"Developer ID Application: Alexandre Platret (9R9YA6B34L)"}
profile=${NOTARY_PROFILE:-backstage-notary}
repo="platret/backstage"
releases="https://github.com/$repo/releases"
tap="platret/homebrew-tap"

step() { printf '\n> %s\n' "$*"; }
fail() {
	printf 'release: %s\n' "$*" >&2
	exit 1
}

# A build that trusts a local team is for testing only.
[ -z "${BACKSTAGE_LOCAL_TEAM:-}" ] || fail "unset BACKSTAGE_LOCAL_TEAM: it is for local test builds"

version=${1:-}
[ $# -eq 1 ] || fail "usage: scripts/release.sh X.Y.Z"
expr "$version" : '[0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*$' >/dev/null ||
	fail "the version must be plain numbers such as 0.2.0, not $version"
tag="v$version"
cd "$(dirname "$0")/.."

command -v uvx >/dev/null || fail "uvx is required for the disk image: brew install uv"

# The toolchain rust-toolchain.toml pins, with both Mac targets, ahead of any
# other cargo on PATH (Homebrew's ignores the pin and has no x86_64 library).
command -v rustup >/dev/null || fail "rustup is required for the pinned toolchain"
PATH="$(dirname "$(rustup which cargo)"):$PATH"

step "Preflight"
[ "$(git rev-parse --abbrev-ref HEAD)" = main ] || fail "release from main"
[ -z "$(git status --porcelain)" ] || fail "commit or stash your changes first"
git fetch -q origin main
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] ||
	fail "main differs from origin/main; pull or push first"
! git rev-parse -q --verify "refs/tags/$tag" >/dev/null || fail "$tag already exists"
gh auth status >/dev/null 2>&1 || fail "gh is not signed in; run gh auth login"
case $(gh repo view "$tap" --json viewerPermission --jq .viewerPermission 2>/dev/null) in
ADMIN | MAINTAIN | WRITE) ;;
*) fail "you cannot push to $tap, whose cask this release updates" ;;
esac
security find-identity -v -p codesigning | grep -qF "\"$identity\"" ||
	fail "the keychain has no signing identity named $identity"
xcrun notarytool history --keychain-profile "$profile" >/dev/null 2>&1 ||
	fail "no notarytool profile named $profile; store it with xcrun notarytool store-credentials"

# Backstage refuses a bundled plugin whose manifest names another version.
manifests="agents/backstage/.claude-plugin/plugin.json agents/backstage/.codex-plugin/plugin.json agents/backstage/.cursor-plugin/plugin.json"
current=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
if [ "$current" != "$version" ]; then
	step "Setting the version to $version"
	sed -i '' "s/^version = \"$current\"$/version = \"$version\"/" Cargo.toml
	# shellcheck disable=SC2086
	sed -i '' "s/\"version\": \"$current\"/\"version\": \"$version\"/" $manifests
	cargo update --workspace --offline --quiet
	# shellcheck disable=SC2086
	git commit -q -m "chore: release $version" Cargo.toml Cargo.lock $manifests
fi

step "Checks"
npm ci --silent
scripts/check.sh

step "Building, signing and notarizing"
cargo xtask dist --sign "$identity" --notarize "$profile"
dist=target/dist
zip="$dist/Backstage-$version-macos.zip"
[ -f "$zip" ] || fail "cargo xtask dist wrote no $zip"

# The checks install.sh makes, on the archive people download.
step "Checking the archive"
work=$(mktemp -d "${TMPDIR:-/tmp}/backstage-release.XXXXXX")
trap 'rm -rf "$work"' EXIT
(cd "$dist" && shasum -a 256 -c -s SHA256SUMS) || fail "SHA256SUMS does not match $zip"
awk -v name="Backstage-$version-macos.zip" '$2 == name { print $1 }' "$dist/SHA256SUMS" | grep -qx '[0-9a-f]\{64\}' ||
	fail "SHA256SUMS has no checksum for Backstage-$version-macos.zip"
ditto -x -k "$zip" "$work"
codesign --verify --strict --deep "$work/Backstage.app" || fail "the app's signature is invalid"
spctl --assess --type execute "$work/Backstage.app" || fail "the app is not notarized"
built=$("$work/Backstage.app/Contents/MacOS/backstage" --version | awk '{ print $NF }')
[ "$built" = "$version" ] || fail "the app says $built, not $version"

step "Building the disk image"
dmg="$dist/Backstage.dmg"
SIGN_IDENTITY="$identity" NOTARY_PROFILE="$profile" scripts/make-dmg.sh "$dist/Backstage.app" "$dmg"
xcrun stapler validate -q "$dmg" || fail "the disk image has no notarization ticket"
spctl --assess --type open --context context:primary-signature "$dmg" || fail "the disk image is not notarized"
(cd "$dist" && shasum -a 256 Backstage.dmg >>SHA256SUMS)
head -1 "$dist/SHA256SUMS" | grep -q "  Backstage-$version-macos.zip\$" || fail "SHA256SUMS must name the zip first: install.sh and backstage update read its first line"

step "Publishing $tag"
previous=$(git describe --tags --abbrev=0 2>/dev/null || true)
{
	printf '## Install\n\nOpen [Backstage.dmg](%s/download/%s/Backstage.dmg) and drag Backstage into Applications.\n\n' "$releases" "$tag"
	printf 'Or in a terminal:\n\n```sh\ncurl -fsSL https://raw.githubusercontent.com/platret/backstage/main/install.sh | sh\n```\n\n'
	printf 'Or with Homebrew:\n\n```sh\nbrew trust platret/tap && brew install --cask platret/tap/backstage\n```\n\n'
	printf 'Requires macOS 14 or later. An installed Backstage updates with `backstage update`.\n\n## Changes\n\n'
	# The version's section of CHANGELOG.md, when it has one.
	if grep -q "^## \[$version\]" CHANGELOG.md 2>/dev/null; then
		awk -v head="## [$version]" 'index($0, head) == 1 { on = 1; next } on && /^## / { exit } on' CHANGELOG.md
	elif [ -n "$previous" ]; then
		git log --no-merges --pretty='- %s' "$previous..HEAD"
	else
		echo "The first release."
	fi
} >"$work/notes.md"
git tag -a "$tag" -m "Backstage $version"
git push -q origin main "$tag"
gh release create "$tag" "$dmg" "$zip" "$dist/SHA256SUMS" --repo "$repo" --verify-tag \
	--title "Backstage $version" --notes-file "$work/notes.md"

step "Updating the Homebrew cask"
scripts/update-cask.sh "$version" ||
	fail "$tag is published, but the cask was not updated; retry with scripts/update-cask.sh $version"

step "Checking the download"
if curl -fsSL "$releases/latest/download/SHA256SUMS" | grep -q "Backstage-$version-macos.zip"; then
	echo "$releases/latest/download serves $version"
else
	echo "warning: $releases/latest/download does not serve $version yet; a private repository serves nothing"
fi
curl -fsSL -o "$work/Backstage.dmg" "$releases/latest/download/Backstage.dmg" && cmp -s "$work/Backstage.dmg" "$dmg" ||
	echo "warning: $releases/latest/download/Backstage.dmg is not this release's disk image"
curl -fsSL https://raw.githubusercontent.com/platret/backstage/main/install.sh | cmp -s - install.sh ||
	echo "warning: main's install.sh differs from this one"
echo "Released: $releases/tag/$tag"
