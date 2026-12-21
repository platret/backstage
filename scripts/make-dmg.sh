#!/bin/sh
# Puts Backstage.app in the disk image people download:
#
#   scripts/make-dmg.sh target/dist/Backstage.app target/dist/Backstage.dmg
#
# The window's picture is scripts/dmg/backdrop.png, drawn by the app itself:
# scripts/make-dmg.sh --draw redraws it after a change to InstallerBackdrop.
#
# Environment:
#   SIGN_IDENTITY   signs the image with this Developer ID identity
#   NOTARY_PROFILE  then notarizes and staples it with this notarytool profile
set -eu

fail() {
	printf 'make-dmg: %s\n' "$*" >&2
	exit 1
}

here=$(cd "$(dirname "$0")" && pwd)
art="$here/dmg"

if [ "${1:-}" = --draw ]; then
	renders=$(mktemp -d "${TMPDIR:-/tmp}/backstage-dmg.XXXXXX")
	trap 'rm -rf "$renders"' EXIT
	node "$here/render-app.mjs" "$renders" --only onboarding --appearance light
	cp "$renders/light/onboarding/13-installer.png" "$art/backdrop@2x.png"
	sips -s dpiWidth 144 -s dpiHeight 144 "$art/backdrop@2x.png" >/dev/null
	sips -z 460 720 -s dpiWidth 72 -s dpiHeight 72 "$art/backdrop@2x.png" --out "$art/backdrop.png" >/dev/null
	exit 0
fi

[ $# -eq 2 ] || fail "usage: scripts/make-dmg.sh Backstage.app Backstage.dmg"
app=${1%/}
dmg=$2
[ -d "$app" ] || fail "there is no app at $app"
command -v uvx >/dev/null || fail "uvx is required: brew install uv"
codesign --verify --strict --deep "$app" || fail "the app's signature is invalid"

rm -f "$dmg"
uvx --quiet --from dmgbuild==2.0.0 dmgbuild \
	-s "$art/settings.py" -D "app=$app" -D "art=$art" Backstage "$dmg" >/dev/null
[ -f "$dmg" ] || fail "dmgbuild wrote no $dmg"

if [ -n "${SIGN_IDENTITY:-}" ]; then
	codesign --force --timestamp --sign "$SIGN_IDENTITY" "$dmg"
fi
if [ -n "${NOTARY_PROFILE:-}" ]; then
	xcrun notarytool submit "$dmg" --keychain-profile "$NOTARY_PROFILE" --wait
	xcrun stapler staple "$dmg"
fi
printf '%s\n' "$dmg"
