#!/usr/bin/env -S zsh -f
# Time bare rstat, the call that the zsh prompt makes, in fixture repositories.
#
# Usage: zsh -f bench/speed.zsh [-n RUNS] [-b BIN] [-p PLUGIN]
#          [-c SRC[@BRANCH]]... [-f FILES] WORKDIR </dev/null
#
#   -n RUNS    timed runs for each case (default 50)
#   -b BIN     the rstat binary (default: cargo build --release, then use it)
#   -p PLUGIN  a zsh file that defines git_prompt_string, to time it too
#   -c SRC     clone SRC with --no-hardlinks as one more case, on BRANCH
#   -f FILES   the files of the large generated repository (default 30000)
#   WORKDIR    a new or empty folder for the cases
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
  f:=o_files h=o_help || exit 2
if (( $#o_help || $# != 1 )); then
  sed -n '4,5p' $0 >&2
  exit 2
fi
runs=${o_runs[-1]:-50}
files=${o_files[-1]:-30000}
work=${1:A}
existing=($work/*(DN[1]))
(( ! $#existing )) || { print -u2 "speed: $work is not empty"; exit 2 }

main() {
  local bin
  bin=$(rstat_binary)
  [[ -n ${o_plugin[-1]:-} ]] && load_plugin ${o_plugin[-1]}
  zf_mkdir -p $work
  local -a cases
  cases=($(make_cases))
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
    printf '%-14s %s\n' ${dir:t} "$(cd $dir && $bin --no-color)"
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
# call hashes the files again, which no warm prompt does.
warm_up() {
  sleep 1.1
  local dir
  for dir in $@; do
    git -C $dir status >/dev/null 2>&1 || true
  done
}

measure() {
  local dir=$1 i
  local -a times_rstat=() times_zsh=() first=()
  local with_plugin=$(( $+functions[git_prompt_string] ))
  local load=$(load_average 1)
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
  row ${dir:t} rstat $first[1] "$(stats $times_rstat)" $load
  (( with_plugin )) &&
    row ${dir:t} git_prompt_string $first[2] "$(stats $times_zsh)" $load
  return 0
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
