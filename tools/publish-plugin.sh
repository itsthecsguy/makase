#!/usr/bin/env bash
# Puts the plugin folder together: the files in plugin/, one makase binary
# for each processor type at bin/<type>/makase, the license and the preview
# image. plugin/bin/makase is a script that starts the binary for the machine
# it runs on.
#
#   tools/publish-plugin.sh --archive <x86_64 binary> <aarch64 binary> <out.tar.gz>
#       Writes the folder as an archive. The release workflow uses this.
#
#   tools/publish-plugin.sh --dir <x86_64 binary> <aarch64 binary> <directory>
#       Writes the folder into a directory.
#
#   tools/publish-plugin.sh --push <version>
#       Downloads the binaries of release v<version>, checks them against the
#       release's checksum files, and commits the folder to the plugin
#       repository that `omarchy plugin add` clones. The other files come from
#       the release's tag, not from this checkout. Needs gh, signed in.
#
#   tools/publish-plugin.sh --candidate <version> [<branch>]
#       The same commit, pushed to the branch candidate-<version> and not to
#       the default branch, so no installed copy updates to it yet. Point one
#       machine at that branch and run `omarchy plugin update` there. Name a
#       branch to commit on top of it and not on the default branch. A machine
#       that tested an earlier candidate can only update to a commit that
#       follows the one it has.
#
#   tools/publish-plugin.sh --preview <version> <x86_64 binary> <aarch64 binary>
#       A candidate before the release exists, from binaries CI built for a
#       pull request. The other files are those of the commit checked out
#       here. It goes to the branch candidate-<version> too, with
#       "preview" in its commit subject, and --promote refuses it. Once the
#       tag is out, `--candidate <version> candidate-<version>` commits the
#       release's binaries on top of it.
#
#   tools/publish-plugin.sh --promote <version>
#       Makes the tested candidate the release: fast-forwards the default
#       branch to that very commit, tags it and deletes the candidate branch.
set -euo pipefail
cd "$(dirname "$0")/.."

SOURCE_REPO="itsthecsguy/makase"
PLUGIN_REPO="itsthecsguy/omarchy-makase"

