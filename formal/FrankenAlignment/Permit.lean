import FrankenAlignment.Conservation

/-!
# The permit law

The same machine as `ReferenceAuthority` in `crates/fa-reference/src/action.rs`:
an attempt is proposed, prepared, reviewed, authorized and dispatched, and only
its own permit for exactly its own action gets it through the last step.

What is proven, for every list of requests in any order:

* a dispatch has met every condition of the plan's §25.1 (`permit_law`);
* a permit works once (`permit_works_once`);
* after a revocation no earlier permit works (`revoked_permit_never_works`);
* nothing is dispatched for a branch or an experiment (`branch_sends_nothing`).

What this model assumes, besides `Ledger.lean`:

* A judgment, a snapshot and the check of one against the other are given from
  outside (`Evidence`). The theorems hold for every such check, also a wrong one.
* Two authorities have the same `issuer` only if they are the same one. In Rust it
  is the address of a private allocation. A permit cannot be made or copied by the
  caller there; here nothing says so, and no theorem needs it.
* An action is compared as a whole. It has been frozen, so it has a target and the
  one supported version, and its bounds were checked.
-/

namespace FrankenAlignment

structure Scope where
  tenant : Nat
  principal : Nat
  run : Nat
  branch : Nat
  authority : Nat
  /-- An experiment has no effects, so this is false for one. -/
  forEffect : Bool
  deriving DecidableEq

structure Target where
  adapter : Nat
  object : Nat
  contractVersion : Nat
  expectedVersion : Nat
  generation : Nat
  deriving DecidableEq

structure Action (Witnesses : Type) where
  scope : Scope
  target : Target
  payload : List UInt8
  witnesses : Witnesses
  policyEpoch : Nat
  deadline : Nat
  units : Nat
  deriving DecidableEq

/-- `FrozenAction::effect` -/
def Action.effect {W : Type} (a : Action W) : Effect :=
  { principal := toString a.scope.principal, target := toString a.target.object
    payload := a.payload, units := a.units }

/-- What the reference takes from elsewhere: judgments, snapshots, and
`Judgment::valid_at`. -/
class Evidence (W J S : Type) where
  witnesses : J → W
  validAt : J → S → Except Refusal Bool

/-- `ActionState` -/
inductive Phase
  | proposed | prepared | reviewing | authorized | dispatching | confirmed | denied
  | cancelled | unknown | confirmedNotExecuted | irrecoverablyUnknown
  deriving DecidableEq

structure Attempt (W J : Type) where
  action : Action W
  phase : Phase
  judgment : Option J

structure Permit (W : Type) where
  issuer : Nat
  attempt : Nat
  action : Action W

structure Authority (W J : Type) where
  issuer : Nat
  scope : Scope
  maxAttempts : Nat
  elapsed : Option Nat
  rights : Rights
  /-- How many attempts there are. The table itself is a function. -/
  count : Nat
  attempts : Nat → Option (Attempt W J)

section
variable {W J S : Type} [DecidableEq W] [Evidence W J S]

namespace Authority

def put (a : Authority W J) (id : Nat) (new : Attempt W J) : Authority W J :=
  { a with attempts := fun k => if k = id then some new else a.attempts k }

/-- `ReferenceAuthority::attempt_at` -/
def attemptAt (a : Authority W J) (id : Nat) (phase : Phase) : Except Refusal (Attempt W J) :=
  match a.attempts id with
  | none => .error .missing
  | some x => if x.phase ≠ phase then .error .wrongState else .ok x

/-- `ReferenceAuthority::validate_current` -/
def validateCurrent (a : Authority W J) (action : Action W) : Except Refusal Unit :=
  if action.scope ≠ a.scope ∨ action.scope.forEffect = false then .error .binding
  else if action.policyEpoch ≠ a.rights.epoch then .error .stale
  else match a.elapsed with
    | none => .error .incomplete
    | some now => if action.deadline ≤ now then .error .stale else .ok ()

/-- `ReferenceAuthority::observe_time` -/
def observeTime (a : Authority W J) (now : Nat) : Except Refusal (Authority W J) :=
  match a.elapsed with
  | none => .ok { a with elapsed := some now }
  | some before =>
    if now < before then .error .stale else .ok { a with elapsed := some now }

