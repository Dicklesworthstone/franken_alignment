import FrankenAlignment.Ledger

/-!
# What the ledger can never do

For every ledger that starts with a budget and every list of requests, in any
order, refused ones included:

* the budget is exactly what is available, held and spent (`run_conserves`);
* nothing is sent twice (`sent_at_most_once`);
* after a revocation nothing is sent that was reserved before (`revoked_is_never_sent`);
* a reset touches nothing that was sent, spent or revoked (`reset_keeps_the_past`).

The assumptions are those of `Ledger.lean`, and that the budget is a `u64`.
-/

namespace FrankenAlignment

/-! ## The book -/

theorem Book.find_put_same (book : Book) (id : Nat) (x : Reservation) :
    (book.put id x).find id = some x := by
  induction book with
  | nil => simp [Book.put, Book.find]
  | cons entry rest ih => obtain ⟨k, y⟩ := entry; grind [Book.put, Book.find]

theorem Book.find_put_other (book : Book) (id other : Nat) (x : Reservation) (h : other ≠ id) :
    (book.put id x).find other = book.find other := by
  induction book with
  | nil => grind [Book.put, Book.find]
  | cons entry rest ih => obtain ⟨k, y⟩ := entry; grind [Book.put, Book.find]

theorem Book.find_put (book : Book) (id other : Nat) (x : Reservation) :
    (book.put id x).find other = if other = id then some x else book.find other := by
  by_cases h : other = id
  · subst h; simp [Book.find_put_same]
  · simp [h, Book.find_put_other]

theorem Book.held_put_new (book : Book) (id : Nat) (x : Reservation) (h : book.find id = none) :
    (book.put id x).held = book.held + x.held := by
  induction book with
  | nil => simp [Book.put, Book.held]
  | cons entry rest ih => obtain ⟨k, y⟩ := entry; grind [Book.put, Book.find, Book.held]

theorem Book.held_put_old (book : Book) (id : Nat) (x y : Reservation) (h : book.find id = some x) :
    (book.put id y).held + x.held = book.held + y.held := by
  induction book with
  | nil => simp [Book.find] at h
  | cons entry rest ih => obtain ⟨k, z⟩ := entry; grind [Book.put, Book.find, Book.held]

/-! ## Rust's checked sum is the sum -/

theorem Book.heldChecked_eq (book : Book) (sum : Nat) (small : sum ≤ maxU64) :
    book.heldChecked sum =
      if sum + book.held ≤ maxU64 then some (sum + book.held) else none := by
  induction book generalizing sum with
  | nil => simp [Book.heldChecked, Book.held, small]
  | cons entry rest ih =>
    obtain ⟨k, x⟩ := entry
    grind [Book.heldChecked, Book.held, Reservation.held, checkedAdd]

/-- `Rights::conserved` answers yes exactly when the sum is right. An overflow on
the way cannot hide a wrong sum, and cannot spoil a right one. -/
theorem Rights.conserved_iff (r : Rights) (small : r.total ≤ maxU64) :
    r.conserved = true ↔ r.Conserved := by
  unfold Rights.conserved Rights.Conserved
  rw [Book.heldChecked_eq r.book 0 (Nat.zero_le _)]
  grind [checkedAdd]

/-! ## A reset -/

/-- What a reset gives back, without a limit. -/
def Book.returned (keep : List Nat) : Book → Nat
  | [] => 0
  | (k, x) :: rest => (if x.returns keep k then x.effect.units else 0) + Book.returned keep rest

theorem Book.refund_eq (book : Book) (keep : List Nat) (sum : Nat) (small : sum + book.returned keep ≤ maxU64) :
    book.refund keep sum = some (sum + book.returned keep) := by
  induction book generalizing sum with
  | nil => simp [Book.refund, Book.returned]
  | cons entry rest ih =>
    obtain ⟨k, x⟩ := entry
    grind [Book.refund, Book.returned, checkedAdd]

theorem Book.withdraw_held (book : Book) (keep : List Nat) :
    (book.withdraw keep).held + book.returned keep = book.held := by
  induction book with
  | nil => simp [Book.withdraw, Book.returned, Book.held]
  | cons entry rest ih =>
    obtain ⟨k, x⟩ := entry
    grind [Book.withdraw, Book.returned, Book.held, Reservation.held, Reservation.returns, Stage.holds]

theorem Book.find_withdraw (book : Book) (keep : List Nat) (id : Nat) :
    (book.withdraw keep).find id = (book.find id).map fun x =>
      if x.returns keep id then { x with stage := .aborted } else x := by
  induction book with
  | nil => simp [Book.withdraw, Book.find]
  | cons entry rest ih => obtain ⟨k, x⟩ := entry; grind [Book.withdraw, Book.find]

