import Lean.Elab.Command
import Lean.Util.CollectAxioms
import FrankenAlignment.Conservation
import FrankenAlignment.Permit
import FrankenAlignment.Consequence

/-!
Every theorem that `MIRROR.md` names, with what it rests on. The build fails if one
of them needs anything but Lean's three standard axioms, so also if one is left
open: an open proof is an axiom of its own.
-/

open Lean Elab Command in
/-- Fails unless each named theorem rests on the standard axioms alone. -/
elab "#standard_axioms" names:ident+ : command => do
  for name in names do
    let constant ← liftCoreM <| realizeGlobalConstNoOverloadWithInfo name
    unless (← getConstInfo constant) matches .thmInfo _ do
      throwErrorAt name "{constant} is not a theorem"
    for used in ← collectAxioms constant do
      unless [``propext, ``Classical.choice, ``Quot.sound].contains used do
        throwErrorAt name "{constant} rests on {used}"

namespace FrankenAlignment

#standard_axioms
  Rights.conserved_iff
  Rights.reset_eq
  run_conserves
  exposure_stays_within_budget
  Rights.run_counts
  sent_at_most_once
  revoked_is_never_sent
  reset_keeps_the_past
  reset_refused_only_if_count_is_full
  branch_sends_nothing
  permit_law
  permit_works_once
  revoked_permit_never_works
  Restriction.join_comm
  Restriction.join_assoc
  Restriction.join_self
  Restriction.join_le
  disqualifier_dominates
  missing_evidence_holds
  decide_agrees_with_reference
  worse_evidence_never_permits_more
  judges_never_reset

end FrankenAlignment
