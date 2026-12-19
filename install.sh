#!/bin/sh
# Install or update Backstage on macOS.
#
#   curl -fsSL https://raw.githubusercontent.com/platret/backstage/main/install.sh | sh
#
# Downloads the latest release, verifies its checksum and its Developer ID
# signature, installs Backstage.app into /Applications (where the helper
# account can run it too) and links the `backstage` command into ~/.local/bin.
# A Backstage that is already set up updates itself instead, with backstage update.
#
# Releases are GitHub releases of platret/backstage, each tagged v<version>
# and holding SHA256SUMS and the Backstage-<version>-macos.zip it names.
#
# Environment:
#   BACKSTAGE_VERSION              release to install (default: latest)
#   BACKSTAGE_DOWNLOAD_BASE        another directory holding the zip and SHA256SUMS:
#                              https://, file://, or http:// on this Mac only
#   BACKSTAGE_ALLOW_UNNOTARIZED=1  accept a signed but not notarized build
#   BACKSTAGE_NO_OPEN=1            do not open Backstage when installed
set -eu

SITE="https://github.com/platret/backstage"
IDENTIFIER="com.platret.backstage"
TEAM="9R9YA6B34L"
REQUIREMENT="anchor apple generic and identifier \"$IDENTIFIER\" and certificate 1[field.1.2.840.113635.100.6.2.6] and certificate leaf[field.1.2.840.113635.100.6.1.13] and certificate leaf[subject.OU] = \"$TEAM\""

say() { printf '%s\n' "$*"; }
fail() {
	printf 'backstage install: %s\n' "$*" >&2
	exit 1
}

[ "$(uname -s)" = Darwin ] || fail "Backstage runs on macOS only."
[ "$(id -u)" -ne 0 ] || fail "run this as your own administrator account, not with sudo"

# The helper account runs the app too, so it lives where every account can
# reach it.
target=/Applications
dest="$target/Backstage.app"
installed="$dest/Contents/MacOS/backstage"

# Whether the app at $1 may be replaced: nothing is there, or it is Backstage by
# its bundle id, signed or not. Another app named Backstage is left alone.
replaceable() {
	[ -e "$1" ] || [ -L "$1" ] || return 0
	[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$1/Contents/Info.plist" 2>/dev/null)" = "$IDENTIFIER" ]
}
replaceable "$dest" || fail "another app named Backstage is in $target. Move or rename it, then run this again."

# Whether Backstage was set up on this Mac: a live setup record, setup-<uid>.json.
# Archived records carry a timestamp in their name and do not count.
set_up() {
	for record in "$HOME/Library/Application Support/Backstage"/setup-*.json; do
		uid=${record##*/setup-}
		uid=${uid%.json}
		case $uid in
		'' | *[!0-9]*) ;;
		*) [ -f "$record" ] && return 0 ;;
		esac
	done
	return 1
}

# A Backstage that is set up updates itself: it swaps the app atomically, moves
# the helper, the menu bar and the agent plugins onto the new version, and
# keeps the previous app until that has succeeded.
if [ -x "$installed" ] && set_up; then
	set -- update
	[ -z "${BACKSTAGE_VERSION:-}" ] || set -- "$@" --version "$BACKSTAGE_VERSION"
	[ "${BACKSTAGE_ALLOW_UNNOTARIZED:-}" != 1 ] || set -- "$@" --allow-unnotarized
	say "Backstage is installed and set up; updating it"
	exec "$installed" "$@"
fi