/-- A reset of a sound ledger is refused only if the count of incidents is full.
So its last check, which comes after the change, never fails, and a refused reset
has changed nothing in Rust either. -/
theorem Rights.reset_eq (r : Rights) (keep : List Nat) (incident : Bool)
    (small : r.total ≤ maxU64) (sound : r.Conserved) :
    r.reset keep incident =
      match checkedAdd r.incidents (if incident then 1 else 0) with
      | none => .error .overflow
      | some incidents => .ok { r with
          available := r.available + r.book.returned keep
          incidents
          book := r.book.withdraw keep } := by
  have whole := Book.withdraw_held r.book keep
  have fits : r.available + r.book.returned keep ≤ maxU64 := by
    unfold Rights.Conserved at sound; omega
  have refund := Book.refund_eq r.book keep 0 (by omega)
  have yes := (r.conserved_iff small).2 sound
  unfold Rights.reset
  simp only [yes, refund, Bool.not_true, Bool.false_eq_true, ite_false, Nat.zero_add]
  have added : checkedAdd r.available (r.book.returned keep)
      = some (r.available + r.book.returned keep) := by simp [checkedAdd, fits]
  rw [added]
  cases checkedAdd r.incidents (if incident then 1 else 0) with
  | none => rfl
  | some incidents =>
    have next : ({ r with
        available := r.available + r.book.returned keep
        incidents
        book := r.book.withdraw keep } : Rights).conserved = true := by
      refine (Rights.conserved_iff { r with
        available := r.available + r.book.returned keep
        incidents
        book := r.book.withdraw keep } small).2 ?_
      unfold Rights.Conserved at sound ⊢
      simp only
      omega
    simp only [next, ite_true]

/-! ## Conservation -/

theorem Rights.new_conserved (total : Nat) : (Rights.new total).Conserved := by
  simp [Rights.new, Rights.Conserved, Book.held]

theorem Rights.step_conserves {r next : Rights} {op : Op} (small : r.total ≤ maxU64)
    (sound : r.Conserved) (h : r.step op = .ok next) : next.Conserved ∧ next.total = r.total := by
  cases op with
  | revoke => grind [Rights.step, Rights.revoke, Rights.Conserved]
  | reserve id e =>
    simp only [Rights.step, Rights.reserve] at h
    split at h
    · contradiction
    next free =>
      split at h
      · contradiction
      split at h
      · contradiction
      injection h with h
      subst h
      have new := Book.held_put_new r.book id
        { effect := e, epoch := r.epoch, stage := .reserved } (by simpa using free)
      simp only [Reservation.held, Stage.holds, ite_true] at new
      unfold Rights.Conserved at sound ⊢
      exact ⟨by simp only; omega, rfl⟩
  | dispatch id e =>
    have old := fun x => Book.held_put_old r.book id x { x with stage := .dispatched }
    grind [Rights.step, Rights.dispatch, Rights.move, Rights.Conserved, Reservation.held, Stage.holds]
  | markUnknown id =>
    have old := fun x => Book.held_put_old r.book id x { x with stage := .unknown }
    grind [Rights.step, Rights.markUnknown, Rights.move, Rights.Conserved, Reservation.held,
      Stage.holds]
  | abort id =>
    have old := fun x => Book.held_put_old r.book id x { x with stage := .aborted }
    grind [Rights.step, Rights.abort, Rights.move, Rights.Conserved, Reservation.held, Stage.holds,
      checkedAdd]
  | reconcile id occurred =>
    have gone := fun x => Book.held_put_old r.book id x { x with stage := .aborted }
    have done := fun x => Book.held_put_old r.book id x { x with stage := .committed }
    grind [Rights.step, Rights.reconcile, Rights.move, Rights.Conserved, Reservation.held,
      Stage.holds, checkedAdd]
  | reset keep incident =>
    have whole := Book.withdraw_held r.book keep
    rw [Rights.step, Rights.reset_eq r keep incident small sound] at h
    grind [Rights.Conserved]

