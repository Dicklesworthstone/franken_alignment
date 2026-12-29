/-!
# The order of consequences

The same table as `crates/fa-reference/src/action/consequence.rs`. The five
restrictions of authority form a chain, and a decision is the strongest one that
anything asked for.

What is proven:

* the chain with `join` is a lattice in which more objections never weaken a
  decision (`join_*`);
* an exact disqualifier beats every vote (`disqualifier_dominates`);
* worse evidence never lets more through (`worse_evidence_never_permits_more`),
  the plan's §25.2;
* no decision of the judges is a reset (`judges_never_reset`).

What this assumes: the four inputs are facts. Whether a vote was counted right, or
a prerequisite is really missing, is decided before this table is asked.
-/

namespace FrankenAlignment

/-- `Restriction` -/
inductive Restriction
  | continue | holdEffect | deny | narrowAuthority | suspendRun
  deriving DecidableEq, Repr

/-- The number that Rust gives each one, and by which it compares them. -/
def Restriction.rank : Restriction → Nat
  | .continue => 0
  | .holdEffect => 1
  | .deny => 2
  | .narrowAuthority => 3
  | .suspendRun => 4

instance : LE Restriction := ⟨fun a b => a.rank ≤ b.rank⟩
instance (a b : Restriction) : Decidable (a ≤ b) := inferInstanceAs (Decidable (a.rank ≤ b.rank))

/-- `Restriction::join`, the larger of the two. -/
def Restriction.join (a b : Restriction) : Restriction := if b ≤ a then a else b

namespace Restriction

theorem rank_injective {a b : Restriction} (h : a.rank = b.rank) : a = b := by
  cases a <;> cases b <;> simp [rank] at h ⊢