/-- `ReferenceAuthority::propose` -/
def propose (a : Authority W J) (id : Nat) (action : Action W) : Except Refusal (Authority W J) :=
  if id = 0 then .error .invalidInput
  else if (a.attempts id).isSome then .error .duplicate
  else if a.maxAttempts ≤ a.count then .error .limit
  else .ok { a.put id { action, phase := .proposed, judgment := none } with count := a.count + 1 }

/-- `ReferenceAuthority::prepare` -/
def prepare (a : Authority W J) (id : Nat) : Except Refusal (Authority W J) := do
  let x ← a.attemptAt id .proposed
  a.validateCurrent x.action
  return a.put id { x with phase := .prepared }

/-- `ReferenceAuthority::begin_review` -/
def beginReview (a : Authority W J) (id : Nat) : Except Refusal (Authority W J) := do
  let x ← a.attemptAt id .prepared
  return a.put id { x with phase := .reviewing }

/-- `ReferenceAuthority::authorize`. The permit is what the caller gets besides. -/
def authorize (a : Authority W J) (id : Nat) (judgment : J) (snapshot : S) :
    Except Refusal (Authority W J × Permit W) := do
  let x ← a.attemptAt id .reviewing
  a.validateCurrent x.action
  if Evidence.witnesses S judgment ≠ x.action.witnesses then throw .binding
  if !(← Evidence.validAt W judgment snapshot) then throw .binding
  let rights ← a.rights.reserve id x.action.effect
  return ({ a.put id { x with phase := .authorized, judgment := some judgment } with rights },
    { issuer := a.issuer, attempt := id, action := x.action })

/-- `ReferenceAuthority::dispatch` -/
def dispatch (a : Authority W J) (permit : Permit W) (action : Action W) (snapshot : S) :
    Except Refusal (Authority W J) := do
  if a.issuer ≠ permit.issuer then throw .binding
  let x ← a.attemptAt permit.attempt .authorized
  if x.action ≠ permit.action ∨ x.action ≠ action then throw .binding
  a.validateCurrent action
  match x.judgment with
  | none => throw .incomplete
  | some judgment =>
    if !(← Evidence.validAt W judgment snapshot) then throw .binding
    let rights ← a.rights.dispatch permit.attempt action.effect
    return { a.put permit.attempt { x with phase := .dispatching } with rights }

/-- `ReferenceAuthority::stop_before_dispatch`, for `cancel` and `deny`. -/
def stop (a : Authority W J) (id : Nat) (last : Phase) : Except Refusal (Authority W J) :=
  match a.attempts id with
  | none => .error .missing
  | some x =>
    match x.phase with
    | .authorized => do
      let rights ← a.rights.abort id
      return { a.put id { x with phase := last } with rights }
    | .proposed | .prepared | .reviewing => .ok (a.put id { x with phase := last })
    | _ => .error .wrongState

/-- `ReferenceAuthority::mark_unknown` -/
def markUnknown (a : Authority W J) (id : Nat) : Except Refusal (Authority W J) := do
  let x ← a.attemptAt id .dispatching
  let rights ← a.rights.markUnknown id
  return { a.put id { x with phase := .unknown } with rights }

/-- `ReferenceAuthority::record_trusted_outcome` -/
def recordOutcome (a : Authority W J) (id : Nat) (executed : Bool) :
    Except Refusal (Authority W J) :=
  match a.attempts id with
  | none => .error .missing
  | some x =>
    if x.phase ≠ .dispatching ∧ x.phase ≠ .unknown then .error .wrongState
    else do
      let rights ← a.rights.reconcile id executed
      let phase := if executed then .confirmed else .confirmedNotExecuted
      return { a.put id { x with phase } with rights }

/-- `ReferenceAuthority::mark_irrecoverable`. The budget stays charged. -/
def markIrrecoverable (a : Authority W J) (id : Nat) : Except Refusal (Authority W J) := do
  let x ← a.attemptAt id .unknown
  return a.put id { x with phase := .irrecoverablyUnknown }

/-- `ReferenceAuthority::revoke_epoch` -/
def revoke (a : Authority W J) : Except Refusal (Authority W J) := do
  let rights ← a.rights.revoke
  return { a with rights }

end Authority

/-- Everything that can be asked of an authority. -/
inductive Request (W J S : Type)
  | observeTime (now : Nat)
  | propose (id : Nat) (action : Action W)
  | prepare (id : Nat)
  | beginReview (id : Nat)
  | authorize (id : Nat) (judgment : J) (snapshot : S)
  | dispatch (permit : Permit W) (action : Action W) (snapshot : S)
  | cancel (id : Nat)
  | deny (id : Nat)
  | markUnknown (id : Nat)
  | recordOutcome (id : Nat) (executed : Bool)
  | markIrrecoverable (id : Nat)
  | revoke