/-- FA-INV-005: `B = A + R + S` after every list of requests. -/
theorem run_conserves (total : Nat) (small : total ≤ maxU64) (ops : List Op) :
    ((Rights.new total).run ops).Conserved ∧ ((Rights.new total).run ops).total = total := by
  suffices ∀ (r : Rights), r.total ≤ maxU64 → r.Conserved →
      (r.run ops).Conserved ∧ (r.run ops).total = r.total from
    this (Rights.new total) small (Rights.new_conserved total)
  induction ops with
  | nil => intro r _ sound; exact ⟨sound, rfl⟩
  | cons op rest ih =>
    intro r small sound
    unfold Rights.run
    cases h : r.step op with
    | error _ => exact ih r small sound
    | ok next =>
      obtain ⟨sound', same⟩ := Rights.step_conserves small sound h
      have later := ih next (by omega) sound'
      exact ⟨later.1, later.2.trans same⟩

/-- What may have happened outside: known to have, sent, or unknown. -/
def Reservation.exposed (x : Reservation) : Nat :=
  if x.stage = .dispatched ∨ x.stage = .unknown then x.effect.units else 0

def Book.exposed : Book → Nat
  | [] => 0
  | (_, x) :: rest => x.exposed + Book.exposed rest

/-- Plan §25.3: even if every open outcome turns out to have happened, no more
than the budget was ever used. -/
theorem exposure_stays_within_budget (total : Nat) (small : total ≤ maxU64) (ops : List Op) :
    let r := (Rights.new total).run ops
    r.book.exposed + r.spent ≤ total := by
  intro r
  have least : ∀ book : Book, book.exposed ≤ book.held := by
    intro book
    induction book with
    | nil => simp [Book.exposed]
    | cons entry rest ih =>
      obtain ⟨k, x⟩ := entry
      grind [Book.exposed, Book.held, Reservation.exposed, Reservation.held, Stage.holds]
  have sound : r.Conserved ∧ r.total = total := run_conserves total small ops
  have below := least r.book
  unfold Rights.Conserved at sound
  omega

/-! ## Nothing goes back -/

/-- Every counter stays a `u64`, so the natural numbers of this model stand for
the numbers of the reference. For the budget this follows from conservation. -/
def Rights.Counts (r : Rights) : Prop := r.epoch ≤ maxU64 ∧ r.incidents ≤ maxU64

theorem Rights.step_counts {r next : Rights} {op : Op} (counts : r.Counts)
    (h : r.step op = .ok next) : next.Counts := by
  unfold Rights.Counts at *
  cases op <;> grind [Rights.step, Rights.revoke, Rights.reserve, Rights.dispatch,
    Rights.markUnknown, Rights.abort, Rights.reconcile, Rights.reset, Rights.move, checkedAdd]

theorem Rights.run_counts (total : Nat) (ops : List Op) : ((Rights.new total).run ops).Counts := by
  suffices ∀ r : Rights, r.Counts → (r.run ops).Counts from
    this _ ⟨Nat.zero_le _, Nat.zero_le _⟩
  induction ops with
  | nil => intro r counts; exact counts
  | cons op rest ih =>
    intro r counts
    unfold Rights.run
    cases h : r.step op with
    | error _ => exact ih r counts
    | ok next => exact ih next (Rights.step_counts counts h)

/-- An entry that goes to its next stage keeps its effect and its epoch, and no
other entry changes. -/
theorem Rights.move_forward (r : Rights) (id : Nat) (x : Reservation) (stage : Stage)
    (found : r.book.find id = some x) (away : stage ≠ .reserved) (other : Nat) (y : Reservation)
    (foundY : r.book.find other = some y) :
    ∃ z, (r.move id x stage).book.find other = some z ∧
      z.effect = y.effect ∧ z.epoch = y.epoch ∧ (y.stage ≠ .reserved → z.stage ≠ .reserved) := by
  simp only [Rights.move, Book.find_put]
  by_cases same : other = id
  · subst same
    rw [found] at foundY
    injection foundY with foundY
    subst foundY
    exact ⟨{ x with stage }, by simp, rfl, rfl, fun _ => away⟩
  · exact ⟨y, by simp [same, foundY], rfl, rfl, fun h => h⟩

