#!/usr/bin/env bash
#
# Runs the installed prisk binary on a changeset and reports the result in the
# job log and the step summary. This script adds no analysis: it forwards the
# facts the binary produced and says plainly when the analysis was incomplete.
#
# Everything that came from the repository is untrusted. It is indented in the
# log so a line cannot start a workflow command, and placed in a code fence
# longer than any run of backticks it contains in the summary.
#
# Environment (set by action.yml):
#   PRISK_BIN, PRISK_BASE, PRISK_HEAD, PRISK_PATH (inside GITHUB_WORKSPACE when that is set)
#   PRISK_FAIL_ON_GAPS (true|false), PRISK_JSON_PATH, PRISK_MAX_LINES
#   GITHUB_OUTPUT, GITHUB_STEP_SUMMARY

set -uo pipefail

fail() { echo "prisk run: $*" >&2; exit 2; }

bin="${PRISK_BIN:-}"
base="${PRISK_BASE:-}"
head="${PRISK_HEAD:-}"
path="${PRISK_PATH:-.}"
fail_on_gaps="${PRISK_FAIL_ON_GAPS:-false}"
json_path="${PRISK_JSON_PATH:-}"
max_lines="${PRISK_MAX_LINES:-400}"
summary="${GITHUB_STEP_SUMMARY:-/dev/null}"
out="${GITHUB_OUTPUT:-/dev/null}"

[ -x "$bin" ] || fail "no installed binary"
if [ -n "${GITHUB_WORKSPACE:-}" ]; then
    workspace="$(cd "$GITHUB_WORKSPACE" 2> /dev/null && pwd -P)" || fail "the workspace is not readable"
    resolved="$(cd "$path" 2> /dev/null && pwd -P)" || fail "path is not a directory: $path"
    case "$resolved/" in "$workspace"/*) ;; *) fail "path must be inside the workspace" ;; esac
fi
[ -n "$base" ] && [ -n "$head" ] \
    || fail "base and head are required: run on pull_request or merge_group events, or set the base and head inputs"
[[ "$max_lines" =~ ^[0-9]+$ ]] || fail "max-summary-lines must be a non-negative integer"
case "$fail_on_gaps" in true | false) ;; *) fail "fail-on-gaps must be true or false" ;; esac

work="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/prisk-run.XXXXXX")"
started=$SECONDS
"$bin" facts --repo "$path" --base "$base" --head "$head" --format text --fail-on-gaps \
    > "$work/stdout" 2> "$work/stderr"
code=$?
elapsed=$((SECONDS - started))

if [ -n "$json_path" ] && { [ "$code" -eq 0 ] || [ "$code" -eq 5 ]; }; then
    "$bin" facts --repo "$path" --base "$base" --head "$head" --format json --fail-on-gaps \
        > "$json_path" 2> /dev/null
    json_code=$?
    if [ "$json_code" -ne "$code" ]; then
        echo "prisk run: the JSON run exited $json_code but the text run exited $code" >&2
        code=1
    fi
fi

files="$(sed -n 's/^files: \([0-9][0-9]*\), gaps: [0-9][0-9]*$/\1/p' "$work/stdout" | head -n 1)"
gaps="$(sed -n 's/^files: [0-9][0-9]*, gaps: \([0-9][0-9]*\)$/\1/p' "$work/stdout" | head -n 1)"

case "$code" in
    0) status=complete incomplete=false ;;
    5) status=incomplete incomplete=true ;;
    *) status=error incomplete=true ;;
esac

{
    echo "exit-code=$code"
    echo "incomplete=$incomplete"
    echo "files=${files:-}"
    echo "gaps=${gaps:-}"
    echo "run-seconds=$elapsed"
    echo "json-path=$json_path"
} >> "$out"

shallow="$(git -C "$path" rev-parse --is-shallow-repository 2>/dev/null || true)"

{
    echo "## PRisk facts"
    echo
    case "$status" in
        complete) echo "**Analysis complete.** Every changed file was analysed." ;;
        incomplete) echo "**Analysis INCOMPLETE: ${gaps:-some} file(s) were not fully analysed.** Absence of a fact below is not absence of risk for those files." ;;
        *) echo "**Analysis FAILED (exit $code).** No result should be read from this run." ;;
    esac
    echo
    echo "Range: \`${base:0:12}..${head:0:12}\`, ran in ${elapsed}s."
    if [ "$shallow" = true ]; then
        echo
        echo "> This is a shallow checkout. History needed to find the merge base may be missing; use \`fetch-depth: 0\` with actions/checkout."
    fi
    echo
} >> "$summary"

content="$work/stdout"
[ "$code" -eq 0 ] || [ "$code" -eq 5 ] || content="$work/stderr"
total="$(wc -l < "$content" | tr -d ' ')"
longest="$(grep -o '`*' "$content" | awk '{ if (length($0) > m) m = length($0) } END { print m + 0 }')"
fence="\`\`\`"
while [ "${#fence}" -le "$longest" ]; do fence="$fence\`"; done
{
    echo "$fence"
    head -n "$max_lines" "$content"
    echo "$fence"
    if [ "$total" -gt "$max_lines" ]; then
        echo
        echo "_Showing $max_lines of $total lines. The log has the full output._"
    fi
} >> "$summary"

sed 's/^/  /' "$content"
if [ "$content" != "$work/stderr" ] && [ -s "$work/stderr" ]; then sed 's/^/  /' "$work/stderr" >&2; fi

case "$status" in
    complete) exit 0 ;;
    incomplete)
        if [ "$fail_on_gaps" = true ]; then
            echo "::error::prisk analysis was incomplete and fail-on-gaps is true"
            exit 1
        fi
        echo "::warning::prisk analysis was incomplete; see the step summary"
        exit 0
        ;;
    *)
        echo "::error::prisk failed with exit code $code"
        exit 1
        ;;
esac