namespace Authority

def step (a : Authority W J) : Request W J S → Except Refusal (Authority W J)
  | .observeTime now => a.observeTime now
  | .propose id action => a.propose id action
  | .prepare id => a.prepare id
  | .beginReview id => a.beginReview id
  | .authorize id judgment snapshot => (a.authorize id judgment snapshot).map Prod.fst
  | .dispatch permit action snapshot => a.dispatch permit action snapshot
  | .cancel id => a.stop id .cancelled
  | .deny id => a.stop id .denied
  | .markUnknown id => a.markUnknown id
  | .recordOutcome id executed => a.recordOutcome id executed
  | .markIrrecoverable id => a.markIrrecoverable id
  | .revoke => a.revoke

def run (a : Authority W J) : List (Request W J S) → Authority W J
  | [] => a
  | request :: rest =>
    match a.step request with
    | .ok next => next.run rest
    | .error _ => a.run rest

end Authority

/-! ## The law -/

/-- `Dispatchable(a, p, s)` of the plan's §25.1, in its order. The action itself
stands where the plan has its digest, which is the stronger demand. -/
structure Dispatchable (a : Authority W J) (permit : Permit W) (action : Action W) (snapshot : S) :
    Prop where
  validIssuer : permit.issuer = a.issuer
  sameAction : permit.action = action
  sameScope : action.scope = a.scope ∧ action.scope.forEffect = true
  currentEpoch : action.policyEpoch = a.rights.epoch
  fresh : ∃ now, a.elapsed = some now ∧ now < action.deadline
  prerequisites : ∃ x judgment, a.attempts permit.attempt = some x ∧ x.phase = .authorized ∧
    x.judgment = some judgment ∧ Evidence.validAt W judgment snapshot = .ok true
  /-- Owned, and not spent. -/
  reservation : ∃ x, a.rights.book.find permit.attempt = some x ∧ x.stage = .reserved ∧
    x.epoch = a.rights.epoch ∧ x.effect = action.effect

/-- FA-INV-001, 002 and 003: nothing is dispatched that does not meet the law, and
the same step marks its reservation as used. -/
theorem permit_law {a next : Authority W J} {permit : Permit W} {action : Action W} {snapshot : S}
    (h : a.dispatch permit action snapshot = .ok next) :
    Dispatchable a permit action snapshot ∧
      a.rights.dispatch permit.attempt action.effect = .ok next.rights := by
  simp only [Authority.dispatch, Authority.attemptAt, Authority.validateCurrent, bind, Except.bind,
    pure, Except.pure, throw, throwThe, MonadExceptOf.throw] at h
  repeat' split at h
  all_goals try contradiction
  rename_i issuer _ x found same _ _ current _ judgment judged _ ok valid yes _ rights sent
  injection h with h
  subst h
  have attempt : a.attempts permit.attempt = some x ∧ x.phase = .authorized := by
    split at found <;> grind
  have now : action.scope = a.scope ∧ action.scope.forEffect = true ∧
      action.policyEpoch = a.rights.epoch ∧ ∃ now, a.elapsed = some now ∧ now < action.deadline := by
    split at current
    · contradiction
    split at current
    · contradiction
    split at current <;> grind
  obtain ⟨y, held, stage, epoch, effect, _⟩ := Rights.dispatch_requires sent
  refine ⟨⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩, sent⟩
  · grind
  · grind
  · exact ⟨now.1, now.2.1⟩
  · exact now.2.2.1
  · exact now.2.2.2
  · exact ⟨x, judgment, attempt.1, attempt.2, judged, by grind⟩
  · exact ⟨y, held, stage, epoch, effect⟩