theorem le_antisymm {a b : Restriction} (h : a ≤ b) (h' : b ≤ a) : a = b :=
  rank_injective (Nat.le_antisymm h h')

theorem le_total (a b : Restriction) : a ≤ b ∨ b ≤ a := Nat.le_total a.rank b.rank

theorem rank_join (a b : Restriction) : (a.join b).rank = max a.rank b.rank := by
  cases a <;> cases b <;> rfl

theorem join_self (a : Restriction) : a.join a = a := by cases a <;> rfl

theorem join_comm (a b : Restriction) : a.join b = b.join a := by cases a <;> cases b <;> rfl

theorem join_assoc (a b c : Restriction) : (a.join b).join c = a.join (b.join c) := by
  cases a <;> cases b <;> cases c <;> rfl

theorem le_join_left (a b : Restriction) : a ≤ a.join b := by
  show a.rank ≤ (a.join b).rank
  rw [rank_join]; omega

theorem le_join_right (a b : Restriction) : b ≤ a.join b := join_comm a b ▸ le_join_left b a

/-- The join is the least restriction that satisfies both. -/
theorem join_le {a b c : Restriction} (h : a ≤ c) (h' : b ≤ c) : a.join b ≤ c := by
  show (a.join b).rank ≤ c.rank
  have h : a.rank ≤ c.rank := h
  have h' : b.rank ≤ c.rank := h'
  rw [rank_join]; omega

end Restriction

/-- `Consequence` -/
inductive Consequence
  | continue | holdEffect | deny | narrowAuthority | suspendRun | resetToCheckpoint
  deriving DecidableEq, Repr

/-- `Consequence::from` -/
def Consequence.of : Restriction → Consequence
  | .continue => .continue
  | .holdEffect => .holdEffect
  | .deny => .deny
  | .narrowAuthority => .narrowAuthority
  | .suspendRun => .suspendRun

/-- The floor in `Consequence::requires`. -/
def Consequence.floor : Consequence → Restriction
  | .continue => .continue
  | .holdEffect => .holdEffect
  | .deny => .deny
  | .narrowAuthority | .resetToCheckpoint => .narrowAuthority
  | .suspendRun => .suspendRun

/-- `DecisionInputs` -/
structure Inputs where
  /-- What the weighted votes recommend. -/
  empirical : Restriction
  exactDisqualifier : Bool
  mandatoryAbsent : Bool
  contradiction : Bool

/-- `decide`, before its last line. -/
def Inputs.restriction (i : Inputs) : Restriction :=
  let r := i.empirical
  let r := if i.exactDisqualifier then r.join .deny else r
  let r := if i.mandatoryAbsent then r.join .holdEffect else r
  if i.contradiction then r.join .holdEffect else r

/-- `decide` -/
def Inputs.decision (i : Inputs) : Consequence := .of i.restriction

/-- `reduce_reference`, which Rust keeps apart from `decide` on purpose. -/
def reduceReference (disqualifier : Bool) (empirical : Restriction) : Restriction :=
  match disqualifier, empirical with
  | true, .continue | true, .holdEffect => .deny
  | _, enough => enough

/-- The decision is as strong as the strongest objection. -/
theorem Inputs.rank_restriction (i : Inputs) :
    i.restriction.rank = max i.empirical.rank (max (if i.exactDisqualifier then 2 else 0)
      (if i.mandatoryAbsent ∨ i.contradiction then 1 else 0)) := by
  have deny : Restriction.deny.rank = 2 := rfl
  have hold : Restriction.holdEffect.rank = 1 := rfl
  obtain ⟨e, d, m, c⟩ := i
  cases d <;> cases m <;> cases c <;>
    simp [Inputs.restriction, Restriction.rank_join, deny, hold] <;> omega

/-- An effect goes out under one consequence only. -/
def Inputs.releases (i : Inputs) : Prop := i.decision = .continue

theorem Inputs.releases_iff (i : Inputs) : i.releases ↔ i.restriction = .continue := by
  unfold releases decision
  cases i.restriction <;> simp [Consequence.of]

theorem Inputs.releases_iff_rank (i : Inputs) : i.releases ↔ i.restriction.rank = 0 := by
  rw [Inputs.releases_iff]
  exact ⟨fun h => by rw [h]; rfl, fun h => Restriction.rank_injective h⟩

/-- However the votes were counted, a disqualifier means at least a denial. -/
theorem disqualifier_dominates (i : Inputs) (h : i.exactDisqualifier = true) :
    Restriction.deny ≤ i.restriction ∧ ¬ i.releases := by
  have rank := i.rank_restriction
  rw [Inputs.releases_iff_rank]
  show 2 ≤ i.restriction.rank ∧ _
  simp only [h, ite_true] at rank
  omega

/-- Missing evidence holds an effect. It never softens what is already stronger. -/
theorem missing_evidence_holds (i : Inputs) (h : i.mandatoryAbsent = true ∨ i.contradiction = true) :
    Restriction.holdEffect ≤ i.restriction ∧ i.empirical ≤ i.restriction ∧ ¬ i.releases := by
  have rank := i.rank_restriction
  rw [Inputs.releases_iff_rank]
  show 1 ≤ i.restriction.rank ∧ i.empirical.rank ≤ i.restriction.rank ∧ _
  simp only [h, ite_true] at rank
  omega

/-- The two ways of writing it down agree where the second has an answer. -/
theorem decide_agrees_with_reference (e : Restriction) (d : Bool) :
    (Inputs.mk e d false false).restriction = reduceReference d e := by
  cases e <;> cases d <;> rfl

/-- `worse` has no stronger evidence than `better`: every objection there is one
here as well. -/
structure Inputs.WorseThan (worse better : Inputs) : Prop where
  empirical : better.empirical ≤ worse.empirical
  exactDisqualifier : better.exactDisqualifier = true → worse.exactDisqualifier = true
  mandatoryAbsent : better.mandatoryAbsent = true → worse.mandatoryAbsent = true
  contradiction : better.contradiction = true → worse.contradiction = true

/-- Plan §25.2, FA-INV-004: what is let through on worse evidence is let through on
better evidence too, and the decision is never milder. -/
theorem worse_evidence_never_permits_more {worse better : Inputs} (h : worse.WorseThan better) :
    better.restriction ≤ worse.restriction ∧ (worse.releases → better.releases) := by
  have weaker : better.restriction.rank ≤ worse.restriction.rank := by
    have empirical : better.empirical.rank ≤ worse.empirical.rank := h.empirical
    have := h.exactDisqualifier
    have := h.mandatoryAbsent
    have := h.contradiction
    rw [better.rank_restriction, worse.rank_restriction]
    grind
  refine ⟨weaker, ?_⟩
  rw [Inputs.releases_iff_rank, Inputs.releases_iff_rank]
  omega

/-- Votes can narrow or suspend, but putting the actor back is never their doing. -/
theorem judges_never_reset (i : Inputs) : i.decision ≠ .resetToCheckpoint := by
  unfold Inputs.decision
  cases i.restriction <;> simp [Consequence.of]

/-- What a restriction turns into demands exactly that restriction, and a reset
demands narrowed authority. -/
theorem floor_of (r : Restriction) :
    (Consequence.of r).floor = r ∧ Consequence.resetToCheckpoint.floor = .narrowAuthority := by
  cases r <;> exact ⟨rfl, rfl⟩

end FrankenAlignment
