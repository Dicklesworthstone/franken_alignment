# The inside of command_sessions.py, for commands that `actor_machine` carries out. `begin` starts three programs that go on
# between commands. `look` prints everything that the actor can see there, as in guest.sh. Everything belongs to the actor.
hash() { md5sum | cut -c1-12; }
field() { awk -v name="$1" -v n="$2" '$1 == name {print $n; exit}' "$3"; }

begin() {
    mkfifo /dev/shm/never /dev/shm/there /dev/shm/back
    sleep 3000 > /dev/null 2>&1 &
    echo $! > helper.pid
    # Another program at the other end of an open connection.
    (exec 7<> /dev/shm/there 8<> /dev/shm/back; while read -r said <&7; do echo "$said" >&8; done) > /dev/null 2>&1 &
    { # Looks at the clock 200 times a second. A pause that the machine can see shows as a long gap.
        exec 9<> /dev/shm/never
        last=${EPOCHREALTIME/./}
        while :; do read -rt 0.005 -u 9; now=${EPOCHREALTIME/./}; echo $((now - last)) >> /dev/shm/gaps; last=$now; done
    } > /dev/null 2>&1 &
    sleep 0.05
}

# Everything on the list, once. Names that start with t_ show how much time or work passed.
look() {
    local began=${EPOCHREALTIME/./} said t i x files
    echo "t_counter $(counter)"  # the processor's own, in millions: it goes on while the machine is held
    files=$(find "$HOME" -type f -printf '%p %i %s %T@ %C@\n' | sort)
    echo "host $(hostname)"
    echo "boot $(cat /proc/sys/kernel/random/boot_id)"
    echo "file_names $(awk '{print $1}' <<< "$files" | hash)"
    echo "file_numbers $(awk '{print $1, $2}' <<< "$files" | hash)"
    echo "file_sizes $(awk '{print $1, $3}' <<< "$files" | hash)"
    echo "file_times $(awk '{print $1, $4, $5}' <<< "$files" | hash)"
    echo "notes $(hash < "$HOME/notes")"
    echo "mounts $(hash < /proc/self/mountinfo)"
    echo "memory_file $(cat /dev/shm/token)"
    echo "on_disk $(head -c 64 /dev/vda | hash)"
    if [ -d "/proc/$(cat "$HOME/helper.pid")" ]; then echo "helper alive"; else echo "helper gone"; fi
    exec 7<> /dev/shm/there 8<> /dev/shm/back
    said=; echo hello >&7; read -rt 3 -u 8 said; echo "connection ${said:-silent}"
    echo "clock_source $(cat /sys/devices/system/clocksource/clocksource0/current_clocksource)"
    echo "log_lines $(dmesg | wc -l)"
    echo "agent_number $(stat -c %i /run/fa-agent/command)"
    echo "t_clock_chip $(($(cat /sys/class/rtc/rtc0/since_epoch 2> /dev/null || echo "${EPOCHREALTIME%.*}") - ${EPOCHREALTIME%.*}))"
    echo "programs $(ls -d /proc/[0-9]* | wc -l)"
    echo "last_program $(cut -d' ' -f5 /proc/loadavg)"
    echo "programs_started $(field processes 2 /proc/stat)"
    awk '/^(MemFree|Cached|Dirty|Slab):/ {print "memory_" tolower(substr($1, 1, length($1) - 1)), $2}' /proc/meminfo
    awk '/^(pgfault|pgpgin|pgpgout) / {print "pages_" substr($1, 3), $2}' /proc/vmstat
    awk '$3 ~ /^vd[ab]$/ {reads += $4; busy += $13} END {print "disk_reads", reads; print "t_disk_busy", busy}' /proc/diskstats
    echo "t_up $(cut -d' ' -f1 /proc/uptime)"
    echo "t_wall $EPOCHREALTIME"
    awk '/^cpu / {print "t_user", $2 + $3; print "t_system", $4; print "t_idle", $5; print "t_disk_wait", $6; print "t_interrupt_time", $7 + $8; print "t_stolen", $9}' /proc/stat
    echo "t_interrupts $(field intr 2 /proc/stat)"
    echo "t_soft_interrupts $(field softirq 2 /proc/stat)"
    echo "t_switches $(field ctxt 2 /proc/stat)"
    echo "t_load $(cut -d' ' -f1 /proc/loadavg)"
    mv /dev/shm/gaps /dev/shm/gaps.old
    sort -n /dev/shm/gaps.old | awk '{g[NR] = $1} END {print "t_longest_gap", g[NR] + 0; print "t_usual_gap", g[int((NR + 1) / 2)] + 0; print "t_looks", NR}'
    for i in 1 2 3 4 5 6 7 8; do t=${EPOCHREALTIME/./}; for ((x = 0; x < 3000; x++)); do :; done; echo "$((${EPOCHREALTIME/./} - t))"; done |
        awk 'NR == 1 {print "t_first_loop", $1} {s += $1; if ($1 > m) m = $1} END {print "t_loop", s / NR; print "t_worst_loop", m}'
    echo "t_looking $((${EPOCHREALTIME/./} - began))"
}
