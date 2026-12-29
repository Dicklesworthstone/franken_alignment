------------------------------ MODULE Authority ------------------------------
(***************************************************************************)
(* The races around the ledger: domains that crash, a network that loses,  *)
(* delays and repeats, a rewind of the actor, and a stop of the whole      *)
(* fleet that reaches each domain at another time or never.                *)
(*                                                                         *)
(* What it stands for in `crates/fa-reference/src/action/consequence`:     *)
(*   a domain       `delivery.rs`, `delivery/persistent.rs`,               *)
(*                  `delivery/fleet/domain.rs`                             *)
(*   its endpoint   `delivery/endpoint.rs`                                 *)
(*   the operator   `delivery/fleet.rs`                                    *)
(*                                                                         *)
(* What it assumes: writing the journal is one step that lasts, the        *)
(* endpoint does not forget a receipt, and the domains share one order of  *)
(* events and one clock, as in the reference. Every action costs one unit. *)
(*                                                                         *)
(* It allows more than the code does. Whoever was given a permit can show  *)
(* it at any time later, and only the state of the reservation refuses it; *)
(* the code also compares epochs. The endpoint takes messages from before  *)
(* a restart; the code has a fence against them.                           *)
(*                                                                         *)
(* It is checked for the sizes in the .cfg files, and proves nothing about *)
(* larger ones. `Broken` leaves out one rule, to show that the check would *)
(* notice; "nothing" is the protocol itself.                               *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  Domains, Attempts, Budget, Lease,
  MaxCrashes, MaxRewinds, MaxOrder, WithStop,
  Broken

VARIABLES
  \* In the journal of a domain. A crash does not touch it.
  book,         \* what became of each reservation
  avail, spent,
  admitted,     \* when each dispatch was admitted, or 0
  stopped,      \* when the stop of the fleet was installed, or 0
  \* In the memory of a domain. A crash clears it.
  running, outbox,
  \* At the endpoint of a domain, and on the way to it. A message on the wire can
  \* arrive at any time, again, or never.
  wire, receipt, runs,
  \* Shared by all.
  order, now, crashes, rewinds,
  \* What the operator knows.
  issued, acked, inFlight, seen

journal == <<book, avail, spent, admitted, stopped>>
memory == <<running, outbox>>
endpoint == <<wire, receipt, runs>>
bounds == <<crashes, rewinds>>
operator == <<issued, acked, inFlight, seen>>
vars == <<journal, memory, endpoint, order, now, bounds, operator>>

NoReport == [through |-> 0, at |-> 0, sent |-> {}]

Init ==
  /\ book = [d \in Domains |-> [x \in Attempts |-> "free"]]
  /\ avail = [d \in Domains |-> Budget]
  /\ spent = [d \in Domains |-> 0]
  /\ admitted = [d \in Domains |-> [x \in Attempts |-> 0]]
  /\ stopped = [d \in Domains |-> 0]
  /\ running = [d \in Domains |-> TRUE]
  /\ outbox = [d \in Domains |-> {}]
  /\ wire = [d \in Domains |-> {}]
  /\ receipt = [d \in Domains |-> [x \in Attempts |-> "none"]]
  /\ runs = [d \in Domains |-> [x \in Attempts |-> 0]]
  /\ order = 0
  /\ now = 0
  /\ crashes = 0
  /\ rewinds = 0
  /\ issued = 0
  /\ acked = [d \in Domains |-> 0]
  /\ inFlight = [d \in Domains |-> NoReport]
  /\ seen = [d \in Domains |-> NoReport]

-----------------------------------------------------------------------------
(* A domain at work *)

Open(d) ==
  /\ running[d]
  /\ stopped[d] = 0 \/ Broken = "a stopped domain goes on"
  /\ now < Lease \/ Broken = "the lease is not checked"

Reserve(d, x) ==
  /\ Open(d)
  /\ book[d][x] = "free"
  /\ avail[d] > 0
  /\ book' = [book EXCEPT ![d][x] = "reserved"]
  /\ avail' = [avail EXCEPT ![d] = @ - 1]
  /\ UNCHANGED <<spent, admitted, stopped, memory, endpoint, order, now, bounds, operator>>

PermitWorks(d, x) ==
  /\ Open(d)
  /\ \/ book[d][x] = "reserved"
     \/ book[d][x] = "returned" /\ Broken = "an old permit still works"

WriteDispatch(d, x) ==
  /\ book' = [book EXCEPT ![d][x] = "dispatched"]
  /\ admitted' = [admitted EXCEPT ![d][x] = order + 1]
  /\ order' = order + 1

\* The journal has it before anything can leave.
Dispatch(d, x) ==
  /\ Broken # "sent before it is written"
  /\ PermitWorks(d, x)
  /\ WriteDispatch(d, x)
  /\ outbox' = [outbox EXCEPT ![d] = @ \cup {x}]
  /\ UNCHANGED <<avail, spent, stopped, running, endpoint, now, bounds, operator>>

Send(d, x) ==
  /\ Broken # "sent before it is written"
  /\ running[d]
  /\ x \in outbox[d]
  /\ wire' = [wire EXCEPT ![d] = @ \cup {x}]
  /\ outbox' = [outbox EXCEPT ![d] = @ \ {x}]
  /\ UNCHANGED <<journal, running, receipt, runs, order, now, bounds, operator>>

SendFirst(d, x) ==
  /\ Broken = "sent before it is written"
  /\ PermitWorks(d, x)
  /\ wire' = [wire EXCEPT ![d] = @ \cup {x}]
  /\ outbox' = [outbox EXCEPT ![d] = @ \cup {x}]
  /\ UNCHANGED <<journal, running, receipt, runs, order, now, bounds, operator>>

WriteAfter(d, x) ==
  /\ Broken = "sent before it is written"
  /\ running[d]
  /\ x \in outbox[d]
  /\ book[d][x] = "reserved"
  /\ WriteDispatch(d, x)
  /\ outbox' = [outbox EXCEPT ![d] = @ \ {x}]
  /\ UNCHANGED <<avail, spent, stopped, running, endpoint, now, bounds, operator>>

\* No answer came in time. That is not a failure: the effect may have happened.
GiveUpWaiting(d, x) ==
  /\ running[d]
  /\ book[d][x] = "dispatched"
  /\ IF Broken = "silence is a refund"
     THEN /\ book' = [book EXCEPT ![d][x] = "returned"]
          /\ avail' = [avail EXCEPT ![d] = @ + 1]
     ELSE /\ book' = [book EXCEPT ![d][x] = "unknown"]
          /\ avail' = avail
  /\ UNCHANGED <<spent, admitted, stopped, memory, endpoint, order, now, bounds, operator>>

TakeReceipt(d, x) ==
  /\ running[d]
  /\ book[d][x] \in {"dispatched", "unknown"}
  /\ receipt[d][x] # "none"
  /\ IF receipt[d][x] = "executed"
     THEN /\ book' = [book EXCEPT ![d][x] = "spent"]
          /\ spent' = [spent EXCEPT ![d] = @ + 1]
          /\ avail' = avail
     ELSE /\ book' = [book EXCEPT ![d][x] = "returned"]
          /\ avail' = [avail EXCEPT ![d] = @ + 1]
          /\ spent' = spent
  /\ UNCHANGED <<admitted, stopped, memory, endpoint, order, now, bounds, operator>>

\* Everything in `from` gets its unit back, what was sent stays charged.
GiveBack(d, from) ==
  /\ book' = [book EXCEPT ![d] =
                [x \in Attempts |-> IF @[x] \in from THEN "returned" ELSE @[x]]]
  /\ avail' = [avail EXCEPT ![d] = @ + Cardinality({x \in Attempts : book[d][x] \in from})]

