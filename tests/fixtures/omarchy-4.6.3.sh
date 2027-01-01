#!/bin/bash

set -o pipefail

OMARCHY_BIN_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
OMARCHY_SYSTEM_BIN_DIR="${OMARCHY_SYSTEM_BIN_DIR-/usr/bin}"
OMARCHY_PACKAGED_BIN_DIR="${OMARCHY_PACKAGED_BIN_DIR:-/usr/share/omarchy/bin}"
OMARCHY_BIN_DIRS=("$OMARCHY_BIN_DIR")
if [[ -n $OMARCHY_SYSTEM_BIN_DIR && -d $OMARCHY_SYSTEM_BIN_DIR && ! $OMARCHY_SYSTEM_BIN_DIR -ef $OMARCHY_BIN_DIR ]] &&
  OMARCHY_SYSTEM_BIN_DIR=$(cd -- "$OMARCHY_SYSTEM_BIN_DIR" 2>/dev/null && pwd); then
  OMARCHY_BIN_DIRS+=("$OMARCHY_SYSTEM_BIN_DIR")
fi
METADATA_SCAN_LIMIT=80
declare -A BINARY_TO_KEY

# This file holds the parts of bin/omarchy in Omarchy 4.6.3 that find a script.
# Copyright (c) David Heinemeier Hansson, under the license in NOTICE. This note
# is down here because Makase knows that script by the text above and by its
# functions.

# Not part of Omarchy. The first line tells a test that this ran, and the rest
# stands in for the lists and the help.
[[ -z ${MAKASE_TEST_RAN:-} ]] || touch "$MAKASE_TEST_RAN"
load_command_by_binary() { BINARY_TO_KEY[$1]=$1; }
load_child_commands_by_binary() { :; }
load_group_commands() { :; }
load_commands() { :; }
command_takes_only_flags() { return 0; }
command_requires_args() { grep -q "^# omarchy:args=<" "$OMARCHY_BIN_DIR/$1"; }
group_has_binary_commands() { return 1; }
load_route_candidates() { return 1; }
reset_commands() { :; }
dispatch_or_help() { echo "help"; }
show_group_help() { echo "help"; }
show_command_help() { echo "help"; }
show_command_json() { echo "help"; }
show_prefix_help() { echo "help"; }
show_main_help() { echo "help"; }
parse_commands_args() { echo "help"; }

join_words() {
  local separator="$1"
  shift
  local joined=""

  for word in "$@"; do
    if [[ -z $joined ]]; then
      joined="$word"
    else
      joined+="$separator$word"
    fi
  done

  printf '%s' "$joined"
}

