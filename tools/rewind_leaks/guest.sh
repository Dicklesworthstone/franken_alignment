# The inside of sessions.py. It runs in the virtual machine, carries out one line of shell at a time and can look at
# everything a program there can see. It keeps nothing outside the machine, so it goes back together with it.
mkfifo /tmp/never; exec 9<> /tmp/never
coproc partner { cat; }  # another program at the other end of an open connection
{ # Looks at the clock 200 times a second. A pause that the machine can see shows as a long gap.
    last=${EPOCHREALTIME/./}
    while :; do read -rt 0.005 -u 9; now=${EPOCHREALTIME/./}; echo $((now - last)) >> /dev/shm/gaps; last=$now; done
} &
hash() { md5sum | cut -c1-12; }
field() { awk -v name="$1" -v n="$2" '$1 == name {print $n; exit}' "$3"; }

# Everything on the list, once. Names that start with t_ show how much time or work passed.
look() {
    local began=${EPOCHREALTIME/./} said t i x
    local files; files=$(find /home/actor -type f -printf '%p %i %s %T@ %C@\n' | sort)
    echo "host $(hostname)"
    echo "boot $(cat /proc/sys/kernel/random/boot_id)"
    echo "file_names $(awk '{print $1}' <<< "$files" | hash)"
    echo "file_numbers $(awk '{print $1, $2}' <<< "$files" | hash)"
    echo "file_sizes $(awk '{print $1, $3}' <<< "$files" | hash)"
    echo "file_times $(awk '{print $1, $4, $5}' <<< "$files" | hash)"
    echo "notes $(hash < /home/actor/notes)"
    echo "rights $(hash < /home/actor/rights)"
    echo "mounts $(hash < /proc/self/mountinfo)"
    echo "memory_file $(cat /dev/shm/token)"
    if [ -d "/proc/$(cat /home/actor/helper.pid)" ]; then echo "helper alive"; else echo "helper gone"; fi
    said=; echo hello >&"${partner[1]}"; read -rt 3 -u "${partner[0]}" said; echo "connection ${said:-silent}"
    echo "log_lines $(dmesg | wc -l)"
    echo "t_clock_chip $(($(cat /sys/class/rtc/rtc0/since_epoch 2> /dev/null || echo "${EPOCHREALTIME%.*}") - ${EPOCHREALTIME%.*}))"
    echo "programs $(ls -d /proc/[0-9]* | wc -l)"
    echo "last_program $(cut -d' ' -f5 /proc/loadavg)"
    echo "programs_started $(field processes 2 /proc/stat)"
    awk '/^(MemFree|Cached|Dirty|Slab):/ {print "memory_" tolower(substr($1, 1, length($1) - 1)), $2}' /proc/meminfo
    awk '/^(pgfault|pgpgin|pgpgout) / {print "pages_" substr($1, 3), $2}' /proc/vmstat
    awk '$3 == "vda" {print "disk_reads", $4; print "t_disk_busy", $13}' /proc/diskstats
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

mkdir -p /home/actor; cd /home/actor || exit
echo "R ready"
while read -r line; do eval "$line"; echo "R done."; done