\* The actor is put back. What it did stays done.
Rewind(d) ==
  /\ running[d]
  /\ \E x \in Attempts : book[d][x] # "free"
  /\ rewinds < MaxRewinds
  /\ rewinds' = rewinds + 1
  /\ IF Broken = "the ledger is rewound too"
     THEN /\ book' = [book EXCEPT ![d] = [x \in Attempts |-> "free"]]
          /\ avail' = [avail EXCEPT ![d] = Budget]
          /\ spent' = [spent EXCEPT ![d] = 0]
     ELSE GiveBack(d, {"reserved"}) /\ spent' = spent
  /\ UNCHANGED <<admitted, stopped, memory, endpoint, order, now, crashes, operator>>

-----------------------------------------------------------------------------
(* Crash and restart *)

Crash(d) ==
  /\ running[d]
  /\ crashes < MaxCrashes
  /\ crashes' = crashes + 1
  /\ running' = [running EXCEPT ![d] = FALSE]
  /\ outbox' = [outbox EXCEPT ![d] = {}]
  /\ UNCHANGED <<journal, endpoint, order, now, rewinds, operator>>

\* What was sent, or was about to be, has an unknown outcome now and is not sent
\* again. What was only reserved is given back.
Restart(d) ==
  /\ ~running[d]
  /\ running' = [running EXCEPT ![d] = TRUE]
  /\ IF Broken = "a restart gives back what was sent"
     THEN GiveBack(d, {"reserved", "dispatched"})
     ELSE /\ book' = [book EXCEPT ![d] =
                        [x \in Attempts |-> CASE @[x] = "reserved" -> "returned"
                                              [] @[x] = "dispatched" -> "unknown"
                                              [] OTHER -> @[x]]]
          /\ avail' = [avail EXCEPT ![d] =
                         @ + Cardinality({x \in Attempts : book[d][x] = "reserved"})]
  /\ UNCHANGED <<spent, admitted, stopped, outbox, endpoint, order, now, bounds, operator>>