command_file_usable() {
  local dir="$1"
  local file="$2"

  [[ -f $file && -x $file ]] || return 1

  # A dev checkout replaces the runtime commands linked from the packaged tree.
  [[ $dir == "$OMARCHY_BIN_DIR" || ! $OMARCHY_PACKAGED_BIN_DIR/${file##*/} -ef $file ]]
}

resolve_binary_path() {
  local binary="$1"
  local dir=""
  local candidate=""

  for dir in "${OMARCHY_BIN_DIRS[@]}"; do
    candidate="$dir/$binary"
    if command_file_usable "$dir" "$candidate"; then
      RESOLVED_BINARY_PATH="$candidate"
      return 0
    fi
  done

  RESOLVED_BINARY_PATH=""
  return 1
}

resolve_direct_route() {
  local argc="$1"
  shift
  local args=("$@")
  local prefix_count=0
  local route=""
  local binary=""

  for (( prefix_count = argc; prefix_count >= 1; prefix_count-- )); do
    route="omarchy $(join_words " " "${args[@]:0:prefix_count}")"

    binary="omarchy-$(join_words "-" "${args[@]:0:prefix_count}")"
    if resolve_binary_path "$binary"; then
      DIRECT_RESOLVED_BINARY="$binary"
      DIRECT_RESOLVED_PATH="$RESOLVED_BINARY_PATH"
      DIRECT_RESOLVED_COUNT="$prefix_count"
      DIRECT_RESOLVED_ROUTE="$route"
      return 0
    fi
  done

  return 1
}

group_has_child_commands() {
  local group="$1"
  local dir=""
  local file=""

  for dir in "${OMARCHY_BIN_DIRS[@]}"; do
    for file in "$dir/omarchy-$group"-*; do
      command_file_usable "$dir" "$file" && return 0
    done
  done

  return 1
}

remaining_has_help_flag() {
  local token=""

  for token in "$@"; do
    [[ $token == "--" ]] && break
    [[ $token == "--help" || $token == "-h" ]] && return 0
  done

  return 1
}

remaining_has_json_flag() {
  local token=""

  for token in "$@"; do
    [[ $token == "--" ]] && break
    [[ $token == "--json" ]] && return 0
  done

  return 1
}

dispatch_fast_or_help() {
  local args=("$@")
  local remaining=()
  local key=""
  local binary_path=""

  if resolve_direct_route "$#" "${args[@]}"; then
    remaining=("${args[@]:DIRECT_RESOLVED_COUNT}")
    binary_path="$DIRECT_RESOLVED_PATH"

    if (( ${#remaining[@]} == 1 || ${#remaining[@]} == 2 )) && [[ ${remaining[0]} != -* ]] &&
      { (( ${#remaining[@]} == 1 )) || remaining_has_help_flag "${remaining[1]}"; } &&
      group_has_child_commands "${DIRECT_RESOLVED_BINARY#omarchy-}-${remaining[0]}"; then
      load_command_by_binary "$DIRECT_RESOLVED_BINARY"
      key="${BINARY_TO_KEY[$DIRECT_RESOLVED_BINARY]}"
      if [[ -n $key ]] && command_takes_only_flags "$key"; then
        load_commands
        show_prefix_help "$DIRECT_RESOLVED_ROUTE ${remaining[0]}" && return 0
      fi
    fi

    if remaining_has_help_flag "${remaining[@]}"; then
      if ! load_command_by_binary "$DIRECT_RESOLVED_BINARY"; then
        echo "Binary is missing or not executable: $DIRECT_RESOLVED_BINARY" >&2
        return 127
      fi

      if (( DIRECT_RESOLVED_COUNT == 1 )); then
        load_child_commands_by_binary "$DIRECT_RESOLVED_BINARY"
      fi

      key="${BINARY_TO_KEY[$DIRECT_RESOLVED_BINARY]}"
      if remaining_has_json_flag "${remaining[@]}"; then
        show_command_json "$key"
      else
        show_command_help "$key"
      fi
      return 0
    fi

    if (( ${#remaining[@]} == 0 )); then
      load_command_by_binary "$DIRECT_RESOLVED_BINARY"
      key="${BINARY_TO_KEY[$DIRECT_RESOLVED_BINARY]}"

      if [[ -n $key ]] && command_requires_args "$key"; then
        if (( DIRECT_RESOLVED_COUNT == 1 )) && group_has_child_commands "$1"; then
          load_group_commands "$1"
          show_group_help "$1"
          return 0
        else
          show_command_help "$key"
          return 1
        fi
      fi
    fi

    exec "$binary_path" "${remaining[@]}"
  fi

  if (( $# == 1 )) && group_has_binary_commands "$1"; then
    load_group_commands "$1"
    show_group_help "$1"
    return 0
  fi

  if (( $# >= 2 )) && [[ $2 == "--help" || $2 == "-h" ]] && group_has_binary_commands "$1"; then
    load_group_commands "$1"
    show_group_help "$1"
    return 0
  fi

  # Help lists related commands from the whole table, so only a route that runs
  # its command takes the candidates-only path.
  if ! remaining_has_help_flag "$@" && load_route_candidates "$1" && resolve_route "$#" "$@" &&
    ! { (( RESOLVED_COUNT == $# )) && command_requires_args "$RESOLVED_KEY"; }; then
    dispatch_or_help "$@"
    return
  fi

  reset_commands
  load_commands
  dispatch_or_help "$@"
}

main() {
  if (( $# == 0 )); then
    show_main_help
    return 0
  fi

  case "$1" in
  --help | -h)
    show_main_help
    ;;
  logout | reboot | shutdown)
    dispatch_fast_or_help system "$@"
    ;;
  commands)
    parse_commands_args "$@"
    ;;
  *)
    dispatch_fast_or_help "$@"
    ;;
  esac
}

main "$@"