# The command goes in ~/.local/bin/backstage. Only a link into a Backstage.app, a
# link to nothing or nothing at all may be replaced there.
bin="$HOME/.local/bin"
link="$bin/backstage"
if [ -e "$link" ] || [ -L "$link" ]; then
	case $(readlink "$link" 2>/dev/null) in
	*/Backstage.app/*) ;;
	*)
		[ -L "$link" ] && [ ! -e "$link" ] ||
			fail "$link is another program, so it was left alone. Move it aside, then run this again."
		;;
	esac
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/backstage-install.XXXXXX")
staged=""
previous=""
# On any exit, an app swap stopped half way puts the previous app back.
cleanup() {
	if [ -n "$previous" ] && [ -d "$previous" ] && [ ! -e "$dest" ]; then
		mv "$previous" "$dest" || say "Your previous Backstage.app is at $previous"
	fi
	[ -z "$staged" ] || rm -rf "$staged"
	rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

releases="https://github.com/platret/backstage/releases"
if [ -n "${BACKSTAGE_DOWNLOAD_BASE:-}" ]; then
	base=$BACKSTAGE_DOWNLOAD_BASE
elif [ -n "${BACKSTAGE_VERSION:-}" ]; then
	base="$releases/download/v${BACKSTAGE_VERSION#v}"
else
	base="$releases/latest/download"
fi
base=${base%/}
# Over https, from a file:// folder, or over plain http from this Mac only
# (127.0.0.1 or localhost, as a local rehearsal serves releases); backstage
# update accepts the same. Redirects go only to https, and nothing waits
# forever.
case $base in
https://*) protocols='=https' ;;
file://*) protocols='=file' ;;
http://*)
	authority=${base#http://}
	authority=${authority%%/*}
	case $authority in
	127.0.0.1 | localhost) ;;
	127.0.0.1:* | localhost:*)
		case ${authority#*:} in
		'' | *[!0-9]*) fail "plain http is only for this Mac: $base" ;;
		esac
		;;
	*) fail "plain http is only for this Mac: $base" ;;
	esac
	protocols='=http'
	;;
*) fail "releases come over https or from a file:// folder, not $base" ;;
esac
fetch() { # url output
	curl -fsSL --proto "$protocols" --proto-redir =https --connect-timeout 30 --max-time 900 -o "$2" "$1"
}

if [ "$protocols" = '=file' ]; then
	# A folder has no HTTP status: a missing SHA256SUMS means no release.
	fetch "$base/SHA256SUMS" "$work/SHA256SUMS" 2>/dev/null || fail "there is no release at $base"
else
	code=$(curl -sSL --proto "$protocols" --proto-redir =https --connect-timeout 30 --max-time 900 \
		-o "$work/SHA256SUMS" -w '%{http_code}' "$base/SHA256SUMS" 2>/dev/null) || code=000
	case $code in
	200) ;;
	404)
		[ -n "${BACKSTAGE_DOWNLOAD_BASE:-}${BACKSTAGE_VERSION:-}" ] || fail "Backstage has no public release yet. Check $SITE for news."
		fail "there is no release at $base"
		;;
	*) fail "could not reach $base (HTTP $code)" ;;
	esac
fi
name=$(awk 'NR == 1 { print $2 }' "$work/SHA256SUMS")
case $name in
Backstage-*-macos.zip) ;;
*) fail "SHA256SUMS does not name a Backstage archive" ;;
esac
case $name in */*) fail "SHA256SUMS does not name a Backstage archive" ;; esac
fetch "$base/$name" "$work/$name" || fail "could not download $base/$name"

say "Verifying $name"
(cd "$work" && grep "  $name\$" SHA256SUMS | shasum -a 256 -c -s) || fail "checksum mismatch for $name"
ditto -x -k "$work/$name" "$work/unpacked"
app="$work/unpacked/Backstage.app"
[ -d "$app" ] || fail "the archive holds no Backstage.app"
codesign --verify --strict --deep "$app" || fail "the app's signature is invalid"
codesign --verify -R "=$REQUIREMENT" "$app/Contents/MacOS/backstage" ||
	fail "the app is not Backstage signed by its Developer ID"
if ! spctl --assess --type execute "$app" 2>/dev/null; then
	[ "${BACKSTAGE_ALLOW_UNNOTARIZED:-}" = 1 ] ||
		fail "the app is not notarized (BACKSTAGE_ALLOW_UNNOTARIZED=1 accepts it)"
	say "Note: this build is signed but not notarized."
fi

[ -w "$target" ] || fail "Backstage.app goes in /Applications; run this as an administrator"
# Stage beside the destination, then swap by rename: never copy over the
# executable a running helper daemon may be using. The names are reserved
# for this script (backstage uninstall clears them); nothing else beside the app
# is touched.
staged="$target/.Backstage.app.install-$$"
rm -rf "$staged"
ditto "$app" "$staged"
if [ -d "$dest" ]; then
	previous="$target/.Backstage.app.install-previous-$$"
	rm -rf "$previous"
	mv "$dest" "$previous"
fi
mv "$staged" "$dest"
staged=""
if [ -n "$previous" ]; then
	rm -rf "$previous"
	previous=""
fi

mkdir -p "$bin"
ln -sfh "$installed" "$link"

version=$("$installed" --version 2>/dev/null || true)
say "Installed ${version:-Backstage} at $dest"
case ":$PATH:" in
*":$bin:"*) ;;
*) say "Add $bin to your PATH, for example: echo 'export PATH=\"$bin:\$PATH\"' >> ~/.zprofile" ;;
esac
if set_up; then
	# Set up, but the app was gone: the helper still runs the previous
	# executable. Restart the daemon, then the input service, then let setup
	# verify the new build.
	say "Next: backstage restart && backstage start-input && backstage setup --apply"
elif [ -z "${SSH_CONNECTION:-}" ] && [ -z "${BACKSTAGE_NO_OPEN:-}" ]; then
	# The setup window walks the person through the rest.
	say "Opening Backstage to finish setting up (or run backstage init in a terminal)."
	open "$dest" || say "Next: open Backstage from Applications, or run backstage init"
else
	say "Next: open Backstage from Applications, or run backstage init"
fi
