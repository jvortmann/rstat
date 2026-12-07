#!/usr/bin/env -S zsh -f
# Time bare rstat, the call that the zsh prompt makes, in fixture repositories
# and in repositories that it only reads.
#
# Usage: zsh -f bench/speed.zsh [-n RUNS] [-b BIN] [-p PLUGIN]
#          [-c SRC[@BRANCH]]... [-r REPO]... [-f FILES] WORKDIR </dev/null
#
#   -n RUNS    timed runs for each case (default 50)
#   -b BIN     the rstat binary (default: cargo build --release, then use it)
#   -p PLUGIN  a zsh file that defines git_prompt_string, to time it too
#   -c SRC     clone SRC with --no-hardlinks as one more case, on BRANCH
#   -r REPO    time REPO in place as one more case, and write nothing there
#   -f FILES   the files of the large generated repository (default 30000)
#   WORKDIR    a new or empty folder for the cases
#
# The workspace case needs the sqlite3 command-line program.
#
# Each row times RUNS calls of $(command), as a prompt makes them. "first" is
# the call before the timed runs. After a build, the first call of the binary
# also pays for the check that macOS makes of a new program. "load" is the
# 1-minute load average before the row. The two tools alternate in each case,
# so both see the same load.

setopt err_exit pipe_fail extended_glob
zmodload zsh/datetime
zmodload -F zsh/files b:zf_mkdir

root=${0:A:h:h}
zparseopts -D -E -F -- n:=o_runs b:=o_bin p:=o_plugin c+:=o_clone \
  r+:=o_read f:=o_files h=o_help || exit 2