/-- What a permit is made from: an action of the current epoch, whose units were
reserved in the same step. -/
theorem authorize_requires {a next : Authority W J} {permit : Permit W} {id : Nat} {judgment : J}
    {snapshot : S} (h : a.authorize id judgment snapshot = .ok (next, permit)) :
    ∃ x, a.attempts id = some x ∧ a.rights.reserve id x.action.effect = .ok next.rights ∧
      permit.action = x.action ∧ permit.attempt = id ∧ permit.issuer = a.issuer ∧
      permit.action.policyEpoch = a.rights.epoch := by
  simp only [Authority.authorize, Authority.attemptAt, Authority.validateCurrent, bind, Except.bind,
    pure, Except.pure, throw, throwThe, MonadExceptOf.throw] at h
  repeat' split at h
  all_goals try contradiction
  rename_i _ x found _ _ current _ _ _ _ _ _ rights reserved
  injection h with h
  injection h with first second
  subst first second
  have attempt : a.attempts id = some x := by split at found <;> grind
  have epoch : x.action.policyEpoch = a.rights.epoch := by
    split at current
    · contradiction
    split at current
    · contradiction
    · grind
  exact ⟨x, attempt, reserved, rfl, rfl, rfl, epoch⟩

omit [DecidableEq W] in
theorem stop_rights {a next : Authority W J} {id : Nat} {last : Phase}
    (h : a.stop id last = .ok next) :
    next.rights = a.rights ∨ ∃ op, a.rights.step op = .ok next.rights := by
  simp only [Authority.stop, Authority.put, bind, Except.bind, pure, Except.pure] at h
  split at h
  · contradiction
  split at h
  · split at h
    · contradiction
    · injection h with h
      subst h
      exact .inr ⟨.abort id, by assumption⟩
  all_goals first
    | contradiction
    | (injection h with h; subst h; exact .inl rfl)

/-- Whatever is asked of an authority, its ledger only ever takes its own steps. -/
theorem Authority.step_rights {a next : Authority W J} {request : Request W J S}
    (h : a.step request = .ok next) :
    next.rights = a.rights ∨ ∃ op, a.rights.step op = .ok next.rights := by
  cases request with
  | dispatch permit action snapshot =>
    exact .inr ⟨.dispatch permit.attempt action.effect, (permit_law h).2⟩
  | authorize id judgment snapshot =>
    simp only [Authority.step] at h
    cases made : a.authorize id judgment snapshot with
    | error _ => simp [made, Except.map] at h
    | ok pair =>
      simp only [made, Except.map] at h
      injection h with h
      subst h
      obtain ⟨x, _, reserved, _⟩ := authorize_requires made
      exact .inr ⟨.reserve id x.action.effect, reserved⟩
  | revoke =>
    simp only [Authority.step, Authority.revoke, bind, Except.bind, pure, Except.pure] at h
    split at h
    · contradiction
    · injection h with h
      subst h
      exact .inr ⟨.revoke, by assumption⟩
  | markUnknown id =>
    simp only [Authority.step, Authority.markUnknown, bind, Except.bind, pure, Except.pure] at h
    split at h
    · contradiction
    split at h
    · contradiction
    · injection h with h
      subst h
      exact .inr ⟨.markUnknown id, by assumption⟩
  | recordOutcome id executed =>
    simp only [Authority.step, Authority.recordOutcome, bind, Except.bind, pure, Except.pure] at h
    split at h
    · contradiction
    split at h
    · contradiction
    split at h
    · contradiction
    · injection h with h
      subst h
      exact .inr ⟨.reconcile id executed, by assumption⟩
  | cancel id => exact stop_rights h
  | deny id => exact stop_rights h
  | observeTime now =>
    simp only [Authority.step, Authority.observeTime] at h
    grind
  | propose id action =>
    simp only [Authority.step, Authority.propose, Authority.put] at h
    grind
  | prepare id =>
    simp only [Authority.step, Authority.prepare, Authority.put, bind, Except.bind, pure,
      Except.pure] at h
    grind
  | beginReview id =>
    simp only [Authority.step, Authority.beginReview, Authority.put, bind, Except.bind, pure,
      Except.pure] at h
    grind
  | markIrrecoverable id =>
    simp only [Authority.step, Authority.markIrrecoverable, Authority.put, bind, Except.bind, pure,
      Except.pure] at h
    grind

theorem Authority.run_rights (a : Authority W J) (requests : List (Request W J S)) :
    ∃ ops, (a.run requests).rights = a.rights.run ops := by
  induction requests generalizing a with
  | nil => exact ⟨[], rfl⟩
  | cons request rest ih =>
    unfold Authority.run
    cases h : a.step request with
    | error _ => exact ih a
    | ok next =>
      obtain ⟨ops, later⟩ := ih next
      rcases Authority.step_rights h with same | ⟨op, one⟩
      · exact ⟨ops, by rw [← same]; exact later⟩
      · exact ⟨op :: ops, by simp only [Rights.run, one]; exact later⟩