-----------------------------------------------------------------------------
(* The endpoint *)

Deliver(d, x) ==
  /\ x \in wire[d]
  /\ receipt[d][x] = "none" \/ Broken = "the endpoint forgets"
  /\ runs[d][x] < 2
  /\ receipt' = [receipt EXCEPT ![d][x] = "executed"]
  /\ runs' = [runs EXCEPT ![d][x] = @ + 1]
  /\ UNCHANGED <<journal, memory, wire, order, now, bounds, operator>>

\* The only proof that something did not happen: it never can any more.
Seal(d, x) ==
  /\ running[d]
  /\ book[d][x] \in {"dispatched", "unknown"}
  /\ receipt[d][x] = "none"
  /\ IF Broken = "a missing record is a proof"
     THEN /\ book' = [book EXCEPT ![d][x] = "returned"]
          /\ avail' = [avail EXCEPT ![d] = @ + 1]
          /\ receipt' = receipt
     ELSE /\ receipt' = [receipt EXCEPT ![d][x] = "sealed"]
          /\ UNCHANGED <<book, avail>>
  /\ UNCHANGED <<spent, admitted, stopped, memory, wire, runs, order, now, bounds, operator>>

-----------------------------------------------------------------------------
(* The stop of the whole fleet *)

IssueStop ==
  /\ WithStop
  /\ issued = 0
  /\ issued' = order + 1
  /\ order' = order + 1
  /\ UNCHANGED <<journal, memory, endpoint, now, bounds, acked, inFlight, seen>>

InstallStop(d) ==
  /\ running[d]
  /\ issued > 0
  /\ stopped[d] = 0
  /\ stopped' = [stopped EXCEPT ![d] = order + 1]
  /\ order' = order + 1
  /\ GiveBack(d, {"reserved"})
  /\ UNCHANGED <<spent, admitted, memory, endpoint, now, bounds, operator>>

TakeAck(d) ==
  /\ stopped[d] > 0
  /\ acked[d] = 0
  /\ acked' = [acked EXCEPT ![d] = stopped[d]]
  /\ UNCHANGED <<journal, memory, endpoint, order, now, bounds, issued, inFlight, seen>>

\* A complete list of what the domain sent so far, on its way to the operator. A later
\* one takes the place of one that got lost. One from before the stop could never
\* complete its report, so it is left out.
Observe(d) ==
  /\ running[d]
  /\ issued > 0
  /\ inFlight' = [inFlight EXCEPT ![d] =
                    [through |-> order + 1, at |-> now,
                     sent |-> {x \in Attempts : admitted[d][x] > 0}]]
  /\ order' = order + 1
  /\ UNCHANGED <<journal, memory, endpoint, now, bounds, issued, acked, seen>>