if (( $#o_help || $# != 1 )); then
  sed -n '5,6p' $0 >&2
  exit 2
fi
runs=${o_runs[-1]:-50}
files=${o_files[-1]:-30000}
read_only=(${${${o_read:#-r}#-r}:A})
work=${1:A}
existing=($work/*(DN[1]))
(( ! $#existing )) || { print -u2 "speed: $work is not empty"; exit 2 }
(( $+commands[sqlite3] )) ||
  { print -u2 "speed: the workspace case needs the sqlite3 program"; exit 2 }

main() {
  local bin
  bin=$(rstat_binary)
  [[ -n ${o_plugin[-1]:-} ]] && load_plugin ${o_plugin[-1]}
  zf_mkdir -p $work
  local -a cases
  cases=(${(f)"$(make_cases)"})
  warm_up $cases
  print "rstat: $bin, $runs runs for each case, times in ms"
  print "load average at the start: $(load_average)"
  printf '%-14s %-18s %7s %7s %7s %6s\n' case tool first median p95 load
  local dir
  for dir in $cases; do
    measure $dir
  done
  print "load average at the end: $(load_average)"
  print
  for dir in $cases; do
    printf '%-14s %s\n' "$(case_name $dir)" "$(cd $dir && $bin --no-color)"
  done
}

# The plugin and the timed calls run with the default options of zsh, as in a
# prompt, and not with the options of this script.
load_plugin() {
  setopt local_options no_err_exit no_pipe_fail no_extended_glob
  source $1
}

rstat_binary() {
  if [[ -n ${o_bin[-1]:-} ]]; then
    print ${o_bin[-1]:A}
    return
  fi
  cargo build --release --quiet --manifest-path $root/Cargo.toml >&2
  print ${CARGO_TARGET_DIR:-$root/target}/release/rstat
}

make_cases() {
  local spec
  for spec in $o_clone; do
    [[ $spec == -c ]] && continue
    clone_case $spec
  done
  workspace_case
  print -l $read_only
  large_case
  print $work/no-repository
  zf_mkdir $work/no-repository
  print $work/no-commit
  git init -q $work/no-commit
  rebase_case
}

clone_case() {
  local src=$1 branch=
  if [[ ${1:t} == *@* ]]; then
    src=${1%@*}
    branch=${1##*@}
  fi
  local dir=$work/${src:t:r}
  print -u2 "speed: clone $src"
  git -c core.hooksPath=/dev/null clone -q --no-hardlinks \
    ${branch:+--branch=$branch} $src $dir
  print $dir
}

# A repository of FILES small files, 10 for each folder, so 30,000 files make
# 3,000 folders in 300 parent folders. main is 2 ahead and 1 behind its
# upstream, from refs only. One file is changed and one is untracked.
large_case() {
  local dir=$work/large-$files
  print -u2 "speed: generate $files files"
  zf_mkdir $dir
  git init -q -b main $dir
  write_files $dir $files
  g $dir add -A
  g $dir commit -q -m base
  local up
  up=$(g $dir commit-tree -p HEAD -m upstream 'HEAD^{tree}')
  g $dir update-ref refs/remotes/origin/main $up
  g $dir config branch.main.remote origin
  g $dir config branch.main.merge refs/heads/main
  g $dir commit -q --allow-empty -m one
  g $dir commit -q --allow-empty -m two
  print changed > $dir/d0/e0/f0.txt
  print new > $dir/d0/e1/new.txt
  print $dir
}

# Writes COUNT small files in DIR, 10 for each folder and 10 folders for each
# parent folder.
write_files() {
  local dir=$1 count=$2 i d
  for i in {0..$((count - 1))}; do
    d=$dir/d$((i / 100))/e$(((i / 10) % 10))
    (( i % 10 )) || zf_mkdir -p $d
    print "file $i" > $d/f$i.txt
  done
}

# The stacks of the workspace case, from the bottom lane up, as LANE:COMMITS.
# They make 9 lanes in 4 stacks, with 3 to 38 commits for each lane.
workspace_stacks=(
  feat-refresh-interval:6
  feat-show-files-toggle:12,feat-lane-actions:38
  feat-theme-picker:20,feat-theme-palette:4,feat-theme-preview:9
  fix-sidebar-width:3,feat-sidebar-icons:7,feat-sidebar-search:15
)

# A GitButler workspace as but makes it, made without but. It has 800 files.
# The target main tracks origin/main, which is 4 commits ahead. The top lane of
# each stack is a parent of the workspace commit. Each lane tracks a remote
# branch that is 2 commits behind it. The PR cache has an open PR for each lane
# but the last, and 5 merged PRs. One file is changed and one is untracked.
workspace_case() {
  local dir=$work/workspace stack lane name i tip commit
  local -a lanes tips parents
  print -u2 "speed: generate a GitButler workspace"
  zf_mkdir $dir
  git init -q -b main $dir
  write_files $dir 800
  g $dir add -A
  g $dir commit -q -m base
  g $dir remote add origin https://github.com/owner/repo.git
  tip=$(g $dir rev-parse HEAD)
  for i in {1..4}; do
    tip=$(g $dir commit-tree -p $tip -m "upstream $i" 'HEAD^{tree}')
  done
  g $dir update-ref refs/remotes/origin/main $tip
  g $dir branch -q --set-upstream-to=origin/main main
  for stack in $workspace_stacks; do
    g $dir switch -q main
    for lane in ${(s:,:)stack}; do
      name=${lane%:*}
      lanes+=($name)
      g $dir switch -q -c $name
      for i in {1..${lane#*:}}; do
        print "$name $i" > $dir/$name.txt
        g $dir add $name.txt
        g $dir commit -q -m "$name $i"
      done
      g $dir update-ref refs/remotes/origin/$name $name~2
      g $dir branch -q --set-upstream-to=origin/$name $name
    done
    tips+=($name)
  done
  g $dir switch -q --detach $tips[1]
  g $dir merge -q --no-ff --no-edit $tips[2,-1] >/dev/null
  for tip in $tips; do
    parents+=(-p $tip)
  done
  commit=$(g $dir commit-tree $parents -m 'GitButler Workspace Commit' \
    'HEAD^{tree}')
  g $dir switch -q -c gitbutler/workspace $commit
  g $dir config gitbutler.project.targetRef refs/heads/main
  g $dir config gitbutler.project.pushRemote origin
  zf_mkdir $dir/.git/gitbutler
  pr_cache $dir/.git/gitbutler/but.sqlite $lanes[1,-2]
  print changed > $dir/d0/e0/f0.txt
  print new > $dir/d0/e1/new.txt
  print $dir
}

# Writes the PR cache of GitButler 0.23.5 to FILE. Each BRANCH gets an open
# PR, and 5 old branches get a merged PR.
pr_cache() {
  local file=$1 branch number=0
  local -a rows
  for branch in old-{1..5}; do
    (( ++number ))
    rows+=("$(pr_row $number $branch "'2026-12-01 09:00:00'")")
  done
  for branch in ${@:2}; do
    (( ++number ))
    rows+=("$(pr_row $number $branch NULL)")
  done
  sqlite3 -bail $file <<EOF
CREATE TABLE forge_reviews(
  html_url TEXT NOT NULL,
  number BIGINT NOT NULL PRIMARY KEY,
  title TEXT NOT NULL,
  body TEXT,
  author TEXT,
  labels TEXT NOT NULL,
  draft BOOL NOT NULL,
  source_branch TEXT NOT NULL,
  target_branch TEXT NOT NULL,
  sha TEXT NOT NULL,
  created_at TIMESTAMP,
  modified_at TIMESTAMP,
  merged_at TIMESTAMP,
  closed_at TIMESTAMP,
  repository_ssh_url TEXT,
  repository_https_url TEXT,
  repo_owner TEXT,
  reviewers TEXT NOT NULL,
  unit_symbol TEXT NOT NULL,
  last_sync_at TIMESTAMP NOT NULL,
  struct_version INTEGER NOT NULL,
  head_repo_is_fork BOOL NOT NULL DEFAULT FALSE,
  integration_commit_shas TEXT NOT NULL DEFAULT '[]',
  auto_merge_enabled BOOL NOT NULL DEFAULT FALSE);
${(F)rows}
EOF
}

# The INSERT of PR NUMBER from BRANCH, merged at MERGED_AT, an SQL value.
pr_row() {
  print "INSERT INTO forge_reviews (html_url, number, title, labels, draft," \
    "source_branch, target_branch, sha, reviewers, unit_symbol, last_sync_at," \
    "struct_version, merged_at) VALUES" \
    "('https://github.com/owner/repo/pull/$1', $1, 'PR $1', '[]', 0, '$2'," \
    "'main', 'abc', '[]', '#', '2026-12-06 10:35:56', 4, $3);"
}

# A rebase of side onto main that stops on a conflict.
rebase_case() {
  local dir=$work/rebase
  git init -q -b main $dir
  print base > $dir/f
  g $dir add f
  g $dir commit -q -m base
  g $dir switch -q -c side
  print side > $dir/f
  g $dir commit -q -am side
  g $dir switch -q main
  print main > $dir/f
  g $dir commit -q -am main
  g $dir switch -q side
  g $dir rebase -q main >/dev/null 2>&1 || true
  print $dir
}

g() {
  git -C $1 -c user.name=bench -c user.email=bench@example.com \
    -c commit.gpgsign=false -c core.hooksPath=/dev/null ${@:2}
}

# Git writes fresh stat data to the index only for files older than the
# index, so wait past the second of the last write, then refresh. Else each
# call hashes the files again, which no warm prompt does. A repository given
# with -r gets no refresh, because the script writes nothing there.
warm_up() {
  sleep 1.1
  local dir
  for dir in $@; do
    if (( ${read_only[(Ie)$dir]} )); then
      git --no-optional-locks -C $dir status >/dev/null 2>&1 || true
    else
      git -C $dir status >/dev/null 2>&1 || true
    fi
  done
}

measure() {
  local dir=$1 i
  local -a times_rstat=() times_zsh=() first=()
  local with_plugin=$(( $+functions[git_prompt_string] ))
  local load=$(load_average 1)
  # A git status in git_prompt_string must not write the index there either.
  if (( ${read_only[(Ie)$dir]} )); then
    local -x GIT_OPTIONAL_LOCKS=0
  fi
  cd $dir
  for i in {1..$((runs + 1))}; do
    time_us $bin
    (( i == 1 )) && first+=($REPLY) || times_rstat+=($REPLY)
    if (( with_plugin )); then
      time_us git_prompt_string
      (( i == 1 )) && first+=($REPLY) || times_zsh+=($REPLY)
    fi
  done
  cd $work
  local name="$(case_name $dir)"
  row $name rstat $first[1] "$(stats $times_rstat)" $load
  (( with_plugin )) &&
    row $name git_prompt_string $first[2] "$(stats $times_zsh)" $load
  return 0
}

# The name of the case in DIR. A repository given with -r is "live NAME".
case_name() {
  (( ${read_only[(Ie)$1]} )) && print "live ${1:t}" || print ${1:t}
}

# Run the command in a command substitution, as a prompt does. REPLY gets the
# time in microseconds.
time_us() {
  setopt local_options no_err_exit no_pipe_fail no_extended_glob
  local -a t0=($epochtime) t1
  local out
  out=$($@)
  t1=($epochtime)
  REPLY=$(( (t1[1] - t0[1]) * 1000000 + (t1[2] - t0[2]) / 1000 ))
}

# The median and the p95 (nearest rank) of times in microseconds, in ms.
stats() {
  local -a s=(${(on)@})
  local n=$#s median
  if (( n % 2 )); then
    median=$s[(n+1)/2]
  else
    median=$(( (s[n / 2] + s[n / 2 + 1]) / 2.0 ))
  fi
  local p95=$s[$(( (95 * n + 99) / 100 ))]
  printf '%7.1f %7.1f' $(( median / 1000.0 )) $(( p95 / 1000.0 ))
}

row() {
  printf '%-14s %-18s %7.1f %s %6s\n' $1 $2 $(( $3 / 1000.0 )) $4 $5
}

load_average() {
  local -a l=(${=$(sysctl -n vm.loadavg 2>/dev/null || cut -d' ' -f1-3 /proc/loadavg)})
  l=(${l:#[{}]})
  print ${(j: :)l[1,${1:-3}]}
}

main