/-- FA-INV-002: once a permit was used, no permit for the same attempt works
again, whatever is asked for in between. -/
theorem permit_works_once {a next : Authority W J} {permit : Permit W} {action : Action W}
    {snapshot : S} (h : a.dispatch permit action snapshot = .ok next)
    (between : List (Request W J S)) (permit' : Permit W) (same : permit'.attempt = permit.attempt)
    (action' : Action W) (snapshot' : S) :
    ∀ later, (next.run between).dispatch permit' action' snapshot' ≠ .ok later := by
  intro later again
  obtain ⟨ops, rights⟩ := Authority.run_rights next between
  have second := (permit_law again).2
  rw [rights, same, sent_at_most_once (permit_law h).2 ops action'.effect] at second
  contradiction

/-- FA-INV-003: a permit that was made before a revocation never works after it,
not even if the same action is asked for again. -/
theorem revoked_permit_never_works {a made revoked : Authority W J} {permit : Permit W} {id : Nat}
    {judgment : J} {snapshot : S} (h : a.authorize id judgment snapshot = .ok (made, permit))
    (between : List (Request W J S)) (cut : (made.run between).revoke = .ok revoked)
    (after : List (Request W J S)) (action : Action W) (snapshot' : S) :
    ∀ next, (revoked.run after).dispatch permit action snapshot' ≠ .ok next := by
  intro next sent
  obtain ⟨x, _, reserved, _, _, _, epoch⟩ := authorize_requires h
  have start : a.rights.epoch ≤ made.rights.epoch :=
    (Rights.step_forward (op := .reserve id x.action.effect) reserved).2.1
  obtain ⟨ops, middle⟩ := Authority.run_rights made between
  have first := (Rights.run_forward made.rights ops).2.1
  rw [← middle] at first
  have higher : revoked.rights.epoch = (made.run between).rights.epoch + 1 := by
    simp only [Authority.revoke, bind, Except.bind, pure, Except.pure] at cut
    grind [Rights.revoke, checkedAdd]
  obtain ⟨ops', last⟩ := Authority.run_rights revoked after
  have second := (Rights.run_forward revoked.rights ops').2.1
  rw [← last] at second
  have law := (permit_law sent).1
  have : permit.action.policyEpoch = (revoked.run after).rights.epoch := by
    rw [law.sameAction]; exact law.currentEpoch
  omega

/-- An authority never comes to stand for another scope. -/
theorem Authority.step_scope {a next : Authority W J} {request : Request W J S}
    (h : a.step request = .ok next) : next.scope = a.scope := by
  cases request <;>
    simp only [Authority.step, Authority.observeTime, Authority.propose, Authority.prepare,
      Authority.beginReview, Authority.authorize, Authority.dispatch, Authority.stop,
      Authority.markUnknown, Authority.recordOutcome, Authority.markIrrecoverable,
      Authority.revoke, Authority.put, Except.map, bind, Except.bind, pure, Except.pure, throw,
      throwThe, MonadExceptOf.throw] at h <;>
    first
    | grind
    | (repeat' split at h) <;> first
      | contradiction
      | (injection h with h; subst h; rfl)

theorem Authority.run_scope (a : Authority W J) (requests : List (Request W J S)) :
    (a.run requests).scope = a.scope := by
  induction requests generalizing a with
  | nil => rfl
  | cons request rest ih =>
    unfold Authority.run
    cases h : a.step request with
    | error _ => exact ih a
    | ok next => exact (ih next).trans (Authority.step_scope h)

/-- A branch has a scope of its own, marked as an experiment, and no authority. The
one of the run it came from sends nothing for it, whatever was asked for before. -/
theorem branch_sends_nothing (a : Authority W J) (requests : List (Request W J S))
    (permit : Permit W) (action : Action W) (snapshot : S)
    (branch : action.scope ≠ a.scope ∨ action.scope.forEffect = false) :
    ∀ next, (a.run requests).dispatch permit action snapshot ≠ .ok next := by
  intro next sent
  have scope := (permit_law sent).1.sameScope
  rw [Authority.run_scope] at scope
  rcases branch with other | experiment
  · exact other scope.1
  · rw [scope.2] at experiment
    contradiction

end

end FrankenAlignment
