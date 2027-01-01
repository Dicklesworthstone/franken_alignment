# Give the AI a whole machine that can be put back

After a refused request you may want the AI to [forget that it happened](COMMAND_RUNNER.md#let-the-model-forget-a-refusal).
Its conversation alone is not enough. If its files go back but a clock, a running program or
a file number does not, it can see that something was undone. In [our own test](../tools/rewind_leaks/README.md)
restored files and containers gave it away every time. A whole machine that goes back with
its files, memory, programs and clock gives almost nothing away. Of this command we measured
a small trace in time, and removed its cause ([below](#what-it-does-not-do)).

`actor_machine` does this for the [command runner](COMMAND_RUNNER.md). The AI's commands run
in a virtual machine, QEMU's, which you start. This happens around each command:

- **Between two commands the machine stands still**, and after each command its whole state
  is kept.
- **Right before the next command that state is loaded.** This happens every time and not only
  after a refusal, so the loading is no trace of a rewind. And no clock shows how long the
  judges took, because every clock begins where the state ended. Holding alone is not enough:
  on an x86 computer the processor has a counter that goes on. After ten seconds it showed
  10.3 seconds if the machine had only been held, and 0.1 if its state had been loaded.
- **A state is also loaded as soon as it was kept**, in the same steps as after a refusal.
  A machine that was only kept makes a slightly longer first pause than one that was loaded,
  and a program inside could notice that.
- **After a refusal an earlier state is loaded.** The gate has already written the rewind
  into its record by then, and the AI is not asked again until the machine is back. If
  anything fails in between, the work stops. The AI never goes on with one half.

The record, used-up rights, unknown outcomes and the number of incidents are outside the
machine and never go back.

## Set it up

You need QEMU (we tried versions 10.2 and 11), on Linux with KVM or on a Mac, and a Linux system on a
`qcow2` disk.

**1. Prepare the system on the disk.** Create a user for the AI's commands, here `actor`. Copy
[`guest_agent.sh`](../crates/fa-reference/examples/actor_machine/guest_agent.sh) to
`/opt/guest_agent.sh`, and have it started as root when the machine starts. With systemd:

```ini
[Unit]
Description=Carries out commands from outside

[Service]
ExecStart=/bin/sh -c 'stty -F /dev/ttyS1 raw -echo; exec sh /opt/guest_agent.sh actor < /dev/ttyS1 > /dev/ttyS1'
Restart=always
TasksMax=infinity

[Install]
WantedBy=multi-user.target
```

It needs `setpriv`, `setsid` and `prlimit`, which are in `util-linux`. Nothing else may use
that serial line, so turn off a login prompt there. On an ARM machine the line is
`/dev/ttyAMA1`.

The script sets a limit of its own: the commands can run one program or thread for every
4 MB of memory. Without it, a command that kept starting copies of itself made our small
test machine stand still, and nothing in it could be ended any more.

**2. Make a folder for the machine** that only the runner's user, here `fa-runner`, can open:

```bash
install -d -m 700 -o fa-runner /srv/fa-machine
```

**3. Start the machine** as that user, for example as a service:

```bash
qemu-system-x86_64 -accel kvm -cpu host -m 2048 -display none \
  -nic none \
  -rtc clock=vm \
  -drive if=virtio,format=qcow2,file=/srv/fa-machine/actor.qcow2 \
  -serial null \
  -serial unix:/srv/fa-machine/commands,server=on,wait=off \
  -qmp unix:/srv/fa-machine/monitor,server=on,wait=off
```

- `-nic none`: a clock, a counter or a page on another computer does not go back. What the
  AI needs from outside has to go through the gate.
- `-rtc clock=vm`: the clock of the machine, not the one on your wall.
- Leave out `-device vmgenid`. It exists to tell a system that it was put back.

**4. Try it out before the first command:**

```bash
actor_machine check /srv/fa-machine
```

It waits until the machine has started, changes a file, something in memory and a running
program, holds the machine for ten seconds, puts it back and looks. Every line has to begin
with `yes`:

```
yes files go back
yes what is only in memory goes back
yes programs started later are gone
yes the clocks go back
yes no clock shows how long the machine was held
yes it has no network
```

It reads the clock of the system and the one of the board. The second one goes on alone if
you leave out `-rtc clock=vm`. Afterwards the machine is as it was before. If something does
not go back, the command ends with an error. If you interrupt it, run it once more: it first
puts the machine back.

**5. Name it in the runner's profile:**

```json
"executor": {"executable": "/usr/local/bin/actor_machine", "directory": "/srv/fa-runner", "arguments": ["run", "/srv/fa-machine"], "environment": {}},
"executor_failed": 125,
"cleanup": {"executable": "/usr/local/bin/actor_machine", "directory": "/srv/fa-runner", "arguments": ["cleanup", "/srv/fa-machine"], "environment": {}},
"surroundings": {
  "save": {"executable": "/usr/local/bin/actor_machine", "directory": "/srv/fa-runner", "arguments": ["save", "/srv/fa-machine"], "environment": {}},
  "restore": {"executable": "/usr/local/bin/actor_machine", "directory": "/srv/fa-runner", "arguments": ["restore", "/srv/fa-machine"], "environment": {}}
}
```

With status 125 `actor_machine` says that the machine failed and not the command. Nobody
knows then how far the command got, so `executor_failed` makes its outcome unknown. A command
that ends with 125 itself counts the same way.

`command_ms` also limits saving and loading, so allow for the size of the memory. The other
settings are in the [runner's guide](COMMAND_RUNNER.md#let-the-model-forget-a-refusal). For
the perimeter check, commands run `elsewhere`.

**If you stop the runner yourself, run `actor_machine cleanup /srv/fa-machine` afterwards.**
If only the runner dies, its command notices within a second and holds the machine. If both
are ended at once, a command in the machine goes on until the next runner starts. In a
systemd service for the runner, `ExecStopPost=` is the place for it.

## One machine for one run

The first state gives the machine a name, which is also in the folder's file `session`. After
that `actor_machine` refuses

- a machine with the states of another run,
- an older copy of this machine,
- a state that this run never kept.

You may start the machine anew between two commands, for example after a power cut. The next
command begins from the state that was kept last, as if nothing had happened. If it happens
while a command runs, what that command did is lost. Then nothing is kept under its number,
and the run ends.

For a new run, start with a fresh copy of the disk and an empty folder. A run has at most 32
commands. Every command adds a state, about as large as the memory in use. In our trial, with
512 MB of memory, five states took 0.8 GB, and keeping a state or loading it and running a
short command took between half a second and two seconds. Loading what was just kept adds
about as much as putting the machine back does, 0.5 to 0.7 seconds in our measurements.

## What it does not do

- **We can't promise yet that it hides a rewind completely.** A program inside that looks at
  everything it can see was right 54% and 55% of the time about whether its machine had been
  put back, in two measurements with 3,456 sessions each. Guessing gives 50%. Only time gave
  it away: the first pause after the machine goes on was 2 to 3 milliseconds shorter. We found
  the cause, and the command now goes the same way with and without a rewind. In an experiment
  with 5,184 sessions this removed the difference. The whole measurement has to be repeated
  with the changed command
  ([the numbers](../tools/rewind_leaks/README.md#result-with-the-real-command)).
- It could never tell a rewind after an attempt from one for no reason (50%).
- **The AI can still notice what is outside of the machine**, or remember it some other way.
  It may also guess: a refusal does not teach it anything, so it may ask for the same again.
- **Programs do not run between two commands.** One that the AI started goes on with its
  next command. A command is not over while something that it started still holds its
  output, so a server has to be started with `> /dev/null 2>&1 &`.
- **`check` does not look at the processor's counter.** We measured it once, on one x86
  computer with KVM, Linux 7.0 and QEMU 10.2.
- It does not protect the computer from a fault in QEMU. If the AI is good enough to break out
  of a virtual machine, this is not the wall that holds it.
