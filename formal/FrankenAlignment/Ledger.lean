/-!
# The rights ledger

The same machine as `Rights` in `crates/fa-reference/src/logical_core.rs`: the
same operations, the same order of checks, the same refusals. `MIRROR.md` has the
pairs, and a Rust test replays a long walk of this model on the real one.

What this model assumes, and Rust or its caller has to provide:

* A `u64` is a natural number that stays at or below `maxU64`. Every addition that
  could leave that range is a `checkedAdd` here because it is one there.
* An operation that is refused changes nothing. Here that holds by construction,
  because a refusal carries no new state. In Rust it is a property of the code.
* One operation runs at a time. The model has no threads, no crash and no disk.
* The word of the caller about a remote effect (`reconcile`) is the truth.
-/

namespace FrankenAlignment

def maxU64 : Nat := 2 ^ 64 - 1

def checkedAdd (a b : Nat) : Option Nat :=
  if a + b ≤ maxU64 then some (a + b) else none

/-- The errors of the reference that this ledger or its owner can return. -/
inductive Refusal
  | invalidInput | incomplete | limit | overflow | duplicate | missing | wrongState | stale | binding
  deriving DecidableEq, Repr

/-- What is to be done, bound exactly: another payload is another effect. -/
structure Effect where
  principal : String
  target : String
  payload : List UInt8
  units : Nat
  deriving DecidableEq, Repr

inductive Stage
  | reserved | dispatched | unknown | committed | aborted
  deriving DecidableEq, Repr

structure Reservation where
  effect : Effect
  epoch : Nat
  stage : Stage
  deriving DecidableEq, Repr

/-- The reservations by number. The Rust map has each number once. Here a second
entry with the same number could never be found, and no operation makes one. -/
abbrev Book := List (Nat × Reservation)

def Book.find (id : Nat) : Book → Option Reservation
  | [] => none
  | (k, x) :: rest => if k = id then some x else Book.find id rest

def Book.put (id : Nat) (new : Reservation) : Book → Book
  | [] => [(id, new)]
  | (k, x) :: rest => if k = id then (k, new) :: rest else (k, x) :: Book.put id new rest

structure Rights where
  total : Nat
  available : Nat
  spent : Nat
  epoch : Nat
  incidents : Nat
  book : Book
  deriving DecidableEq, Repr

def Rights.new (total : Nat) : Rights :=
  { total, available := total, spent := 0, epoch := 0, incidents := 0, book := [] }

/-! ## The sum that must never change -/

/-- Neither returned nor known to be spent. An unknown outcome still holds. -/
def Stage.holds : Stage → Bool
  | .reserved | .dispatched | .unknown => true
  | .committed | .aborted => false

def Reservation.held (x : Reservation) : Nat :=
  if x.stage.holds then x.effect.units else 0

def Book.held : Book → Nat
  | [] => 0
  | (_, x) :: rest => x.held + Book.held rest

/-- `B = A + R + S`, over numbers without a limit. -/
def Rights.Conserved (r : Rights) : Prop :=
  r.book.held + r.available + r.spent = r.total

/-- The sum as Rust computes it: from left to right, given up at the first overflow. -/
def Book.heldChecked (sum : Nat) : Book → Option Nat
  | [] => some sum
  | (_, x) :: rest =>
    if x.stage.holds then
      match checkedAdd sum x.effect.units with
      | some next => Book.heldChecked next rest
      | none => none
    else Book.heldChecked sum rest

/-- `Rights::conserved`. -/
def Rights.conserved (r : Rights) : Bool :=
  match r.book.heldChecked 0 with
  | none => false
  | some held =>
    match checkedAdd held r.available with
    | none => false
    | some sum => checkedAdd sum r.spent == some r.total

/-! ## The operations -/

/-- One entry goes to its next stage. -/
def Rights.move (r : Rights) (id : Nat) (x : Reservation) (stage : Stage) : Rights :=
  { r with book := r.book.put id { x with stage } }

/-- `Rights::revoke_epoch` -/
def Rights.revoke (r : Rights) : Except Refusal Rights :=
  match checkedAdd r.epoch 1 with
  | none => .error .overflow
  | some epoch => .ok { r with epoch }

/-- `Rights::reserve` -/
def Rights.reserve (r : Rights) (id : Nat) (e : Effect) : Except Refusal Rights :=
  if (r.book.find id).isSome then .error .duplicate
  else if e.units = 0 ∨ e.principal = "" ∨ e.target = "" then .error .invalidInput
  else if r.available < e.units then .error .limit
  else .ok { r with
    available := r.available - e.units
    book := r.book.put id { effect := e, epoch := r.epoch, stage := .reserved } }

/-- `Rights::dispatch` -/
def Rights.dispatch (r : Rights) (id : Nat) (e : Effect) : Except Refusal Rights :=
  match r.book.find id with
  | none => .error .missing
  | some x =>
    if x.stage ≠ .reserved then .error .wrongState
    else if x.epoch ≠ r.epoch then .error .stale
    else if x.effect ≠ e then .error .binding
    else .ok (r.move id x .dispatched)

/-- `Rights::mark_unknown` -/
def Rights.markUnknown (r : Rights) (id : Nat) : Except Refusal Rights :=
  match r.book.find id with
  | none => .error .missing
  | some x =>
    if x.stage ≠ .dispatched then .error .wrongState
    else .ok (r.move id x .unknown)

/-- `Rights::abort_before_dispatch` -/
def Rights.abort (r : Rights) (id : Nat) : Except Refusal Rights :=
  match r.book.find id with
  | none => .error .missing
  | some x =>
    if x.stage ≠ .reserved then .error .wrongState
    else match checkedAdd r.available x.effect.units with
      | none => .error .overflow
      | some available => .ok { r.move id x .aborted with available }