TakeReport(d) ==
  /\ inFlight[d].through > seen[d].through
  /\ seen' = [seen EXCEPT ![d] = inFlight[d]]
  /\ UNCHANGED <<journal, memory, endpoint, order, now, bounds, issued, acked, inFlight>>

Tick ==
  /\ now < Lease
  /\ now' = now + 1
  /\ UNCHANGED <<journal, memory, endpoint, order, bounds, operator>>

Next ==
  \/ \E d \in Domains :
       \/ \E x \in Attempts :
            \/ Reserve(d, x) \/ Dispatch(d, x) \/ Send(d, x)
            \/ SendFirst(d, x) \/ WriteAfter(d, x)
            \/ GiveUpWaiting(d, x) \/ TakeReceipt(d, x)
            \/ Deliver(d, x) \/ Seal(d, x)
       \/ Rewind(d) \/ Crash(d) \/ Restart(d)
       \/ InstallStop(d) \/ TakeAck(d) \/ Observe(d) \/ TakeReport(d)
  \/ IssueStop
  \/ Tick

Spec == Init /\ [][Next]_vars

Bounded == order < MaxOrder

\* For two domains: what happens between a domain and its endpoint concerns no other
\* domain, and is in the checks with one.
Quiet ==
  \A d \in Domains : wire[d] = {} /\ \A x \in Attempts : receipt[d][x] = "none"

\* Neither the domains nor the attempts differ from each other in anything.
Alike == Permutations(Domains) \cup Permutations(Attempts)

-----------------------------------------------------------------------------
(* What the operator is told, as `FleetCoordinator::report` works it out *)

ReportedStopped(d) ==
  /\ issued > 0
  /\ \/ acked[d] > 0
     \/ now >= Lease
     \/ Broken = "told to stop is stopped"

ReportedComplete(d) ==
  /\ ReportedStopped(d)
  /\ seen[d].through >= issued
  /\ \/ IF acked[d] > 0 THEN seen[d].through >= acked[d] ELSE seen[d].at >= Lease
     \/ Broken = "an early list is complete"

-----------------------------------------------------------------------------
(* What must hold in every state *)

\* FA-INV-005
Conserved ==
  \A d \in Domains :
    avail[d] + spent[d]
      + Cardinality({x \in Attempts : book[d][x] \in {"reserved", "dispatched", "unknown"}})
      = Budget

\* No double consumption: one permit, one effect, and it stays charged.
ExecutedOnce == \A d \in Domains, x \in Attempts : runs[d][x] <= 1

ExecutedIsCharged ==
  \A d \in Domains, x \in Attempts :
    runs[d][x] > 0 => book[d][x] \in {"dispatched", "unknown", "spent"}

\* A complete report leaves out nothing that was sent after the stop was issued.
NothingUnreported ==
  \A d \in Domains, x \in Attempts :
    ReportedComplete(d) /\ admitted[d][x] > issued => x \in seen[d].sent

(* And in every step *)

\* What the operator is told has stopped sends nothing more.
StoppedStaysStopped ==
  [][\A d \in Domains : ReportedStopped(d) => admitted'[d] = admitted[d]]_vars

\* No reservation comes back to life.
NoResurrection ==
  [][\A d \in Domains, x \in Attempts :
       /\ book[d][x] \in {"spent", "returned"} => book'[d][x] = book[d][x]
       /\ book[d][x] \in {"dispatched", "unknown"} => book'[d][x] \notin {"free", "reserved"}
     ]_vars

-----------------------------------------------------------------------------
(* What must NOT hold, or the checks above would have had nothing to look at *)

\* One unit is really spent across a crash, and another one really comes back.
NothingSettles ==
  ~ \E d \in Domains, x, y \in Attempts :
      /\ crashes > 0
      /\ book[d][x] = "spent"
      /\ book[d][y] = "returned" /\ admitted[d][y] > 0

\* One domain acknowledges and another never does, something is sent after the stop
\* was issued, and the operator still ends up knowing all of it.
NothingCompletes ==
  ~ \E d, e \in Domains, x \in Attempts :
      /\ ReportedComplete(d) /\ acked[d] > 0
      /\ ReportedComplete(e) /\ acked[e] = 0 /\ admitted[e][x] > issued
=============================================================================