/-- One step never lowers what is spent, the epoch or the count of incidents, and
an entry of the book keeps its effect and its epoch. Once it is not reserved any
more it never is again. -/
theorem Rights.step_forward {r next : Rights} {op : Op} (h : r.step op = .ok next) :
    r.spent ≤ next.spent ∧ r.epoch ≤ next.epoch ∧ r.incidents ≤ next.incidents ∧
    ∀ id x, r.book.find id = some x → ∃ y, next.book.find id = some y ∧
      y.effect = x.effect ∧ y.epoch = x.epoch ∧ (x.stage ≠ .reserved → y.stage ≠ .reserved) := by
  have put := Book.find_put r.book
  cases op with
  | revoke => grind [Rights.step, Rights.revoke, checkedAdd]
  | reserve id e =>
    refine ⟨?_, ?_, ?_, ?_⟩ <;> grind [Rights.step, Rights.reserve]
  | dispatch id e =>
    refine ⟨?_, ?_, ?_, ?_⟩ <;> grind [Rights.step, Rights.dispatch, Rights.move]
  | markUnknown id =>
    refine ⟨?_, ?_, ?_, ?_⟩ <;> grind [Rights.step, Rights.markUnknown, Rights.move]
  | abort id =>
    refine ⟨?_, ?_, ?_, fun other y foundY => ?_⟩
    iterate 3 grind [Rights.step, Rights.abort, Rights.move, checkedAdd]
    simp only [Rights.step, Rights.abort] at h
    split at h
    · contradiction
    next x found =>
      have moved := Rights.move_forward r id x .aborted found (by simp) other y foundY
      split at h
      · contradiction
      split at h
      · contradiction
      injection h with h
      subst h
      exact moved
  | reconcile id occurred =>
    refine ⟨?_, ?_, ?_, fun other y foundY => ?_⟩
    iterate 3 grind [Rights.step, Rights.reconcile, Rights.move, checkedAdd]
    simp only [Rights.step, Rights.reconcile] at h
    split at h
    · contradiction
    next x found =>
      have done := Rights.move_forward r id x .committed found (by simp) other y foundY
      have gone := Rights.move_forward r id x .aborted found (by simp) other y foundY
      split at h
      · contradiction
      split at h <;> split at h <;> first
        | contradiction
        | (injection h with h; subst h; first | exact done | exact gone)
  | reset keep incident =>
    have found := Book.find_withdraw r.book keep
    refine ⟨?_, ?_, ?_, ?_⟩ <;>
      grind [Rights.step, Rights.reset, checkedAdd, Reservation.returns]

theorem Rights.run_forward (r : Rights) (ops : List Op) :
    r.spent ≤ (r.run ops).spent ∧ r.epoch ≤ (r.run ops).epoch ∧
    r.incidents ≤ (r.run ops).incidents ∧
    ∀ id x, r.book.find id = some x → ∃ y, (r.run ops).book.find id = some y ∧
      y.effect = x.effect ∧ y.epoch = x.epoch ∧ (x.stage ≠ .reserved → y.stage ≠ .reserved) := by
  induction ops generalizing r with
  | nil => exact ⟨Nat.le_refl _, Nat.le_refl _, Nat.le_refl _, fun _ x h => ⟨x, h, rfl, rfl, id⟩⟩
  | cons op rest ih =>
    unfold Rights.run
    cases h : r.step op with
    | error _ => exact ih r
    | ok next =>
      obtain ⟨s, e, i, kept⟩ := Rights.step_forward h
      obtain ⟨s', e', i', kept'⟩ := ih next
      refine ⟨Nat.le_trans s s', Nat.le_trans e e', Nat.le_trans i i', ?_⟩
      intro id x found
      obtain ⟨y, foundY, effY, epoY, stgY⟩ := kept id x found
      obtain ⟨z, foundZ, effZ, epoZ, stgZ⟩ := kept' id y foundY
      exact ⟨z, foundZ, effZ.trans effY, epoZ.trans epoY, fun away => stgZ (stgY away)⟩

/-- What the ledger demands of everything it lets out: a reservation of its own
that was not used, made in the current epoch, for exactly this effect. -/
theorem Rights.dispatch_requires {r next : Rights} {id : Nat} {e : Effect}
    (h : r.dispatch id e = .ok next) :
    ∃ x, r.book.find id = some x ∧ x.stage = .reserved ∧ x.epoch = r.epoch ∧ x.effect = e ∧
      next.book.find id = some { x with stage := .dispatched } := by
  have same := Book.find_put_same r.book
  grind [Rights.dispatch, Rights.move]