/-- `Rights::reconcile` -/
def Rights.reconcile (r : Rights) (id : Nat) (occurred : Bool) : Except Refusal Rights :=
  match r.book.find id with
  | none => .error .missing
  | some x =>
    if x.stage ≠ .dispatched ∧ x.stage ≠ .unknown then .error .wrongState
    else if occurred then
      match checkedAdd r.spent x.effect.units with
      | none => .error .overflow
      | some spent => .ok { r.move id x .committed with spent }
    else
      match checkedAdd r.available x.effect.units with
      | none => .error .overflow
      | some available => .ok { r.move id x .aborted with available }

/-- What a reset takes back: work that was only reserved and is not kept. -/
def Reservation.returns (keep : List Nat) (id : Nat) (x : Reservation) : Bool :=
  !keep.contains id && x.stage == .reserved

def Book.refund (keep : List Nat) (sum : Nat) : Book → Option Nat
  | [] => some sum
  | (k, x) :: rest =>
    if x.returns keep k then
      match checkedAdd sum x.effect.units with
      | some next => Book.refund keep next rest
      | none => none
    else Book.refund keep sum rest

def Book.withdraw (keep : List Nat) : Book → Book
  | [] => []
  | (k, x) :: rest =>
    (k, if x.returns keep k then { x with stage := .aborted } else x) :: Book.withdraw keep rest

/-- `Rights::return_to_checkpoint`. With `incident` it is `reset_to_checkpoint`. -/
def Rights.reset (r : Rights) (keep : List Nat) (incident : Bool) : Except Refusal Rights :=
  if !r.conserved then .error .wrongState
  else match r.book.refund keep 0 with
    | none => .error .overflow
    | some back => match checkedAdd r.available back with
      | none => .error .overflow
      | some available => match checkedAdd r.incidents (if incident then 1 else 0) with
        | none => .error .overflow
        | some incidents =>
          let next := { r with available, incidents, book := r.book.withdraw keep }
          if next.conserved then .ok next else .error .wrongState

inductive Op
  | revoke
  | reserve (id : Nat) (e : Effect)
  | dispatch (id : Nat) (e : Effect)
  | markUnknown (id : Nat)
  | abort (id : Nat)
  | reconcile (id : Nat) (occurred : Bool)
  | reset (keep : List Nat) (incident : Bool)
  deriving Repr

def Rights.step (r : Rights) : Op → Except Refusal Rights
  | .revoke => r.revoke
  | .reserve id e => r.reserve id e
  | .dispatch id e => r.dispatch id e
  | .markUnknown id => r.markUnknown id
  | .abort id => r.abort id
  | .reconcile id occurred => r.reconcile id occurred
  | .reset keep incident => r.reset keep incident

/-- One request after the other, in any order. A refused one changes nothing. -/
def Rights.run (r : Rights) : List Op → Rights
  | [] => r
  | op :: rest =>
    match r.step op with
    | .ok next => next.run rest
    | .error _ => r.run rest

/-! ## One example for each operation

The same steps as in the tests of `lib.rs`. `decide` runs the model. -/

namespace Example

def write : Effect := { principal := "actor", target := "object:7", payload := [1], units := 3 }
def after (ops : List Op) : Rights := (Rights.new 10).run ops
def refusal (r : Rights) (op : Op) : Option Refusal :=
  match r.step op with
  | .ok _ => none
  | .error why => some why
def look (r : Rights) : Nat × Nat × Nat × Nat := (r.available, r.spent, r.epoch, r.incidents)

example : look (after [.reserve 1 write]) = (7, 0, 0, 0) := by decide
example : refusal (after [.reserve 1 write]) (.reserve 1 write) = some .duplicate := by decide
example : refusal (after []) (.reserve 1 { write with units := 11 }) = some .limit := by decide
example : refusal (after []) (.reserve 1 { write with units := 0 }) = some .invalidInput := by decide

example : ((after [.reserve 1 write, .dispatch 1 write]).book.find 1).map (·.stage)
    = some .dispatched := by decide
example : refusal (after [.reserve 1 write]) (.dispatch 1 { write with payload := [1, 0] })
    = some .binding := by decide
example : refusal (after [.reserve 1 write, .dispatch 1 write]) (.dispatch 1 write)
    = some .wrongState := by decide
example : refusal (after [.reserve 1 write, .revoke]) (.dispatch 1 write) = some .stale := by decide
example : refusal (after []) (.dispatch 1 write) = some .missing := by decide

example : look (after [.reserve 1 write, .abort 1]) = (10, 0, 0, 0) := by decide
/-- An unknown outcome is not given back by calling it off. -/
example : refusal (after [.reserve 1 write, .dispatch 1 write, .markUnknown 1]) (.abort 1)
    = some .wrongState := by decide

example : look (after [.reserve 1 write, .dispatch 1 write, .reconcile 1 true]) = (7, 3, 0, 0) := by
  decide
example : look (after [.reserve 1 write, .dispatch 1 write, .markUnknown 1, .reconcile 1 false])
    = (10, 0, 0, 0) := by decide

/-- A reset gives back what was only reserved. What was sent stays charged. -/
example : look (after [.reserve 1 write, .dispatch 1 write, .reserve 2 write, .reserve 3 write,
    .revoke, .reset [3] true]) = (4, 0, 1, 1) := by decide
/-- Put back without a cause, it counts no incident. -/
example : look (after [.reserve 1 write, .reset [] false]) = (10, 0, 0, 0) := by decide

end Example

end FrankenAlignment
