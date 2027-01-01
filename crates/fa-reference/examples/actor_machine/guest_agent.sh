#!/bin/sh
# The inside of `actor_machine`. It runs as root in the actor's machine, on a serial line of its own, and carries out
# the actor's commands as another user. It remembers nothing that is not in the machine, so it goes back together with it.
# It needs setpriv, setsid and prlimit from util-linux.
#
#     stty -F /dev/ttyS1 raw -echo; exec sh guest_agent.sh actor < /dev/ttyS1 > /dev/ttyS1
#
# The host asks:  C ID TEXT          another piece of the command, in base64     answer: A ID
#                 R ID MOST LENGTH   carry it out, and say at most MOST bytes    answer: O ID TEXT..., E ID TEXT..., D ID STATUS
#                 K ID               end everything the user still runs          answer: D ID 0
#                 N ID NAME          this machine belongs to NAME from now on    answer: D ID 0
#                 W ID               to whom does it belong?                     answer: D ID NAME
# Any other word after D ID says what went wrong. ID is different each time, so an answer that nobody waited for is
# never taken for another one.
user=$1
number=$(id -u "$user") && group=$(id -g "$user") || exit 1
[ "$number" != 0 ] || { echo "the actor's commands must not run as root" >&2; exit 1; }
home=$(awk -F: -v user="$user" '$1 == user {print $6}' /etc/passwd)
here=${2:-/run/fa-agent}
umask 022
# Nobody else can reach a pipe by its name. Writing to one that is already open, as /dev/stderr does, needs the mode below.
mkdir -p "$here/pipes" && chmod 700 "$here/pipes" && cd "$here" && rm -rf busy || exit 1
owner=none text='' of='' worker='' limit=''

# In a session of its own, so it has no way to the line that this script listens to. Programs such as sudo give it no
# more rights.
as_user() {
    # shellcheck disable=SC2086 # The limit is a command with its arguments, or nothing.
    setsid $limit setpriv --reuid="$number" --regid="$group" --clear-groups --no-new-privs --inh-caps=-all \
        env -i HOME="$home" USER="$user" LOGNAME="$user" PATH=/usr/local/bin:/usr/bin:/bin "$@"
}
# Without a limit, a command that keeps starting programs could leave no room for this script. With one that is too
# high for the memory the whole machine stands still.
programs=$(awk '/^MemTotal:/ {print int($2 / 4096)}' /proc/meminfo)
limit="prlimit --nproc=$programs"
as_user /bin/sh -c : < /dev/null > /dev/null || { echo "cannot run anything as $user" >&2; exit 1; }

# A program that has ended and only waits to be collected does nothing any more, unless some of its threads go on.
alive() {
    cat /proc/[0-9]*/status 2> /dev/null |
        awk -v user="$number" '
            /^State:/ {ended = $2 == "Z"}
            /^Uid:/ {own = $2 == user || $3 == user}
            /^Threads:/ && own && (!ended || $2 > 1) {n++}
            END {print n + 0}'
}

run() {
    # What is more than asked for is thrown away here, so it can't fill the memory. Each end waits for its pipe to be
    # closed: a command isn't over while something it started still holds its output.
    for end in out err; do
        { head -c "$2" > "$end" || rm -f "$end"; cat > /dev/null; } < "pipes/$end" &
    done
    # shellcheck disable=SC2016 # The inner shell reads its own name.
    as_user /bin/sh -c 'cd && exec /bin/sh "$0"' "$here/command" < /dev/null > pipes/out 2> pipes/err
    status=$?
    wait
    [ -e out ] && [ -e err ] || status='lost its output'
    base64 < out | sed "s/^/O $1 /"
    base64 < err | sed "s/^/E $1 /"
    rmdir busy
    echo "D $1 $status"
}

# The system ends all of them in one step, so a program that keeps starting others cannot get ahead of it. It comes
# before the first look, because a look can miss a program that is just starting another. This has no limit: it is
# needed most when the commands have used theirs up.
end_all() {
    limit=''
    tries=0
    while :; do
        as_user /bin/sh -c 'kill -9 -1' < /dev/null > /dev/null 2>&1
        [ "$(alive)" != 0 ] || return 0
        [ "$tries" -lt 50 ] || return 1
        tries=$((tries + 1))
        sleep 0.1
    done
}

while read -r what id rest; do
    # A command that was not sent to its end is no part of the next one.
    [ "$id" = "$of" ] || text=''
    of=$id
    case $what in
    C)
        text=$text$rest
        echo "A $id"
        ;;
    R)
        if [ -e busy ]; then
            echo "D $id busy"
            continue
        fi
        rm -f command out err pipes/out pipes/err
        printf %s "$text" | base64 -d > ./command
        if [ "$(wc -c < ./command)" -eq "${rest#* }" ] && mkfifo -m 622 pipes/out pipes/err && mkdir busy; then
            limit="prlimit --nproc=$programs"
            run "$id" "${rest% *}" &
            worker=$!
        else
            echo "D $id did not get the whole command"
        fi
        ;;
    K)
        if end_all; then
            [ -z "$worker" ] || wait "$worker"
            worker=''
            echo "D $id 0"
        else
            echo "D $id still runs something"
        fi
        ;;
    N)
        owner=$rest
        echo "D $id 0"
        ;;
    W) echo "D $id $owner" ;;
    esac
done
