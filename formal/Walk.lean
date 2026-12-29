import FrankenAlignment.Ledger

/-!
Prints a long random walk through the ledger, one line for each step
(`lake env lean --run Walk.lean`):

    <request> = <ok or refusal> <available> <spent> <epoch> <incidents> <conserved> <stages>

`crates/fa-reference/src/ledger_walk.rs` replays the saved output on the real
`Rights`. The walk is the same every time. Two lines are not requests: `new`
starts over, and `set` puts numbers into the four counters that no request leads
to, so that the refusals at the end of the range are reached too.
-/

open FrankenAlignment

structure Dice where
  state : Nat

def Dice.roll (d : Dice) (sides : Nat) : Nat × Dice :=
  let state := (d.state * 6364136223846793005 + 1442695040888963407) % 2 ^ 64
  (state / 2 ^ 33 % sides, { state })

abbrev Roll := StateM Dice

def roll (sides : Nat) : Roll Nat := fun d => d.roll sides

def pick {α : Type} (options : List α) (other : α) : Roll α := do
  return options.getD (← roll options.length) other

/-- The numbers of the reservations in a walk are 1 to this one. -/
def slots : Nat := 8

def someEffect : Roll Effect := do
  let mut e : Effect :=
    { principal := "actor", target := "object:7", payload := [1], units := (← roll 4) + 1 }
  -- One thing is different in every second one, so that each is compared alone.
  match ← roll 18 with
  | 0 => e := { e with principal := "" }
  | 1 => e := { e with target := "" }
  | 2 => e := { e with units := 0 }
  | 3 => e := { e with principal := "helper" }
  | 4 => e := { e with target := "object:8" }
  | 5 => e := { e with payload := [] }
  | 6 => e := { e with payload := [1, 0] }
  | 7 => e := { e with units := maxU64 }
  | 8 => e := { e with units := maxU64 - 2 }
  | _ => pure ()
  return e

/-- What was reserved, or something that differs from it in one part only: a ledger
that forgets to compare that part would let it through. -/
def effectFor (r : Rights) (id : Nat) : Roll Effect := do
  match r.book.find id with
  | none => someEffect
  | some { effect := e, .. } =>
    match ← roll 12 with
    | 0 => return { e with principal := "helper-2" }
    | 1 => return { e with target := "object:9" }
    | 2 => return { e with payload := 0 :: e.payload }
    | 3 => return { e with units := if e.units = 1 then 2 else 1 }
    | _ => return e

def someOp (r : Rights) : Roll Op := do
  let any := (← roll slots) + 1
  let known := r.book.map Prod.fst
  let id ← if (← roll 12) = 0 then pure any else pick known any
  match ← roll 24 with
  | 0 => return .revoke
  | 1 | 2 | 3 | 4 | 5 | 6 | 7 => return .reserve any (← someEffect)
  | 8 | 9 | 10 | 11 | 12 | 13 => return .dispatch id (← effectFor r id)
  | 14 | 15 | 16 => return .markUnknown id
  | 17 | 18 => return .abort id
  | 19 | 20 | 21 | 22 => return .reconcile id ((← roll 2) = 0)
  | _ =>
    let mut keep := []
    for k in [1:slots + 1] do
      if (← roll 3) = 0 then keep := keep ++ [k]
    return .reset keep ((← roll 3) ≠ 0)

def word (s : String) : String := if s.isEmpty then "-" else s

def showEffect (e : Effect) : String :=
  s!"{word e.principal} {word e.target} {word (",".intercalate (e.payload.map toString))} {e.units}"

def showOp : Op → String
  | .revoke => "revoke"
  | .reserve id e => s!"reserve {id} {showEffect e}"
  | .dispatch id e => s!"dispatch {id} {showEffect e}"
  | .markUnknown id => s!"unknown {id}"
  | .abort id => s!"abort {id}"
  | .reconcile id occurred => s!"reconcile {id} {occurred}"
  | .reset keep incident => s!"reset {incident} {word (",".intercalate (keep.map toString))}"

def showRefusal : Refusal → String
  | .invalidInput => "InvalidInput"
  | .incomplete => "Incomplete"
  | .limit => "Limit"
  | .overflow => "Overflow"
  | .duplicate => "Duplicate"
  | .missing => "Missing"
  | .wrongState => "WrongState"
  | .stale => "Stale"
  | .binding => "Binding"

def showStage : Option Reservation → String
  | none => "-"
  | some x => match x.stage with
    | .reserved => "R"
    | .dispatched => "D"
    | .unknown => "U"
    | .committed => "C"
    | .aborted => "A"

def showState (r : Rights) : String :=
  let stages := String.join ((List.range slots).map fun k => showStage (r.book.find (k + 1)))
  s!"{r.available} {r.spent} {r.epoch} {r.incidents} {r.conserved} {stages}"

/-- Another value for one of the counters. -/
def poke (r : Rights) : Roll Rights := do
  match ← roll 7 with
  | 0 | 5 => return { r with available := maxU64 }
  | 1 => return { r with spent := maxU64 }
  | 2 => return { r with epoch := maxU64 }
  | 3 | 4 => return { r with incidents := maxU64 }
  | _ => return { r with available := ← roll 12 }

def walk (rounds steps : Nat) : StateT Dice IO Unit := do
  let run {α : Type} (action : Roll α) : StateT Dice IO α := fun d => pure (action.run d)
  for _ in [0:rounds] do
    let total ← run (pick [10, 20, 20, 20, maxU64, maxU64] 0)
    let mut r := Rights.new total
    IO.println s!"new {total} = ok {showState r}"
    for _ in [0:steps] do
      if (← run (roll 16)) = 0 then
        r ← run (poke r)
        IO.println s!"set {r.available} {r.spent} {r.epoch} {r.incidents} = ok {showState r}"
      else
        let op ← run (someOp r)
        let word := match r.step op with
          | .ok _ => "ok"
          | .error why => showRefusal why
        r := r.run [op]
        IO.println s!"{showOp op} = {word} {showState r}"

def main : IO Unit := do
  discard <| (walk 60 40).run { state := 20261229 }