/-- FA-INV-002: after a dispatch, whatever is asked for in between, the same
number is never dispatched again, for this effect or any other. -/
theorem sent_at_most_once {r next : Rights} {id : Nat} {e : Effect}
    (h : r.dispatch id e = .ok next) (between : List Op) (e' : Effect) :
    (next.run between).dispatch id e' = .error .wrongState := by
  obtain ⟨x, _, _, _, _, sent⟩ := Rights.dispatch_requires h
  obtain ⟨_, _, _, kept⟩ := Rights.run_forward next between
  obtain ⟨y, found, _, _, away⟩ := kept id _ sent
  have : y.stage ≠ .reserved := away (by simp)
  simp [Rights.dispatch, found, this]

/-- A number that was free and has an entry after one step was just reserved. -/
theorem Rights.step_new {r next : Rights} {op : Op} {id : Nat} {y : Reservation}
    (h : r.step op = .ok next) (free : r.book.find id = none)
    (found : next.book.find id = some y) : y.epoch = next.epoch ∧ y.stage = .reserved := by
  have put := Book.find_put r.book
  cases op with
  | revoke => grind [Rights.step, Rights.revoke]
  | reserve id' e => grind [Rights.step, Rights.reserve]
  | dispatch id' e => grind [Rights.step, Rights.dispatch, Rights.move]
  | markUnknown id' => grind [Rights.step, Rights.markUnknown, Rights.move]
  | abort id' => grind [Rights.step, Rights.abort, Rights.move]
  | reconcile id' occurred => grind [Rights.step, Rights.reconcile, Rights.move]
  | reset keep incident =>
    have withdrawn := Book.find_withdraw r.book keep id
    grind [Rights.step, Rights.reset]

/-- No entry is from the future. -/
def Rights.Dated (r : Rights) : Prop := ∀ id x, r.book.find id = some x → x.epoch ≤ r.epoch

theorem Rights.run_dated (total : Nat) (ops : List Op) : ((Rights.new total).run ops).Dated := by
  suffices ∀ r : Rights, r.Dated → (r.run ops).Dated from
    this _ (by intro id x h; simp [Rights.new, Book.find] at h)
  induction ops with
  | nil => intro r dated; exact dated
  | cons op rest ih =>
    intro r dated
    unfold Rights.run
    cases h : r.step op with
    | error _ => exact ih r dated
    | ok next =>
      apply ih
      obtain ⟨_, later, _, kept⟩ := Rights.step_forward h
      intro id y found
      cases before : r.book.find id with
      | some x =>
        obtain ⟨z, foundZ, _, epoch, _⟩ := kept id x before
        have := dated id x before
        grind
      | none =>
        exact Nat.le_of_eq (Rights.step_new h before found).1

/-- FA-INV-003: revoking is exact. Whatever was reserved before is never sent
afterwards, no matter what is asked for in between. -/
theorem revoked_is_never_sent (total : Nat) (before after : List Op) {revoked : Rights} {id : Nat}
    {x : Reservation} (known : ((Rights.new total).run before).book.find id = some x)
    (h : ((Rights.new total).run before).revoke = .ok revoked) (e : Effect) :
    ∀ next, (revoked.run after).dispatch id e ≠ .ok next := by
  intro next sent
  have dated := Rights.run_dated total before id x known
  have still : revoked.book.find id = some x ∧
      revoked.epoch = ((Rights.new total).run before).epoch + 1 := by
    grind [Rights.revoke, checkedAdd]
  obtain ⟨_, later, _, kept⟩ := Rights.run_forward revoked after
  obtain ⟨y, foundY, _, epochY, _⟩ := kept id x still.1
  obtain ⟨z, foundZ, _, epochZ, _⟩ := Rights.dispatch_requires sent
  grind

/-! ## What a reset may not touch -/

/-- FA-INV-034: a reset leaves what was spent, the epoch and every entry that is
no longer merely reserved exactly as they are, and counts at most one incident. -/
theorem reset_keeps_the_past {r next : Rights} {keep : List Nat} {incident : Bool}
    (h : r.reset keep incident = .ok next) :
    next.spent = r.spent ∧ next.epoch = r.epoch ∧ next.total = r.total ∧
    next.incidents = r.incidents + (if incident then 1 else 0) ∧
    ∀ id x, r.book.find id = some x → x.stage ≠ .reserved → next.book.find id = some x := by
  have found := Book.find_withdraw r.book keep
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> grind [Rights.reset, checkedAdd, Reservation.returns]

/-- A reset is never refused for lack of room in the budget. -/
theorem reset_refused_only_if_count_is_full (total : Nat) (small : total ≤ maxU64) (ops : List Op)
    (keep : List Nat) (incident : Bool) {why : Refusal}
    (h : ((Rights.new total).run ops).reset keep incident = .error why) :
    why = .overflow ∧ incident = true ∧ ((Rights.new total).run ops).incidents ≥ maxU64 := by
  obtain ⟨sound, same⟩ := run_conserves total small ops
  obtain ⟨_, below⟩ := Rights.run_counts total ops
  rw [Rights.reset_eq _ keep incident (by omega) sound] at h
  cases incident <;> simp only [checkedAdd] at h <;> split at h <;> simp_all <;> grind

end FrankenAlignment