# The running shell remembers each folder it has loaded QML from until it
# restarts. After `omarchy plugin update` it reads the manifest again, but a
# changed file in a folder it knows still comes from memory, and a new file
# there is refused with "File name case mismatch". So through 0.3.0 the old
# text box stayed until `omarchy restart shell`. The QML is therefore
# published in a folder whose name carries a hash of its contents, and the
# manifest points into that folder. Changed QML means a folder the shell has
# never seen, which it reads from disk during the reload.
assemble() { # <x86_64 binary> <aarch64 binary> <dir>
  local x86_64="$1" aarch64="$2" dir="$3" tag
  mkdir -p "$dir/bin/x86_64" "$dir/bin/aarch64" "$dir/i18n"
  cp plugin/README.md "$dir/"
  tag="$(cat plugin/ui/*.qml | shasum -a 256 | cut -c1-8)"
  mkdir -p "$dir/ui-$tag"
  cp plugin/ui/*.qml "$dir/ui-$tag/"
  sed "s|\"ui/|\"ui-$tag/|" plugin/manifest.json > "$dir/manifest.json"
  [ "$(grep -c "\"ui-$tag/" "$dir/manifest.json")" = "$(grep -c '"ui/' plugin/manifest.json)" ] || { echo "manifest.json entry points were not rewritten" >&2; exit 1; }
  cp plugin/i18n/*.json "$dir/i18n/"
  cp LICENSE NOTICE "$dir/"
  if [ -f media/preview.png ]; then cp media/preview.png "$dir/preview.png"; fi
  install -m 755 plugin/bin/makase "$dir/bin/makase"
  install -m 755 "$x86_64" "$dir/bin/x86_64/makase"
  install -m 755 "$aarch64" "$dir/bin/aarch64/makase"
}

# The files `assemble` takes, as a commit has them. The checkout may hold work
# that no release has, and the binaries were built without it.
files_of() { # <commit> <version> <dir> <what to call the commit>
  mkdir -p "$3"
  git archive "$1" plugin LICENSE NOTICE media/preview.png | tar -xf - -C "$3"
  grep -q "\"version\": \"$2\"" "$3/plugin/manifest.json" || { echo "plugin/manifest.json is not at $2 in $4" >&2; exit 1; }
}

case "${1:-}" in
  --archive)
    out="${4:?output file}"
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    assemble "${2:?x86_64 binary}" "${3:?aarch64 binary}" "$work/io.github.itsthecsguy.makase"
    tar -C "$work" -czf "$out" io.github.itsthecsguy.makase
    echo "Wrote $out"
    ;;
  --promote)
    version="${2:?version, such as 0.2.0}"
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    gh repo clone "$PLUGIN_REPO" "$work/repo" -- -q
    git -C "$work/repo" fetch -q origin "candidate-$version"
    # A preview holds binaries no release attached. Only a commit made from
    # the release's own files may become the release.
    [ "$(git -C "$work/repo" log -1 --format=%s FETCH_HEAD)" = "Makase $version" ] || { echo "The head of candidate-$version is not a candidate made from release v$version. Run: tools/publish-plugin.sh --candidate $version candidate-$version" >&2; exit 1; }
    # --ff-only refuses anything but the default branch plus new commits.
    git -C "$work/repo" merge -q --ff-only FETCH_HEAD
    git -C "$work/repo" tag "v$version"
    git -C "$work/repo" push -q origin HEAD "v$version"
    git -C "$work/repo" push -q origin --delete "candidate-$version"
    echo "Promoted $(git -C "$work/repo" rev-parse --short HEAD) to https://github.com/$PLUGIN_REPO as $version"
    ;;
  --push | --candidate)
    mode="$1"
    version="${2:?version, such as 0.2.0}"
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    # The tag on GitHub, which the release was built from.
    git fetch -q "https://github.com/$SOURCE_REPO" "refs/tags/v$version"
    files_of FETCH_HEAD "$version" "$work/source" "the tag v$version on GitHub"
    gh release download "v$version" -R "$SOURCE_REPO" -D "$work/release" -p 'makase-*-linux' -p 'makase-*-linux.sha256'
    (cd "$work/release" && shasum -a 256 -c makase-x86_64-linux.sha256 && shasum -a 256 -c makase-aarch64-linux.sha256)
    gh repo clone "$PLUGIN_REPO" "$work/repo" -- -q
    if [ "$mode" = --candidate ] && [ -n "${3:-}" ]; then
      git -C "$work/repo" fetch -q origin "$3"
      git -C "$work/repo" checkout -q --detach FETCH_HEAD
    fi
    # Commit as whoever commits to the source repository.
    git -C "$work/repo" config user.name "$(git config user.name)"
    git -C "$work/repo" config user.email "$(git config user.email)"
    # Start from an empty tree so a file dropped from plugin/ goes away here too.
    git -C "$work/repo" rm -rq --ignore-unmatch .
    (cd "$work/source"; assemble "$work/release/makase-x86_64-linux" "$work/release/makase-aarch64-linux" "$work/repo")
    git -C "$work/repo" add -A
    # A preview may hold these very files. --promote still needs a commit that
    # says they are the release's.
    if git -C "$work/repo" diff --cached --quiet && { [ "$mode" = --push ] || [ "$(git -C "$work/repo" log -1 --format=%s)" = "Makase $version" ]; }; then
      echo "The plugin repository already has $version."
      exit 0
    fi
    git -C "$work/repo" commit -q --allow-empty -m "Makase $version" \
      -m "Built from https://github.com/$SOURCE_REPO at v$version. bin/x86_64/makase is that release's makase-x86_64-linux, sha256 $(cut -d' ' -f1 "$work/release/makase-x86_64-linux.sha256"). bin/aarch64/makase is its makase-aarch64-linux, sha256 $(cut -d' ' -f1 "$work/release/makase-aarch64-linux.sha256")."
    if [ "$mode" = --candidate ]; then
      git -C "$work/repo" push -q --force origin "HEAD:refs/heads/candidate-$version"
      echo "Pushed $(git -C "$work/repo" rev-parse --short HEAD) to the branch candidate-$version of https://github.com/$PLUGIN_REPO"
      exit 0
    fi
    git -C "$work/repo" tag "v$version"
    git -C "$work/repo" push -q origin HEAD "v$version"
    echo "Pushed $version to https://github.com/$PLUGIN_REPO"
    ;;
  --preview)
    version="${2:?version, such as 0.2.0}"
    x86_64="$(realpath "${3:?x86_64 binary}")" aarch64="$(realpath "${4:?aarch64 binary}")"
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    files_of HEAD "$version" "$work/source" "the commit checked out here, $(git rev-parse --short HEAD). Changes that are not committed do not count"
    gh repo clone "$PLUGIN_REPO" "$work/repo" -- -q
    git -C "$work/repo" config user.name "$(git config user.name)"
    git -C "$work/repo" config user.email "$(git config user.email)"
    git -C "$work/repo" rm -rq --ignore-unmatch .
    (cd "$work/source"; assemble "$x86_64" "$aarch64" "$work/repo")
    git -C "$work/repo" add -A
    git -C "$work/repo" commit -q -m "Makase $version preview" \
      -m "Built by CI from https://github.com/$SOURCE_REPO at $(git rev-parse HEAD), before the release. bin/x86_64/makase has sha256 $(shasum -a 256 "$x86_64" | cut -d' ' -f1). bin/aarch64/makase has sha256 $(shasum -a 256 "$aarch64" | cut -d' ' -f1)."
    git -C "$work/repo" push -q --force origin "HEAD:refs/heads/candidate-$version"
    echo "Pushed $(git -C "$work/repo" rev-parse HEAD) to the branch candidate-$version of https://github.com/$PLUGIN_REPO"
    ;;
  --dir)
    assemble "${2:?x86_64 binary}" "${3:?aarch64 binary}" "${4:?directory}"
    ;;
  *)
    sed -n '2,37p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
    ;;
esac
